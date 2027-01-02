import SwiftUI

struct LoginView: View {
    @ObservedObject var vm: ManagerViewModel

    @State private var username: String = ""
    @State private var password: String = ""
    @State private var showPassword: Bool = false
    @State private var showServerSheet: Bool = false

    @FocusState private var focusedField: Field?

    private enum Field {
        case username
        case password
    }

    // Colores exactos del diseño de inicio de sesión
    private let loginSkyBlue     = Color(red: 168 / 255, green: 217 / 255, blue: 243 / 255) // #A8D9F3
    private let loginTitleNavy   = Color(red: 10 / 255, green: 74 / 255, blue: 122 / 255)   // #0A4A7A
    private let loginPrimaryBlue = Color(red: 3 / 255, green: 102 / 255, blue: 180 / 255)   // #0366B4
    private let loginLabelColor  = Color(red: 59 / 255, green: 76 / 255, blue: 94 / 255)    // #3B4C5E
    private let loginMutedColor  = Color(red: 95 / 255, green: 111 / 255, blue: 129 / 255)  // #5F6F81
    private let loginLineColor   = Color(red: 143 / 255, green: 161 / 255, blue: 179 / 255) // #8FA1B3

    private var canSubmit: Bool {
        !username.trimmingCharacters(in: .whitespaces).isEmpty
        && !password.isEmpty
        && !vm.isLoading
    }

    var body: some View {
        GeometryReader { geo in
            ZStack(alignment: .top) {
                loginSkyBlue.ignoresSafeArea()

                VStack(spacing: 0) {
                    // 1. Ilustración superior del camión en túnel de lavado
                    ZStack(alignment: .topTrailing) {
                        TruckWashHeroIllustration()
                            .frame(width: geo.size.width, height: max(geo.size.height * 0.50, 310))

                        // Botón discreto para configurar la IP del servidor sin ensuciar el formulario
                        Button {
                            showServerSheet = true
                        } label: {
                            Image(systemName: "gearshape.fill")
                                .font(.system(size: 14, weight: .semibold))
                                .foregroundStyle(loginTitleNavy.opacity(0.75))
                                .frame(width: 34, height: 34)
                                .background(Color.white.opacity(0.65))
                                .clipShape(Circle())
                        }
                        .padding(.top, 12)
                        .padding(.trailing, 18)
                        .accessibilityLabel("Configurar servidor")
                    }

                    // 2. Tarjeta blanca inferior con bordes superiores redondeados
                    VStack(spacing: 0) {
                        ScrollView(showsIndicators: false) {
                            VStack(spacing: 24) {
                                // Título y subtítulo centrados
                                VStack(spacing: 6) {
                                    Text("Control de Lavado")
                                        .font(.system(size: 27, weight: .bold))
                                        .foregroundStyle(loginTitleNavy)

                                    Text("Supervisión de unidades")
                                        .font(.system(size: 14.5, weight: .regular))
                                        .foregroundStyle(loginMutedColor)
                                }
                                .padding(.top, 30)

                                // Campos con línea inferior minimalista
                                VStack(alignment: .leading, spacing: 22) {
                                    // Usuario
                                    VStack(alignment: .leading, spacing: 8) {
                                        Text("Usuario")
                                            .font(.system(size: 13, weight: .semibold))
                                            .foregroundStyle(loginLabelColor)

                                        TextField("Tu usuario", text: $username)
                                            .textInputAutocapitalization(.never)
                                            .autocorrectionDisabled()
                                            .font(.system(size: 16))
                                            .foregroundStyle(AppTheme.textPrimary)
                                            .focused($focusedField, equals: .username)
                                            .submitLabel(.next)
                                            .onSubmit { focusedField = .password }
                                            .padding(.bottom, 6)

                                        Rectangle()
                                            .fill(focusedField == .username ? loginPrimaryBlue : loginLineColor)
                                            .frame(height: focusedField == .username ? 2 : 1.2)
                                    }

                                    // Contraseña
                                    VStack(alignment: .leading, spacing: 8) {
                                        Text("Contraseña")
                                            .font(.system(size: 13, weight: .semibold))
                                            .foregroundStyle(loginLabelColor)

                                        HStack(spacing: 8) {
                                            Group {
                                                if showPassword {
                                                    TextField("Tu contraseña", text: $password)
                                                        .textInputAutocapitalization(.never)
                                                        .autocorrectionDisabled()
                                                } else {
                                                    SecureField("Tu contraseña", text: $password)
                                                }
                                            }
                                            .font(.system(size: 16))
                                            .foregroundStyle(AppTheme.textPrimary)
                                            .focused($focusedField, equals: .password)
                                            .submitLabel(.go)
                                            .onSubmit {
                                                if canSubmit {
                                                    Task { await vm.login(username: username, password: password) }
                                                }
                                            }

                                            Button {
                                                showPassword.toggle()
                                            } label: {
                                                Image(systemName: showPassword ? "eye.slash" : "eye")
                                                    .font(.system(size: 17))
                                                    .foregroundStyle(loginMutedColor)
                                            }
                                        }
                                        .padding(.bottom, 6)

                                        Rectangle()
                                            .fill(focusedField == .password ? loginPrimaryBlue : loginLineColor)
                                            .frame(height: focusedField == .password ? 2 : 1.2)
                                    }
                                }

                                // Mensaje de error si falla el login
                                if let error = vm.errorMessage {
                                    HStack(spacing: 8) {
                                        Image(systemName: "exclamationmark.circle.fill")
                                        Text(error)
                                            .font(.system(size: 13, weight: .medium))
                                    }
                                    .foregroundStyle(Color.red)
                                    .padding(.horizontal, 12)
                                    .padding(.vertical, 10)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .background(Color.red.opacity(0.08))
                                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                                }

                                // Botón píldora azul "Iniciar sesión"
                                Button {
                                    focusedField = nil
                                    Task {
                                        await vm.login(username: username, password: password)
                                    }
                                } label: {
                                    ZStack {
                                        if vm.isLoading {
                                            ProgressView().tint(.white)
                                        } else {
                                            Text("Iniciar sesión")
                                                .font(.system(size: 17, weight: .bold))
                                                .foregroundStyle(.white)
                                        }
                                    }
                                    .frame(maxWidth: .infinity)
                                    .frame(height: 52)
                                    .background(loginPrimaryBlue.opacity(canSubmit ? 1.0 : 0.55))
                                    .clipShape(Capsule())
                                    .shadow(
                                        color: loginPrimaryBlue.opacity(canSubmit ? 0.28 : 0.0),
                                        radius: 10,
                                        x: 0,
                                        y: 5
                                    )
                                }
                                .disabled(!canSubmit)
                                .padding(.top, 6)
                                .padding(.bottom, 24)
                            }
                            .padding(.horizontal, 28)
                        }
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(
                        UnevenRoundedRectangle(
                            topLeadingRadius: 34,
                            bottomLeadingRadius: 0,
                            bottomTrailingRadius: 0,
                            topTrailingRadius: 34,
                            style: .continuous
                        )
                        .fill(Color.white)
                        .ignoresSafeArea(edges: .bottom)
                    )
                    .offset(y: -22)
                }
            }
        }
        .sheet(isPresented: $showServerSheet) {
            ServerConfigSheet(baseUrl: $vm.baseUrl)
                .presentationDetents([.height(230)])
        }
    }
}

// MARK: - Ilustración vectorial nativa del camión en lavado

private struct TruckWashHeroIllustration: View {
    var body: some View {
        Canvas { ctx, size in
            let w = size.width
            let h = size.height

            let skyColor    = Color(red: 168 / 255, green: 217 / 255, blue: 243 / 255)
            let floorColor  = Color(red: 133 / 255, green: 196 / 255, blue: 233 / 255)
            let floorLine   = Color(red: 115 / 255, green: 181 / 255, blue: 222 / 255)
            let beamColor   = Color(red: 125 / 255, green: 147 / 255, blue: 171 / 255)
            let nozzleColor = Color(red: 82 / 255, green: 107 / 255, blue: 131 / 255)
            let cloudColor  = Color(red: 212 / 255, green: 238 / 255, blue: 251 / 255)
            let stripeBlue  = Color(red: 3 / 255, green: 102 / 255, blue: 180 / 255)
            let cabNavy     = Color(red: 15 / 255, green: 61 / 255, blue: 104 / 255)
            let chassisDark = Color(red: 28 / 255, green: 51 / 255, blue: 77 / 255)
            let tireDark    = Color(red: 24 / 255, green: 34 / 255, blue: 45 / 255)
            let windowIce   = Color(red: 205 / 255, green: 233 / 255, blue: 249 / 255)

            // Cielo y piso húmedo
            ctx.fill(Path(CGRect(x: 0, y: 0, width: w, height: h)), with: .color(skyColor))
            let floorY = h * 0.72
            ctx.fill(Path(CGRect(x: 0, y: floorY, width: w, height: h - floorY + 30)), with: .color(floorColor))

            for offset in [floorY + 18, floorY + 42, floorY + 66] {
                var line = Path()
                line.move(to: CGPoint(x: 0, y: offset))
                line.addLine(to: CGPoint(x: w, y: offset))
                ctx.stroke(line, with: .color(floorLine), lineWidth: 1.2)
            }

            // Nubes suaves
            func drawCloud(cx: CGFloat, cy: CGFloat, scale: CGFloat) {
                let r1 = CGRect(x: cx - 32 * scale, y: cy, width: 64 * scale, height: 22 * scale)
                let r2 = CGRect(x: cx - 18 * scale, y: cy - 14 * scale, width: 28 * scale, height: 26 * scale)
                let r3 = CGRect(x: cx + 2 * scale, y: cy - 9 * scale, width: 22 * scale, height: 20 * scale)
                ctx.fill(Path(roundedRect: r1, cornerRadius: 11 * scale), with: .color(cloudColor))
                ctx.fill(Path(ellipseIn: r2), with: .color(cloudColor))
                ctx.fill(Path(ellipseIn: r3), with: .color(cloudColor))
            }
            drawCloud(cx: w * 0.14, cy: h * 0.25, scale: 1.0)
            drawCloud(cx: w * 0.90, cy: h * 0.23, scale: 0.9)

            // Riel superior de aspersores
            let beamY = h * 0.14
            ctx.fill(Path(CGRect(x: 0, y: beamY, width: w, height: 9)), with: .color(beamColor))

            for nx in [w * 0.27, w * 0.45, w * 0.61] {
                ctx.fill(Path(CGRect(x: nx - 3, y: beamY + 9, width: 6, height: 11)), with: .color(nozzleColor))
                var tri = Path()
                tri.move(to: CGPoint(x: nx - 10, y: beamY + 20))
                tri.addLine(to: CGPoint(x: nx + 10, y: beamY + 20))
                tri.addLine(to: CGPoint(x: nx, y: beamY + 30))
                tri.closeSubpath()
                ctx.fill(tri, with: .color(nozzleColor))

                // Gotas de agua cayendo
                for dy in stride(from: beamY + 36, through: beamY + 72, by: 14) {
                    ctx.fill(Path(CGRect(x: nx - 5, y: dy, width: 2, height: 7)), with: .color(.white.opacity(0.85)))
                    ctx.fill(Path(CGRect(x: nx + 4, y: dy + 5, width: 2, height: 7)), with: .color(.white.opacity(0.85)))
                }
            }

            // Dimensiones base del camión centrado
            let truckLeft = w * 0.08
            let boxW = w * 0.50
            let boxH = h * 0.33
            let boxTop = floorY - boxH - 22

            // Tubo de escape detrás de la cabina
            let pipeX = truckLeft + boxW + 8
            ctx.fill(
                Path(roundedRect: CGRect(x: pipeX, y: boxTop - 26, width: 7, height: boxH + 20), cornerRadius: 3.5),
                with: .color(Color(red: 181 / 255, green: 196 / 255, blue: 209 / 255))
            )

            // Caja blanca del camión
            let boxRect = CGRect(x: truckLeft, y: boxTop, width: boxW, height: boxH)
            ctx.fill(Path(roundedRect: boxRect, cornerRadius: 8), with: .color(.white))
            ctx.stroke(Path(roundedRect: boxRect, cornerRadius: 8), with: .color(skyColor.opacity(0.9)), lineWidth: 2)

            // Franja azul horizontal en la caja
            ctx.fill(
                Path(CGRect(x: truckLeft + 2, y: boxTop + boxH * 0.68, width: boxW - 4, height: 15)),
                with: .color(stripeBlue)
            )

            // Gota azul central en la caja
            let dropCx = truckLeft + boxW * 0.49
            let dropCy = boxTop + boxH * 0.41
            var drop = Path()
            drop.move(to: CGPoint(x: dropCx, y: dropCy - 22))
            drop.addCurve(
                to: CGPoint(x: dropCx + 17, y: dropCy + 7),
                control1: CGPoint(x: dropCx + 10, y: dropCy - 8),
                control2: CGPoint(x: dropCx + 17, y: dropCy - 1)
            )
            drop.addArc(
                center: CGPoint(x: dropCx, y: dropCy + 7),
                radius: 17,
                startAngle: .degrees(0),
                endAngle: .degrees(180),
                clockwise: false
            )
            drop.addCurve(
                to: CGPoint(x: dropCx, y: dropCy - 22),
                control1: CGPoint(x: dropCx - 17, y: dropCy - 1),
                control2: CGPoint(x: dropCx - 10, y: dropCy - 8)
            )
            ctx.fill(drop, with: .color(stripeBlue))

            // Brillo blanco en la gota
            var shine = Path()
            shine.addArc(
                center: CGPoint(x: dropCx - 1, y: dropCy + 7),
                radius: 10,
                startAngle: .degrees(115),
                endAngle: .degrees(165),
                clockwise: false
            )
            ctx.stroke(shine, with: .color(.white), style: StrokeStyle(lineWidth: 2.5, lineCap: .round))

            // Cabina azul marino (derecha)
            let cabLeft = truckLeft + boxW + 16
            let cabW = w * 0.26
            let cabTop = boxTop + boxH * 0.14
            let cabBottom = boxTop + boxH
            var cab = Path()
            cab.move(to: CGPoint(x: cabLeft, y: cabBottom))
            cab.addLine(to: CGPoint(x: cabLeft, y: cabTop + 10))
            cab.addQuadCurve(to: CGPoint(x: cabLeft + 10, y: cabTop), control: CGPoint(x: cabLeft, y: cabTop))
            cab.addLine(to: CGPoint(x: cabLeft + cabW * 0.62, y: cabTop))
            cab.addQuadCurve(
                to: CGPoint(x: cabLeft + cabW * 0.72, y: cabTop + 8),
                control: CGPoint(x: cabLeft + cabW * 0.68, y: cabTop)
            )
            cab.addLine(to: CGPoint(x: cabLeft + cabW, y: cabTop + (cabBottom - cabTop) * 0.48))
            cab.addLine(to: CGPoint(x: cabLeft + cabW, y: cabBottom))
            cab.closeSubpath()
            ctx.fill(cab, with: .color(cabNavy))

            // Ventanas de la cabina
            let winTop = cabTop + 10
            let winH = (cabBottom - cabTop) * 0.34
            ctx.fill(
                Path(roundedRect: CGRect(x: cabLeft + 10, y: winTop, width: cabW * 0.38, height: winH), cornerRadius: 5),
                with: .color(windowIce)
            )
            var frontWin = Path()
            frontWin.move(to: CGPoint(x: cabLeft + cabW * 0.55, y: winTop))
            frontWin.addLine(to: CGPoint(x: cabLeft + cabW * 0.68, y: winTop))
            frontWin.addLine(to: CGPoint(x: cabLeft + cabW * 0.91, y: winTop + winH))
            frontWin.addLine(to: CGPoint(x: cabLeft + cabW * 0.55, y: winTop + winH))
            frontWin.closeSubpath()
            ctx.fill(frontWin, with: .color(windowIce))

            // Faro amarillo y defensa
            ctx.fill(
                Path(ellipseIn: CGRect(x: cabLeft + cabW - 11, y: cabBottom - 26, width: 9, height: 9)),
                with: .color(Color(red: 247 / 255, green: 208 / 255, blue: 96 / 255))
            )

            // Chasis inferior
            let chassisY = boxTop + boxH
            ctx.fill(
                Path(roundedRect: CGRect(x: truckLeft - 6, y: chassisY, width: boxW + cabW + 24, height: 11), cornerRadius: 3),
                with: .color(chassisDark)
            )

            // Tanque lateral gris
            ctx.fill(
                Path(roundedRect: CGRect(x: truckLeft + boxW * 0.68, y: chassisY + 13, width: 42, height: 22), cornerRadius: 11),
                with: .color(Color(red: 166 / 255, green: 181 / 255, blue: 195 / 255))
            )

            // Función para dibujar las 4 llantas
            let wheelY = chassisY + 26
            let wheelR: CGFloat = 24
            func drawWheel(wx: CGFloat) {
                let outer = CGRect(x: wx - wheelR, y: wheelY - wheelR, width: wheelR * 2, height: wheelR * 2)
                let rimR: CGFloat = 11
                let rim = CGRect(x: wx - rimR, y: wheelY - rimR, width: rimR * 2, height: rimR * 2)
                ctx.fill(Path(ellipseIn: outer), with: .color(tireDark))
                ctx.fill(Path(ellipseIn: rim), with: .color(.white))
                let hubR: CGFloat = 7
                ctx.fill(
                    Path(ellipseIn: CGRect(x: wx - hubR, y: wheelY - hubR, width: hubR * 2, height: hubR * 2)),
                    with: .color(tireDark)
                )
                ctx.fill(Path(CGRect(x: wx - 1, y: wheelY - rimR, width: 2, height: rimR * 2)), with: .color(.white))
                ctx.fill(Path(CGRect(x: wx - rimR, y: wheelY - 1, width: rimR * 2, height: 2)), with: .color(.white))
            }

            for wx in [
                truckLeft + boxW * 0.19,
                truckLeft + boxW * 0.42,
                cabLeft + cabW * 0.25,
                cabLeft + cabW * 0.72
            ] {
                drawWheel(wx: wx)
            }

            // Espuma / burbujas blancas sobre la caja, cabina y llantas
            func foam(fx: CGFloat, fy: CGFloat, r: CGFloat) {
                let rect = CGRect(x: fx - r, y: fy - r, width: r * 2, height: r * 2)
                ctx.fill(Path(ellipseIn: rect), with: .color(.white))
                ctx.stroke(Path(ellipseIn: rect), with: .color(skyColor.opacity(0.65)), lineWidth: 1.2)
            }

            let bubbles: [(CGFloat, CGFloat, CGFloat)] = [
                (truckLeft + 20, boxTop - 2, 13),
                (truckLeft + 44, boxTop - 8, 17),
                (truckLeft + 74, boxTop - 13, 20),
                (truckLeft + 105, boxTop - 7, 15),
                (truckLeft + 132, boxTop - 15, 21),
                (truckLeft + 162, boxTop - 8, 16),
                (truckLeft + 185, boxTop - 3, 12),
                (cabLeft + 18, cabTop - 4, 12),
                (cabLeft + 38, cabTop - 10, 16),
                (cabLeft + 60, cabTop - 3, 12),
                (truckLeft + 14, chassisY - 8, 12),
                (truckLeft + boxW * 0.84, chassisY - 8, 13),
                (truckLeft + 12, wheelY + 14, 10),
                (truckLeft + boxW * 0.31, wheelY + 16, 9),
                (truckLeft + boxW * 0.56, wheelY + 15, 11),
                (cabLeft + 4, wheelY + 16, 10),
                (cabLeft + cabW * 0.49, wheelY + 16, 9),
                (cabLeft + cabW * 0.92, wheelY + 14, 11),
            ]
            for (bx, by, br) in bubbles {
                foam(fx: bx, fy: by, r: br)
            }

            // Burbujas flotantes huecas en el aire
            let hollowBubbles: [(CGFloat, CGFloat, CGFloat)] = [
                (w * 0.04, boxTop + 50, 6),
                (w * 0.92, boxTop + 8, 9),
            ]
            for (hx, hy, hr) in hollowBubbles {
                let rect = CGRect(x: hx - hr, y: hy - hr, width: hr * 2, height: hr * 2)
                ctx.stroke(Path(ellipseIn: rect), with: .color(.white.opacity(0.9)), lineWidth: 2)
            }
        }
    }
}

// MARK: - Hoja modal para configurar la URL del servidor Rust

private struct ServerConfigSheet: View {
    @Binding var baseUrl: String
    @Environment(\.dismiss) private var dismiss
    @State private var draftUrl: String = ""
    @State private var validationError: String?

    var body: some View {
        NavigationStack {
            VStack(alignment: .leading, spacing: 14) {
                Text("Dirección HTTPS del servidor (Caddy / Nginx)")
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(AppTheme.textSecondary)

                TextField("https://192.168.1.100:8443", text: $draftUrl)
                    .keyboardType(.URL)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .font(.system(size: 15, design: .monospaced))
                    .padding(.horizontal, 14)
                    .frame(height: 46)
                    .background(AppTheme.fieldBg)
                    .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                    .overlay(
                        RoundedRectangle(cornerRadius: 12, style: .continuous)
                            .stroke(AppTheme.border, lineWidth: 1)
                    )

                if let err = validationError {
                    Text(err)
                        .font(.system(size: 12.5, weight: .medium))
                        .foregroundStyle(.red)
                }

                Spacer()
            }
            .padding(20)
            .navigationTitle("Conexión segura HTTPS")
            .navigationBarTitleDisplayMode(.inline)
            .onAppear { draftUrl = baseUrl }
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Guardar") {
                        let clean = draftUrl.trimmingCharacters(in: .whitespacesAndNewlines)
                        if clean.lowercased().hasPrefix("https://") {
                            baseUrl = clean
                            dismiss()
                        } else {
                            #if DEBUG
                            if clean.lowercased().hasPrefix("http://localhost")
                                || clean.lowercased().hasPrefix("http://127.0.0.1") {
                                baseUrl = clean
                                dismiss()
                                return
                            }
                            #endif
                            validationError = "Por seguridad solo se aceptan direcciones con https://"
                        }
                    }
                    .fontWeight(.semibold)
                }
            }
        }
    }
}
