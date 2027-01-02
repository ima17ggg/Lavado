import CoreImage
import CoreImage.CIFilterBuiltins
import SwiftUI
import UIKit

// MARK: - M8 + A1: Pantalla de Cambio de Contraseña (obligatoria en el primer inicio de sesión)

struct ChangePasswordView: View {
    @ObservedObject var vm: ManagerViewModel
    let isMandatory: Bool
    @Environment(\.dismiss) private var dismiss

    @State private var currentPassword: String = ""
    @State private var newPassword: String = ""
    @State private var confirmPassword: String = ""
    @State private var isSubmitting: Bool = false
    @State private var feedbackError: String?
    @State private var feedbackSuccess: String?

    private var canSubmit: Bool {
        !currentPassword.isEmpty
        && newPassword.count >= 12
        && newPassword == confirmPassword
        && !isSubmitting
    }

    var body: some View {
        NavigationStack {
            ZStack {
                AppTheme.pageBg.ignoresSafeArea()

                ScrollView {
                    VStack(alignment: .leading, spacing: 18) {
                        if isMandatory {
                            HStack(alignment: .top, spacing: 10) {
                                Image(systemName: "lock.shield.fill")
                                    .font(.system(size: 18))
                                    .foregroundStyle(AppTheme.brandTeal)

                                VStack(alignment: .leading, spacing: 4) {
                                    Text("Cambio obligatorio de contraseña")
                                        .font(.system(size: 14.5, weight: .bold))
                                        .foregroundStyle(AppTheme.textPrimary)

                                    Text("Por seguridad, antes de acceder al panel debes reemplazar la contraseña inicial por una clave personal de al menos 12 caracteres.")
                                        .font(.system(size: 13))
                                        .foregroundStyle(AppTheme.textSecondary)
                                }
                            }
                            .padding(14)
                            .background(AppTheme.doneBg.opacity(0.65))
                            .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                        }

                        VStack(alignment: .leading, spacing: 14) {
                            passwordField(
                                title: "Contraseña actual",
                                placeholder: "Ingresa tu contraseña actual",
                                text: $currentPassword
                            )

                            passwordField(
                                title: "Nueva contraseña (mínimo 12 caracteres)",
                                placeholder: "Combina letras, números y símbolos",
                                text: $newPassword
                            )

                            passwordField(
                                title: "Confirmar nueva contraseña",
                                placeholder: "Repite la nueva contraseña",
                                text: $confirmPassword
                            )

                            if !confirmPassword.isEmpty && newPassword != confirmPassword {
                                Text("Las contraseñas nuevas no coinciden.")
                                    .font(.system(size: 12.5, weight: .medium))
                                    .foregroundStyle(.red)
                            }
                        }
                        .padding(16)
                        .background(AppTheme.cardBg)
                        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: 16, style: .continuous)
                                .stroke(AppTheme.border, lineWidth: 1)
                        )

                        if let err = feedbackError {
                            Text(err)
                                .font(.system(size: 13, weight: .medium))
                                .foregroundStyle(.red)
                                .padding(12)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .background(Color.red.opacity(0.08))
                                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                        }

                        if let ok = feedbackSuccess {
                            Text(ok)
                                .font(.system(size: 13, weight: .semibold))
                                .foregroundStyle(AppTheme.doneText)
                                .padding(12)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .background(AppTheme.doneBg)
                                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                        }

                        Button {
                            Task { await submitChange() }
                        } label: {
                            ZStack {
                                if isSubmitting {
                                    ProgressView().tint(.white)
                                } else {
                                    Text("Actualizar contraseña")
                                        .font(.system(size: 16, weight: .bold))
                                        .foregroundStyle(.white)
                                }
                            }
                            .frame(maxWidth: .infinity)
                            .frame(height: 50)
                            .background(AppTheme.brandTeal.opacity(canSubmit ? 1.0 : 0.45))
                            .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                        }
                        .disabled(!canSubmit)

                        if !isMandatory {
                            Divider().padding(.vertical, 6)

                            VStack(alignment: .leading, spacing: 10) {
                                Text("Sesiones activas")
                                    .font(.system(size: 14, weight: .bold))
                                    .foregroundStyle(AppTheme.textPrimary)

                                Text("Si sospechas que otro dispositivo tiene una sesión abierta, puedes revocar de inmediato todos los tokens emitidos.")
                                    .font(.system(size: 12.5))
                                    .foregroundStyle(AppTheme.textSecondary)

                                Button(role: .destructive) {
                                    Task {
                                        await vm.logoutAllSessions()
                                        dismiss()
                                    }
                                } label: {
                                    HStack {
                                        Image(systemName: "xmark.shield.fill")
                                        Text("Cerrar sesión en todos los dispositivos")
                                            .fontWeight(.semibold)
                                    }
                                    .font(.system(size: 14))
                                    .frame(maxWidth: .infinity)
                                    .frame(height: 46)
                                    .background(Color.red.opacity(0.1))
                                    .foregroundStyle(.red)
                                    .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                                }
                            }
                            .padding(16)
                            .background(AppTheme.cardBg)
                            .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                            .overlay(
                                RoundedRectangle(cornerRadius: 16, style: .continuous)
                                    .stroke(AppTheme.border, lineWidth: 1)
                            )
                        }
                    }
                    .padding(18)
                }
            }
            .navigationTitle("Seguridad de cuenta")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                if isMandatory {
                    ToolbarItem(placement: .cancellationAction) {
                        Button("Salir") { vm.logout() }
                            .foregroundStyle(.red)
                    }
                } else {
                    ToolbarItem(placement: .confirmationAction) {
                        Button("Cerrar") { dismiss() }
                    }
                }
            }
        }
    }

    private func passwordField(title: String, placeholder: String, text: Binding<String>) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(title)
                .font(.system(size: 13, weight: .semibold))
                .foregroundStyle(AppTheme.textPrimary)

            SecureField(placeholder, text: text)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .padding(.horizontal, 12)
                .frame(height: 44)
                .background(AppTheme.fieldBg)
                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .stroke(AppTheme.border, lineWidth: 1)
                )
        }
    }

    private func submitChange() async {
        feedbackError = nil
        feedbackSuccess = nil
        isSubmitting = true
        defer { isSubmitting = false }

        if let err = await vm.changePassword(
            currentPassword: currentPassword,
            newPassword: newPassword
        ) {
            feedbackError = err
        } else {
            currentPassword = ""
            newPassword = ""
            confirmPassword = ""
            feedbackSuccess = "Contraseña actualizada. Todas las sesiones anteriores fueron revocadas."
            if !isMandatory {
                try? await Task.sleep(nanoseconds: 900_000_000)
                dismiss()
            }
        }
    }
}

// MARK: - C3: Gestión de Dispositivos Android (Alta por QR y Revocación Individual)

struct DevicesManagementView: View {
    @ObservedObject var vm: ManagerViewModel
    @Environment(\.dismiss) private var dismiss

    @State private var newDeviceName: String = ""
    @State private var isCreating: Bool = false
    @State private var errorText: String?
    @State private var enrollmentResult: CreateDeviceResponse?

    var body: some View {
        NavigationStack {
            ZStack {
                AppTheme.pageBg.ignoresSafeArea()

                ScrollView {
                    VStack(alignment: .leading, spacing: 18) {
                        // Tarjeta para dar de alta un nuevo celular por QR
                        VStack(alignment: .leading, spacing: 12) {
                            HStack(spacing: 8) {
                                Image(systemName: "qrcode.viewfinder")
                                    .foregroundStyle(AppTheme.brandTeal)
                                Text("Vincular celular de trabajador")
                                    .font(.system(size: 15.5, weight: .bold))
                                    .foregroundStyle(AppTheme.textPrimary)
                            }

                            Text("Genera una llave única para cada teléfono Android del patio. Si un equipo se extravía, puedes revocarlo aquí sin afectar a los demás.")
                                .font(.system(size: 12.5))
                                .foregroundStyle(AppTheme.textSecondary)

                            TextField("Ej. Celular Patio Norte 1", text: $newDeviceName)
                                .padding(.horizontal, 12)
                                .frame(height: 44)
                                .background(AppTheme.fieldBg)
                                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                                .overlay(
                                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                                        .stroke(AppTheme.border, lineWidth: 1)
                                )

                            if let err = errorText {
                                Text(err)
                                    .font(.system(size: 12.5, weight: .medium))
                                    .foregroundStyle(.red)
                            }

                            Button {
                                Task { await registerDevice() }
                            } label: {
                                HStack {
                                    if isCreating {
                                        ProgressView().tint(.white)
                                    } else {
                                        Image(systemName: "qrcode")
                                        Text("Generar código QR de alta")
                                            .fontWeight(.bold)
                                    }
                                }
                                .font(.system(size: 14.5))
                                .foregroundStyle(.white)
                                .frame(maxWidth: .infinity)
                                .frame(height: 46)
                                .background(
                                    AppTheme.brandTeal.opacity(
                                        newDeviceName.trimmingCharacters(in: .whitespaces).isEmpty || isCreating ? 0.45 : 1.0
                                    )
                                )
                                .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                            }
                            .disabled(newDeviceName.trimmingCharacters(in: .whitespaces).isEmpty || isCreating)
                        }
                        .padding(16)
                        .background(AppTheme.cardBg)
                        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: 16, style: .continuous)
                                .stroke(AppTheme.border, lineWidth: 1)
                        )

                        // Lista de dispositivos registrados
                        Text("Dispositivos registrados (\(vm.devices.count))")
                            .font(.system(size: 15, weight: .bold))
                            .foregroundStyle(AppTheme.textPrimary)

                        if vm.devices.isEmpty {
                            Text("Aún no hay teléfonos vinculados.")
                                .font(.system(size: 13.5))
                                .foregroundStyle(AppTheme.textSecondary)
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 28)
                                .background(AppTheme.cardBg)
                                .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                        } else {
                            VStack(spacing: 10) {
                                ForEach(vm.devices) { dev in
                                    deviceRow(dev)
                                }
                            }
                        }
                    }
                    .padding(18)
                }
            }
            .navigationTitle("Celulares del patio")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Cerrar") { dismiss() }
                }
            }
            .task {
                await vm.fetchDevices()
            }
            .sheet(item: $enrollmentResult) { created in
                DeviceQrEnrollmentSheet(created: created)
            }
        }
    }

    private func deviceRow(_ dev: WorkerDevice) -> some View {
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 8) {
                    Text(dev.device_name)
                        .font(.system(size: 15, weight: .bold))
                        .foregroundStyle(AppTheme.textPrimary)

                    Text(dev.revoked ? "Revocado" : "Activo")
                        .font(.system(size: 11, weight: .semibold))
                        .padding(.horizontal, 8)
                        .padding(.vertical, 3)
                        .background(dev.revoked ? Color.red.opacity(0.12) : AppTheme.doneBg)
                        .foregroundStyle(dev.revoked ? Color.red : AppTheme.doneText)
                        .clipShape(Capsule())
                }

                Text("Prefijo: \(dev.key_prefix)…")
                    .font(.system(size: 12, design: .monospaced))
                    .foregroundStyle(AppTheme.textSecondary)

                if let seen = dev.last_seen_at {
                    Text("Última conexión: \(AppDateFormatter.fullDateAndTime(from: seen))")
                        .font(.system(size: 11.5))
                        .foregroundStyle(AppTheme.textSecondary)
                }
            }

            Spacer()

            if !dev.revoked {
                Button(role: .destructive) {
                    Task { _ = await vm.revokeDevice(id: dev.id) }
                } label: {
                    Text("Revocar")
                        .font(.system(size: 12.5, weight: .semibold))
                        .padding(.horizontal, 12)
                        .padding(.vertical, 7)
                        .background(Color.red.opacity(0.1))
                        .foregroundStyle(.red)
                        .clipShape(RoundedRectangle(cornerRadius: 9, style: .continuous))
                }
            }
        }
        .padding(14)
        .background(AppTheme.cardBg)
        .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .stroke(AppTheme.border, lineWidth: 1)
        )
    }

    private func registerDevice() async {
        errorText = nil
        isCreating = true
        defer { isCreating = false }

        switch await vm.createDevice(name: newDeviceName) {
        case .success(let created):
            newDeviceName = ""
            enrollmentResult = created
        case .failure(let err):
            errorText = err.localizedDescription
        }
    }
}

private struct DeviceQrEnrollmentSheet: View {
    let created: CreateDeviceResponse
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            VStack(spacing: 18) {
                Text(created.device.device_name)
                    .font(.system(size: 20, weight: .bold))
                    .foregroundStyle(AppTheme.textPrimary)

                Text("En la app Android LavaFlota, abre Configuración con el PIN de supervisor y selecciona «Escanear QR de alta». Este código solo se muestra una vez.")
                    .font(.system(size: 13))
                    .foregroundStyle(AppTheme.textSecondary)
                    .multilineTextAlignment(.center)
                    .padding(.horizontal, 12)

                if let qrImage = Self.generateQrImage(from: created.qr_payload) {
                    Image(uiImage: qrImage)
                        .interpolation(.none)
                        .resizable()
                        .scaledToFit()
                        .frame(width: 240, height: 240)
                        .padding(16)
                        .background(Color.white)
                        .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: 18, style: .continuous)
                                .stroke(AppTheme.border, lineWidth: 1)
                        )
                }

                Spacer()
            }
            .padding(22)
            .background(AppTheme.pageBg.ignoresSafeArea())
            .navigationTitle("Código QR único")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Listo") { dismiss() }
                        .fontWeight(.semibold)
                }
            }
        }
    }

    private static func generateQrImage(from payload: String) -> UIImage? {
        let context = CIContext()
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(payload.utf8)
        filter.correctionLevel = "M"

        guard let outputImage = filter.outputImage else { return nil }
        let scaled = outputImage.transformed(by: CGAffineTransform(scaleX: 10, y: 10))
        guard let cgImage = context.createCGImage(scaled, from: scaled.extent) else { return nil }
        return UIImage(cgImage: cgImage)
    }
}
