import Foundation
import SwiftUI

enum ValidatedServerUrl {
    case valid(String)
    case invalid(String)
}

@MainActor
final class ManagerViewModel: ObservableObject {
    private static let tokenKey = "jwt_token"

    @AppStorage("server_base_url") var baseUrl: String = "https://192.168.1.100:8443"
    @AppStorage("manager_display_name") var managerName: String = "Encargado"
    @AppStorage("must_change_password") var mustChangePassword: Bool = false

    /// El JWT vive exclusivamente en iOS Keychain (ThisDeviceOnly, sin respaldos).
    @Published private(set) var token: String

    @Published var selectedDate: Date = Date()
    @Published var washes: [TruckWash] = []
    @Published var devices: [WorkerDevice] = []
    @Published var isSocketConnected: Bool = false
    @Published var isLoading: Bool = false

    /// Errores del login (se muestran en LoginView).
    @Published var errorMessage: String?
    /// Errores de la lista (se muestran en DashboardView).
    @Published var listErrorMessage: String?

    private var webSocketTask: URLSessionWebSocketTask?
    private var reconnectTask: Task<Void, Never>?
    private var reconnectDelay: UInt64 = 3
    private var didEnterBackground: Bool = false

    init() {
        UserDefaults.standard.removeObject(forKey: Self.tokenKey)
        token = KeychainStore.read(Self.tokenKey) ?? ""

        // Migración automática del valor por defecto antiguo en HTTP hacia HTTPS (:8443)
        if baseUrl.trimmingCharacters(in: .whitespacesAndNewlines) == "http://192.168.1.100:3000" {
            baseUrl = "https://192.168.1.100:8443"
        }
    }

    var isLoggedIn: Bool { !token.isEmpty }

    var cleanBaseUrl: String {
        baseUrl
            .trimmingCharacters(in: .whitespacesAndNewlines)
            .replacingOccurrences(of: "/+$", with: "", options: .regularExpression)
    }

    /// B2: Rechaza URLs `http://` en compilaciones Release (y fuera de localhost en Debug).
    func validatedBaseUrl() -> ValidatedServerUrl {
        let candidate = cleanBaseUrl
        guard let comps = URLComponents(string: candidate),
              let scheme = comps.scheme?.lowercased(),
              let host = comps.host?.lowercased(),
              !host.isEmpty else {
            return .invalid("La URL del servidor no tiene un formato válido")
        }

        if scheme == "https" {
            return .valid(candidate)
        }

        #if DEBUG
        if scheme == "http" && (host == "localhost" || host == "127.0.0.1") {
            return .valid(candidate)
        }
        #endif

        return .invalid("Por seguridad solo se permiten conexiones cifradas con https://")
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

    private func decodeServerError(_ data: Data, fallback: String) -> String {
        if let decoded = try? JSONDecoder().decode(ServerErrorResponse.self, from: data),
           !decoded.error.isEmpty {
            return decoded.error
        }
        return fallback
    }

    // MARK: - Sesión y Seguridad de Cuenta

    func login(username: String, password: String) async {
        errorMessage = nil

        let secureBase: String
        switch validatedBaseUrl() {
        case .valid(let urlStr):
            secureBase = urlStr
        case .invalid(let msg):
            errorMessage = msg
            return
        }

        isLoading = true
        defer { isLoading = false }

        guard let url = URL(string: "\(secureBase)/api/auth/login") else {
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
                mustChangePassword = decoded.manager.must_change_password ?? false
                listErrorMessage = nil
                setToken(decoded.token)
            case 401:
                errorMessage = "Usuario o contraseña incorrectos"
            case 429:
                errorMessage = decodeServerError(
                    data,
                    fallback: "Demasiados intentos fallidos. Espera unos minutos antes de reintentar."
                )
            default:
                errorMessage = "El servidor respondió con un error (\(http.statusCode)). Intenta de nuevo."
            }
        } catch is DecodingError {
            errorMessage = "Respuesta inesperada del servidor"
        } catch {
            errorMessage = "No se pudo conectar por HTTPS al servidor: \(error.localizedDescription)"
        }
    }

    func refreshSessionSecurityState() async {
        guard isLoggedIn, case .valid(let secureBase) = validatedBaseUrl(),
              let url = URL(string: "\(secureBase)/api/auth/me") else { return }

        var req = URLRequest(url: url, timeoutInterval: 12)
        req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")

        do {
            let (data, response) = try await URLSession.shared.data(for: req)
            guard let http = response as? HTTPURLResponse else { return }
            if http.statusCode == 401 {
                logout(sessionExpired: true)
                return
            }
            if http.statusCode == 200,
               let profile = try? JSONDecoder().decode(ManagerProfile.self, from: data) {
                managerName = profile.display_name
                if let mustChange = profile.must_change_password {
                    mustChangePassword = mustChange
                    if mustChange {
                        disconnectWebSocket()
                    }
                }
            }
        } catch {
            // Silencioso; fetchWashes notificará si hay problema de red
        }
    }

    /// M8 + A1: Cambia la contraseña, rota `token_version` en el servidor y guarda el nuevo JWT.
    func changePassword(currentPassword: String, newPassword: String) async -> String? {
        let secureBase: String
        switch validatedBaseUrl() {
        case .valid(let s): secureBase = s
        case .invalid(let msg): return msg
        }

        guard let url = URL(string: "\(secureBase)/api/auth/change-password") else {
            return "URL de servidor inválida"
        }

        var req = URLRequest(url: url, timeoutInterval: 15)
        req.httpMethod = "POST"
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        req.httpBody = try? JSONSerialization.data(withJSONObject: [
            "current_password": currentPassword,
            "new_password": newPassword
        ])

        do {
            let (data, response) = try await URLSession.shared.data(for: req)
            guard let http = response as? HTTPURLResponse else {
                return "Respuesta inválida del servidor"
            }

            switch http.statusCode {
            case 200:
                let decoded = try JSONDecoder().decode(ChangePasswordResponse.self, from: data)
                disconnectWebSocket()
                setToken(decoded.token)
                mustChangePassword = false
                connectWebSocket()
                return nil
            case 401:
                return decodeServerError(data, fallback: "La contraseña actual es incorrecta")
            case 400:
                return decodeServerError(data, fallback: "La nueva contraseña no cumple la política de seguridad")
            default:
                return decodeServerError(data, fallback: "Error (\(http.statusCode)) al cambiar la contraseña")
            }
        } catch {
            return "Error de conexión: \(error.localizedDescription)"
        }
    }

    /// A1: Revoca todos los tokens y WebSockets activos en todos los dispositivos.
    func logoutAllSessions() async {
        if case .valid(let secureBase) = validatedBaseUrl(),
           let url = URL(string: "\(secureBase)/api/auth/logout-all") {
            var req = URLRequest(url: url, timeoutInterval: 10)
            req.httpMethod = "POST"
            req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
            _ = try? await URLSession.shared.data(for: req)
        }
        logout()
    }

    func logout(sessionExpired: Bool = false) {
        didEnterBackground = false
        disconnectWebSocket()
        setToken("")
        mustChangePassword = false
        washes = []
        devices = []
        listErrorMessage = nil
        errorMessage = sessionExpired ? "Tu sesión expiró o fue revocada. Inicia sesión de nuevo." : nil
    }

    // MARK: - Gestión de Dispositivos Android por QR (C3)

    func fetchDevices() async {
        guard isLoggedIn, case .valid(let secureBase) = validatedBaseUrl(),
              let url = URL(string: "\(secureBase)/api/admin/devices") else { return }

        var req = URLRequest(url: url, timeoutInterval: 15)
        req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")

        do {
            let (data, response) = try await URLSession.shared.data(for: req)
            guard let http = response as? HTTPURLResponse else { return }
            if http.statusCode == 401 {
                logout(sessionExpired: true)
            } else if http.statusCode == 200 {
                devices = try JSONDecoder().decode([WorkerDevice].self, from: data)
            }
        } catch {
            // Se conserva la última lista cargada
        }
    }

    func createDevice(name: String) async -> Result<CreateDeviceResponse, Error> {
        let secureBase: String
        switch validatedBaseUrl() {
        case .valid(let s): secureBase = s
        case .invalid(let msg):
            return .failure(NSError(domain: "ControlLavado", code: 400, userInfo: [NSLocalizedDescriptionKey: msg]))
        }

        guard let url = URL(string: "\(secureBase)/api/admin/devices") else {
            return .failure(NSError(domain: "ControlLavado", code: 400, userInfo: [NSLocalizedDescriptionKey: "URL inválida"]))
        }

        var req = URLRequest(url: url, timeoutInterval: 15)
        req.httpMethod = "POST"
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        req.httpBody = try? JSONSerialization.data(withJSONObject: [
            "device_name": name.trimmingCharacters(in: .whitespacesAndNewlines),
            "server_url": secureBase
        ])

        do {
            let (data, response) = try await URLSession.shared.data(for: req)
            guard let http = response as? HTTPURLResponse else {
                throw URLError(.badServerResponse)
            }
            if http.statusCode == 200 {
                let created = try JSONDecoder().decode(CreateDeviceResponse.self, from: data)
                await fetchDevices()
                return .success(created)
            } else {
                let msg = decodeServerError(data, fallback: "No se pudo registrar el dispositivo (\(http.statusCode))")
                return .failure(NSError(domain: "ControlLavado", code: http.statusCode, userInfo: [NSLocalizedDescriptionKey: msg]))
            }
        } catch {
            return .failure(error)
        }
    }

    func revokeDevice(id: String) async -> Bool {
        guard case .valid(let secureBase) = validatedBaseUrl(),
              let url = URL(string: "\(secureBase)/api/admin/devices/\(id)/revoke") else {
            return false
        }

        var req = URLRequest(url: url, timeoutInterval: 15)
        req.httpMethod = "POST"
        req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")

        do {
            let (_, response) = try await URLSession.shared.data(for: req)
            if let http = response as? HTTPURLResponse, http.statusCode == 200 {
                await fetchDevices()
                return true
            }
        } catch {}
        return false
    }

    // MARK: - Ciclo de vida

    func start() async {
        guard isLoggedIn else { return }
        didEnterBackground = false
        await refreshSessionSecurityState()
        guard isLoggedIn, !mustChangePassword else { return }
        await fetchWashes()
        connectWebSocket()
    }

    func appDidBecomeActive() async {
        guard isLoggedIn, didEnterBackground else { return }
        didEnterBackground = false
        await refreshSessionSecurityState()
        guard isLoggedIn, !mustChangePassword else { return }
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

        let secureBase: String
        switch validatedBaseUrl() {
        case .valid(let s):
            secureBase = s
        case .invalid(let msg):
            listErrorMessage = msg
            return
        }

        let dateQuery = AppDateFormatter.apiQueryDate(from: selectedDate)
        let tzOffset = AppDateFormatter.currentTzOffsetString(for: selectedDate)

        guard var comps = URLComponents(string: "\(secureBase)/api/washes") else {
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
            return
        } catch is DecodingError {
            listErrorMessage = "Los datos del servidor no tienen el formato esperado."
        } catch {
            listErrorMessage = "No se pudo actualizar la lista: \(error.localizedDescription)"
        }
    }

    // MARK: - WebSocket Seguro (wss://)

    private func webSocketURL() -> URL? {
        guard case .valid(let secureBase) = validatedBaseUrl() else { return nil }
        let raw = secureBase
            .replacingOccurrences(of: "https://", with: "wss://")
            .replacingOccurrences(of: "http://", with: "ws://") + "/ws"
        return URL(string: raw)
    }

    func connectWebSocket() {
        guard isLoggedIn, !mustChangePassword else { return }
        if let current = webSocketTask, current.state == .running { return }

        reconnectTask?.cancel()
        reconnectTask = nil

        guard let wsUrl = webSocketURL() else { return }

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

        let task = webSocketTask
        webSocketTask = nil
        task?.cancel(with: .goingAway, reason: nil)
        isSocketConnected = false
    }

    private func listen(on task: URLSessionWebSocketTask) {
        task.receive { [weak self] result in
            Task { @MainActor in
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
        guard isLoggedIn, !mustChangePassword else { return }

        reconnectTask?.cancel()
        let delay = reconnectDelay
        reconnectDelay = min(reconnectDelay * 2, 30)

        reconnectTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: delay * 1_000_000_000)
            guard !Task.isCancelled, let self else { return }

            await self.fetchWashes()
            guard !Task.isCancelled, self.isLoggedIn, !self.mustChangePassword else { return }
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
        if let idx = washes.firstIndex(where: { $0.id == wash.id }) {
            washes.remove(at: idx)
            washes.insert(wash, at: 0)
            return
        }

        if let createdDate = AppDateFormatter.parseIso(wash.created_at) {
            if Calendar.current.isDate(createdDate, inSameDayAs: selectedDate) {
                washes.insert(wash, at: 0)
            }
        } else if isViewingToday {
            washes.insert(wash, at: 0)
        }
    }

    func fullPhotoUrl(_ relativePath: String) -> URL? {
        guard case .valid(let secureBase) = validatedBaseUrl() else { return nil }
        return URL(string: "\(secureBase)\(relativePath)")
    }
}
