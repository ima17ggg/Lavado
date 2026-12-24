import Foundation
import SwiftUI

@MainActor
final class ManagerViewModel: ObservableObject {
    private static let tokenKey = "jwt_token"

    @AppStorage("server_base_url") var baseUrl: String = "http://192.168.1.100:3000"
    @AppStorage("manager_display_name") var managerName: String = "Encargado"

    /// El JWT vive en el Keychain, no en UserDefaults.
    @Published private(set) var token: String

    @Published var selectedDate: Date = Date()
    @Published var washes: [TruckWash] = []
    @Published var isSocketConnected: Bool = false
    @Published var isLoading: Bool = false

    /// Errores del login (se muestran en LoginView).
    @Published var errorMessage: String?
    /// Errores de la lista (se muestran en DashboardView).
    @Published var listErrorMessage: String?

    private var webSocketTask: URLSessionWebSocketTask?
    private var reconnectTask: Task<Void, Never>?
    private var reconnectDelay: UInt64 = 3 // segundos; sube hasta 30 si el servidor no responde
    private var didEnterBackground: Bool = false

    init() {
        // Migración: borrar el token viejo que estaba en UserDefaults (se cierra la sesión una vez).
        UserDefaults.standard.removeObject(forKey: Self.tokenKey)
        token = KeychainStore.read(Self.tokenKey) ?? ""
    }

    var isLoggedIn: Bool { !token.isEmpty }

    var cleanBaseUrl: String {
        baseUrl
            .trimmingCharacters(in: .whitespacesAndNewlines)
            .replacingOccurrences(of: "/+$", with: "", options: .regularExpression)
    }

    // KPIs superiores
    var totalCount: Int { washes.count }
    var completedCount: Int { washes.filter(\.isCompleted).count }
    var pendingCount: Int { washes.filter { !$0.isCompleted }.count }

    var isViewingToday: Bool {
        Calendar.current.isDateInToday(selectedDate)
    }

    private func setToken(_ value: String) {
        token = value
        if value.isEmpty {
            KeychainStore.delete(Self.tokenKey)
        } else {
            KeychainStore.save(value, for: Self.tokenKey)
        }
    }

    // MARK: - Sesión

    func login(username: String, password: String) async {
        errorMessage = nil
        isLoading = true
        defer { isLoading = false }

        guard let url = URL(string: "\(cleanBaseUrl)/api/auth/login") else {
            errorMessage = "La URL del servidor no es válida"
            return
        }

        var req = URLRequest(url: url, timeoutInterval: 15)
        req.httpMethod = "POST"
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.httpBody = try? JSONSerialization.data(withJSONObject: [
            "username": username.trimmingCharacters(in: .whitespacesAndNewlines),
            "password": password
        ])

        do {
            let (data, response) = try await URLSession.shared.data(for: req)
            guard let http = response as? HTTPURLResponse else {
                errorMessage = "Respuesta inválida del servidor"
                return
            }

            switch http.statusCode {
            case 200:
                let decoded = try JSONDecoder().decode(LoginResponse.self, from: data)
                managerName = decoded.manager.display_name
                listErrorMessage = nil
                // Al cambiar el token la app muestra el Dashboard, que llama a start().
                setToken(decoded.token)
            case 401:
                errorMessage = "Usuario o contraseña incorrectos"
            default:
                errorMessage = "El servidor respondió con un error (\(http.statusCode)). Intenta de nuevo."
            }
        } catch is DecodingError {
            errorMessage = "Respuesta inesperada del servidor"
        } catch {
            errorMessage = "No se pudo conectar al servidor: \(error.localizedDescription)"
        }
    }

    func logout(sessionExpired: Bool = false) {
        didEnterBackground = false
        disconnectWebSocket()
        setToken("")
        washes = []
        listErrorMessage = nil
        errorMessage = sessionExpired ? "Tu sesión expiró. Inicia sesión de nuevo." : nil
    }

    // MARK: - Ciclo de vida (único punto de entrada para la conexión en vivo)

    /// Lo llama el Dashboard al aparecer por primera vez tras abrir la app o iniciar sesión.
    func start() async {
        guard isLoggedIn else { return }
        didEnterBackground = false
        await fetchWashes()
        connectWebSocket()
    }

    /// Solo recarga cuando la app realmente vuelve después de haber estado en segundo plano,
    /// evitando la doble petición inicial junto con `.task { await vm.start() }`.
    func appDidBecomeActive() async {
        guard isLoggedIn, didEnterBackground else { return }
        didEnterBackground = false
        await fetchWashes()
        connectWebSocket()
    }

    func appDidEnterBackground() {
        guard isLoggedIn else { return }
        didEnterBackground = true
        disconnectWebSocket()
    }

    // MARK: - Lista

    func fetchWashes() async {
        guard isLoggedIn else { return }
        let dateQuery = AppDateFormatter.apiQueryDate(from: selectedDate)
        let tzOffset = AppDateFormatter.currentTzOffsetString(for: selectedDate)

        guard var comps = URLComponents(string: "\(cleanBaseUrl)/api/washes") else {
            listErrorMessage = "La URL del servidor no es válida"
            return
        }
        comps.queryItems = [
            URLQueryItem(name: "date", value: dateQuery),
            URLQueryItem(name: "tz", value: tzOffset)
        ]
        guard let url = comps.url else { return }

        var req = URLRequest(url: url, timeoutInterval: 15)
        req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")

        do {
            let (data, response) = try await URLSession.shared.data(for: req)

            // Si cambió la fecha mientras cargaba, esta respuesta ya no aplica
            guard dateQuery == AppDateFormatter.apiQueryDate(from: selectedDate) else { return }

            guard let http = response as? HTTPURLResponse else {
                listErrorMessage = "Respuesta inválida del servidor"
                return
            }

            switch http.statusCode {
            case 200:
                washes = try JSONDecoder().decode([TruckWash].self, from: data)
                listErrorMessage = nil
            case 401:
                logout(sessionExpired: true)
            default:
                listErrorMessage = "El servidor respondió con un error (\(http.statusCode))."
            }
        } catch let error as URLError where error.code == .cancelled {
            return // p. ej. se canceló el "jalar para refrescar"; no es un error real
        } catch is DecodingError {
            listErrorMessage = "Los datos del servidor no tienen el formato esperado."
        } catch {
            listErrorMessage = "No se pudo actualizar la lista: \(error.localizedDescription)"
        }
    }

    // MARK: - WebSocket

    private func webSocketURL() -> URL? {
        let raw = cleanBaseUrl
            .replacingOccurrences(of: "https://", with: "wss://")
            .replacingOccurrences(of: "http://", with: "ws://") + "/ws"
        return URL(string: raw)
    }

    /// Es seguro llamarla varias veces: si ya hay un socket activo, no hace nada.
    func connectWebSocket() {
        guard isLoggedIn else { return }
        if let current = webSocketTask, current.state == .running { return }

        reconnectTask?.cancel()
        reconnectTask = nil

        guard let wsUrl = webSocketURL() else { return }

        // JWT en el header para no exponerlo en la URL
        var req = URLRequest(url: wsUrl)
        req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")

        let task = URLSession.shared.webSocketTask(with: req)
        webSocketTask = task
        task.resume()
        listen(on: task)
    }

    private func disconnectWebSocket() {
        reconnectTask?.cancel()
        reconnectTask = nil

        // Primero se suelta la referencia y luego se cancela, para que el callback
        // de error de este socket se reconozca como obsoleto y se ignore.
        let task = webSocketTask
        webSocketTask = nil
        task?.cancel(with: .goingAway, reason: nil)
        isSocketConnected = false
    }

    private func listen(on task: URLSessionWebSocketTask) {
        task.receive { [weak self] result in
            Task { @MainActor in
                // Si este socket ya no es el vigente, ignorar todo: así no hay bucle de reconexión.
                guard let self, self.webSocketTask === task else { return }

                switch result {
                case .success(let message):
                    self.isSocketConnected = true
                    self.reconnectDelay = 3
                    self.handle(message)
                    self.listen(on: task)

                case .failure:
                    self.isSocketConnected = false
                    self.webSocketTask = nil
                    self.scheduleReconnect()
                }
            }
        }
    }

    private func scheduleReconnect() {
        guard isLoggedIn else { return }

        reconnectTask?.cancel()
        let delay = reconnectDelay
        reconnectDelay = min(reconnectDelay * 2, 30)

        reconnectTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: delay * 1_000_000_000)
            guard !Task.isCancelled, let self else { return }

            // Recargar primero: recupera eventos perdidos y detecta un token vencido (401 → logout).
            await self.fetchWashes()
            guard !Task.isCancelled, self.isLoggedIn else { return }
            self.connectWebSocket()
        }
    }

    private func handle(_ message: URLSessionWebSocketTask.Message) {
        guard case .string(let text) = message,
              let data = text.data(using: .utf8),
              let envelope = try? JSONDecoder().decode(WsEnvelope.self, from: data) else { return }

        if envelope.event == "resync_required" {
            Task { await fetchWashes() }
        } else if let wash = envelope.wash {
            applyRealtimeWash(wash)
        }
    }

    private func applyRealtimeWash(_ wash: TruckWash) {
        // Si el camión ya está en la lista actual, actualizarlo en vivo
        if let idx = washes.firstIndex(where: { $0.id == wash.id }) {
            washes.remove(at: idx)
            washes.insert(wash, at: 0)
            return
        }

        // Si es nuevo, insertarlo si corresponde a la fecha consultada actualmente
        if let createdDate = AppDateFormatter.parseIso(wash.created_at) {
            if Calendar.current.isDate(createdDate, inSameDayAs: selectedDate) {
                washes.insert(wash, at: 0)
            }
        } else if isViewingToday {
            washes.insert(wash, at: 0)
        }
    }

    func fullPhotoUrl(_ relativePath: String) -> URL? {
        URL(string: "\(cleanBaseUrl)\(relativePath)")
    }
}