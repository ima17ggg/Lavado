import SwiftUI

struct DashboardView: View {
    @ObservedObject var vm: ManagerViewModel
    @State private var showDatePickerSheet: Bool = false
    @State private var showDevicesSheet: Bool = false
    @State private var showSecuritySheet: Bool = false

    var body: some View {
        NavigationStack {
            ZStack {
                AppTheme.pageBg.ignoresSafeArea()

                ScrollView {
                    VStack(alignment: .leading, spacing: 18) {
                        // 1. Encabezado "Control de Lavado"
                        headerSection

                        // 2. Selector "Fecha de consulta"
                        dateQuerySection

                        Divider().overlay(AppTheme.border)

                        // 3. Tarjetas de resumen: Total | Terminados | Pendientes
                        kpiRow

                        // 4. Título "Camiones de hoy" + fecha derecha
                        HStack {
                            Text(vm.isViewingToday ? "Camiones de hoy" : "Camiones del día")
                                .font(.system(size: 17, weight: .bold))
                                .foregroundStyle(AppTheme.textPrimary)

                            Spacer()

                            Text(AppDateFormatter.shortSpanishDate(from: vm.selectedDate))
                                .font(.system(size: 13, weight: .medium, design: .monospaced))
                                .foregroundStyle(AppTheme.textSecondary)
                        }
                        .padding(.top, 2)

                        if let error = vm.listErrorMessage {
                            HStack(spacing: 8) {
                                Image(systemName: "exclamationmark.triangle.fill")
                                Text(error)
                                    .font(.system(size: 13, weight: .medium))
                                Spacer(minLength: 0)
                                Button("Reintentar") {
                                    Task { await vm.fetchWashes() }
                                }
                                .font(.system(size: 13, weight: .semibold))
                            }
                            .foregroundStyle(AppTheme.pendingText)
                            .padding(.horizontal, 12)
                            .padding(.vertical, 10)
                            .background(AppTheme.pendingBg)
                            .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                        }

                        // 5. Lista de unidades en tiempo real
                        if vm.washes.isEmpty {
                            emptyStateCard
                        } else {
                            LazyVStack(spacing: 12) {
                                ForEach(vm.washes) { wash in
                                    NavigationLink {
                                        WashDetailView(washId: wash.id, vm: vm)
                                    } label: {
                                        TruckRowCard(wash: wash)
                                    }
                                    .buttonStyle(.plain)
                                }
                            }
                        }
                    }
                    .padding(.horizontal, 18)
                    .padding(.top, 14)
                    .padding(.bottom, 28)
                }
                .refreshable {
                    await vm.fetchWashes()
                }
            }
            .toolbar(.hidden, for: .navigationBar)
            .sheet(isPresented: $showDatePickerSheet) {
                DatePickerSheet(selectedDate: $vm.selectedDate) {
                    Task { await vm.fetchWashes() }
                }
                .presentationDetents([.medium])
            }
            .sheet(isPresented: $showDevicesSheet) {
                DevicesManagementView(vm: vm)
            }
            .sheet(isPresented: $showSecuritySheet) {
                ChangePasswordView(vm: vm, isMandatory: false)
            }
        }
    }

    private var headerSection: some View {
        HStack(spacing: 12) {
            ZStack {
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .fill(AppTheme.brandTeal)
                    .frame(width: 44, height: 44)
                Image(systemName: "box.truck")
                    .font(.system(size: 20, weight: .semibold))
                    .foregroundStyle(.white)
            }

            VStack(alignment: .leading, spacing: 2) {
                Text("Control de Lavado")
                    .font(.system(size: 23, weight: .bold))
                    .foregroundStyle(AppTheme.textPrimary)

                HStack(spacing: 6) {
                    Text("Supervisión de unidades")
                        .font(.system(size: 13))
                        .foregroundStyle(AppTheme.textSecondary)

                    Circle()
                        .fill(vm.isSocketConnected ? AppTheme.doneText : AppTheme.pendingText)
                        .frame(width: 7, height: 7)
                }
            }

            Spacer()

            HStack(spacing: 8) {
                Button {
                    showDevicesSheet = true
                } label: {
                    Image(systemName: "qrcode.viewfinder")
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(AppTheme.brandTeal)
                        .frame(width: 36, height: 36)
                        .background(AppTheme.cardBg)
                        .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: 10, style: .continuous)
                                .stroke(AppTheme.border, lineWidth: 1)
                        )
                }
                .accessibilityLabel("Vincular celulares por QR")

                Button {
                    showSecuritySheet = true
                } label: {
                    Image(systemName: "key.fill")
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundStyle(AppTheme.textSecondary)
                        .frame(width: 36, height: 36)
                        .background(AppTheme.cardBg)
                        .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: 10, style: .continuous)
                                .stroke(AppTheme.border, lineWidth: 1)
                        )
                }
                .accessibilityLabel("Cambiar contraseña")

                Button {
                    vm.logout()
                } label: {
                    Image(systemName: "rectangle.portrait.and.arrow.right")
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(AppTheme.textSecondary)
                        .frame(width: 36, height: 36)
                        .background(AppTheme.cardBg)
                        .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: 10, style: .continuous)
                                .stroke(AppTheme.border, lineWidth: 1)
                        )
                }
                .accessibilityLabel("Cerrar sesión")
            }
        }
    }

    private var dateQuerySection: some View {
        VStack(alignment: .leading, spacing: 7) {
            Text("Fecha de consulta")
                .font(.system(size: 13, weight: .semibold))
                .foregroundStyle(AppTheme.textPrimary)

            Button {
                showDatePickerSheet = true
            } label: {
                HStack(spacing: 10) {
                    Image(systemName: "calendar")
                        .font(.system(size: 16, weight: .medium))
                        .foregroundStyle(AppTheme.brandTeal)

                    Text(AppDateFormatter.slashDate(from: vm.selectedDate))
                        .font(.system(size: 15, weight: .medium))
                        .foregroundStyle(AppTheme.textPrimary)

                    Spacer()

                    Image(systemName: "calendar")
                        .font(.system(size: 15))
                        .foregroundStyle(AppTheme.textPrimary.opacity(0.75))
                }
                .padding(.horizontal, 14)
                .frame(height: 46)
                .background(AppTheme.fieldBg)
                .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 12, style: .continuous)
                        .stroke(AppTheme.border, lineWidth: 1)
                )
            }
            .buttonStyle(.plain)
        }
    }

    private var kpiRow: some View {
        HStack(spacing: 10) {
            KpiCard(title: "Total", value: vm.totalCount, valueColor: AppTheme.textPrimary)
            KpiCard(title: "Terminados", value: vm.completedCount, valueColor: AppTheme.doneText)
            KpiCard(title: "Pendientes", value: vm.pendingCount, valueColor: AppTheme.pendingText)
        }
    }

    private var emptyStateCard: some View {
        VStack(spacing: 8) {
            Image(systemName: "box.truck.badge.clock")
                .font(.system(size: 28))
                .foregroundStyle(AppTheme.textSecondary)
            Text("Sin unidades registradas en esta fecha")
                .font(.system(size: 14, weight: .medium))
                .foregroundStyle(AppTheme.textSecondary)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 36)
        .background(AppTheme.cardBg)
        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .stroke(AppTheme.border, lineWidth: 1)
        )
    }
}

private struct KpiCard: View {
    let title: String
    let value: Int
    let valueColor: Color

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title)
                .font(.system(size: 12.5))
                .foregroundStyle(AppTheme.textSecondary)

            Text("\(value)")
                .font(.system(size: 22, weight: .bold))
                .foregroundStyle(valueColor)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 14)
        .padding(.vertical, 13)
        .background(AppTheme.cardBg)
        .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .stroke(AppTheme.border, lineWidth: 1)
        )
    }
}

private struct TruckRowCard: View {
    let wash: TruckWash

    var body: some View {
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 5) {
                Text(wash.truck_number)
                    .font(.system(size: 18, weight: .bold, design: .monospaced))
                    .foregroundStyle(AppTheme.textPrimary)

                Text("\(wash.startTimeText) · \(wash.serviceDescription)")
                    .font(.system(size: 13))
                    .foregroundStyle(AppTheme.textSecondary)
                    .lineLimit(1)
            }

            Spacer(minLength: 8)

            StatusBadge(isCompleted: wash.isCompleted)

            Image(systemName: "chevron.right")
                .font(.system(size: 13, weight: .semibold))
                .foregroundStyle(AppTheme.textPrimary.opacity(0.65))
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 15)
        .background(AppTheme.cardBg)
        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .stroke(AppTheme.border, lineWidth: 1)
        )
    }
}

private struct DatePickerSheet: View {
    @Binding var selectedDate: Date
    let onCommit: () -> Void
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            VStack {
                DatePicker(
                    "Selecciona fecha",
                    selection: $selectedDate,
                    displayedComponents: [.date]
                )
                .datePickerStyle(.graphical)
                .tint(AppTheme.brandTeal)
                .padding()

                Spacer()
            }
            .navigationTitle("Fecha de consulta")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Listo") {
                        onCommit()
                        dismiss()
                    }
                    .fontWeight(.semibold)
                    .foregroundStyle(AppTheme.brandTeal)
                }
            }
        }
    }
}
