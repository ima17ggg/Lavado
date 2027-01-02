import SwiftUI

@main
struct ControlLavadoApp: App {
    @StateObject private var vm = ManagerViewModel()
    @Environment(\.scenePhase) private var scenePhase

    var body: some Scene {
        WindowGroup {
            Group {
                if vm.isLoggedIn {
                    if vm.mustChangePassword {
                        ChangePasswordView(vm: vm, isMandatory: true)
                    } else {
                        DashboardView(vm: vm)
                            .task { await vm.start() }
                    }
                } else {
                    LoginView(vm: vm)
                }
            }
            .preferredColorScheme(.light)
            .onChange(of: scenePhase) { _, phase in
                switch phase {
                case .active:
                    Task { await vm.appDidBecomeActive() }
                case .background:
                    vm.appDidEnterBackground()
                default:
                    break
                }
            }
        }
    }
}
