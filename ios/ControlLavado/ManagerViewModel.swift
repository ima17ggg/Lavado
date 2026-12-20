import Foundation
import SwiftUI

@MainActor
final class ManagerViewModel: ObservableObject {
    @AppStorage("server_base_url") var baseUrl: String = "http://192.168.1.100:3000"
    @AppStorage("jwt_token") var token: String = ""
    @AppStorage("manager_display_name") var managerName: String = "Encargado"

    @Published var selectedDate: Date = Date()
    @Published var washes: [TruckWash] = []
    @Published var isSocketConnected: Bool = false
    @Published var isLoading: Bool = false
    @Published var errorMessage: String?

    private var webSocketTask: URLSessionWebSocketTask?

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

    func login(username: String, password: String) async {
        errorMessage = nil
        isLoading = true
        defer { isLoading = false }

        guard let url = URL(string: "\(cleanBaseUrl)/api/auth/login") else {
            errorMessage = "La URL del servidor no es válida"
            return
        }

        var req = URLRequest(url: url)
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
            guard http.statusCode == 200 else {
                errorMessage = "Usuario o contraseña incorrectos"
                return
            }

            let decoded = try JSONDecoder().decode(LoginResponse.self, from: data)
            token = decoded.token
            managerName = decoded.manager.display_name

            await fetchWashes()
            connectWebSocket()
        } catch {
            errorMessage = "No se pudo conectar al servidor: \(error.localizedDescription)"
        }
    }

    func logout() {
        webSocketTask?.cancel(with: .goingAway, reason: nil)
        webSocketTask = nil
        isSocketConnected = false
        token = ""
        washes = []
    }

    func fetchWashes() async {
        guard !token.isEmpty else { return }
        let dateQuery = AppDateFormatter.apiQueryDate(from: selectedDate)
        guard var comps = URLComponents(string: "\(cleanBaseUrl)/api/washes") else { return }
        comps.queryItems = [URLQueryItem(name: "date", value: dateQuery)]
        guard let url = comps.url else { return }

        var req = URLRequest(url: url)
        req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")

        do {
            let (data, response) = try await URLSession.shared.data(for: req)
            if let http = response as? HTTPURLResponse, http.statusCode == 401 {
                logout()
                return
            }
            washes = try JSONDecoder().decode([TruckWash].self, from: data)
        } catch {
            errorMessage = "Error actualizando unidades: \(error.localizedDescription)"
        }
    }

    func connectWebSocket() {
        guard !token.isEmpty else { return }
        webSocketTask?.cancel()

        let wsUrlString = cleanBaseUrl
            .replacingOccurrences(of: "https://", with: "wss://")
            .replacingOccurrences(of: "http://", with: "ws://") + "/ws"

        guard let wsUrl = URL(string: wsUrlString) else { return }

        // Enviar JWT en el header Authorization para no exponerlo en la URL
        var req = URLRequest(url: wsUrl)
        req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")

        let task = URLSession.shared.webSocketTask(with: req)
        self.webSocketTask = task
        task.resume()
        listenSocket()
    }

    private func listenSocket() {
        webSocketTask?.receive { [weak self] result in
            Task { @MainActor in
                guard let self = self else { return }
                switch result {
                case .success(let message):
                    self.isSocketConnected = true
                    if case .string(let text) = message,
                       let data = text.data(using: .utf8),
                       let envelope = try? JSONDecoder().decode(WsEnvelope.self, from: data) {
                        if envelope.event == "resync_required" {
                            await self.fetchWashes()
                        } else if let updatedWash = envelope.wash {
                            self.applyRealtimeWash(updatedWash)
                        }
                    }
                    self.listenSocket()

                case .failure:
                    self.isSocketConnected = false
                    if !self.token.isEmpty {
                        try? await Task.sleep(nanoseconds: 3_000_000_000)
                        self.connectWebSocket()
                    }
                }
            }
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
