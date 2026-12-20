import SwiftUI

@main
struct ControlLavadoApp: App {
    @StateObject private var vm = ManagerViewModel()

    var body: some Scene {
        WindowGroup {
            Group {
                if vm.token.isEmpty {
                    LoginView(vm: vm)
                } else {
                    DashboardView(vm: vm)
                        .task {
                            await vm.fetchWashes()
                            vm.connectWebSocket()
                        }
                }
            }
            .preferredColorScheme(.light)
        }
    }
}
