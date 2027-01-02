import SwiftUI
import UIKit

struct WashDetailView: View {
    let washId: String
    @ObservedObject var vm: ManagerViewModel
    @Environment(\.dismiss) private var dismiss
    @State private var zoomPhotoUrl: URL?

    private var wash: TruckWash? {
        vm.washes.first(where: { $0.id == washId })
    }

    var body: some View {
        ZStack {
            AppTheme.pageBg.ignoresSafeArea()

            if let wash {
                VStack(spacing: 0) {
                    // Barra superior personalizada idéntica a la captura "Detalle de unidad"
                    topBar(for: wash)

                    ScrollView {
                        VStack(spacing: 16) {
                            // Tarjeta Fecha y hora + Servicio (Lavado interior Sí / No)
                            metadataCard(for: wash)

                            // Tarjeta: Antes del lavado
                            EvidenceSectionCard(
                                iconName: "camera",
                                title: "Antes del lavado",
                                timestamp: wash.beforeTimestampText,
                                photos: wash.before_photos,
                                emptyMessage: "Aún no se han recibido fotos del antes.",
                                vm: vm,
                                onSelectPhoto: { zoomPhotoUrl = $0 }
                            )

                            // Tarjeta: Después del lavado
                            EvidenceSectionCard(
                                iconName: "checkmark.seal",
                                title: "Después del lavado",
                                timestamp: wash.afterTimestampText,
                                photos: wash.after_photos,
                                emptyMessage: "Lavado en proceso. Las fotos del después aparecerán aquí en tiempo real.",
                                vm: vm,
                                onSelectPhoto: { zoomPhotoUrl = $0 }
                            )
                        }
                        .padding(18)
                    }
                }
            } else {
                ProgressView()
            }
        }
        .toolbar(.hidden, for: .navigationBar)
        .sheet(item: Binding(
            get: { zoomPhotoUrl.map(ZoomablePhotoItem.init(url:)) },
            set: { zoomPhotoUrl = $0?.url }
        )) { item in
            FullScreenPhotoSheet(url: item.url, vm: vm)
        }
    }

    private func topBar(for wash: TruckWash) -> some View {
        VStack(spacing: 0) {
            HStack(spacing: 12) {
                Button {
                    dismiss()
                } label: {
                    Image(systemName: "arrow.left")
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(AppTheme.textPrimary)
                        .frame(width: 38, height: 38)
                        .background(AppTheme.cardBg)
                        .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: 10, style: .continuous)
                                .stroke(AppTheme.border, lineWidth: 1)
                        )
                }

                VStack(alignment: .leading, spacing: 1) {
                    Text("Detalle de unidad")
                        .font(.system(size: 12))
                        .foregroundStyle(AppTheme.textSecondary)

                    Text(wash.truck_number)
                        .font(.system(size: 20, weight: .bold, design: .monospaced))
                        .foregroundStyle(AppTheme.textPrimary)
                }

                Spacer()

                StatusBadge(isCompleted: wash.isCompleted)
            }
            .padding(.horizontal, 18)
            .padding(.vertical, 12)
            .background(AppTheme.cardBg)

            Divider().overlay(AppTheme.border)
        }
    }

    private func metadataCard(for wash: TruckWash) -> some View {
        HStack(alignment: .top, spacing: 16) {
            VStack(alignment: .leading, spacing: 5) {
                Text("Fecha y hora")
                    .font(.system(size: 12))
                    .foregroundStyle(AppTheme.textSecondary)

                Text(wash.fullDateAndTimeText)
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(AppTheme.textPrimary)
            }
            .frame(maxWidth: .infinity, alignment: .leading)

            VStack(alignment: .leading, spacing: 5) {
                Text("Servicio")
                    .font(.system(size: 12))
                    .foregroundStyle(AppTheme.textSecondary)

                Text(wash.serviceDescription)
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(AppTheme.textPrimary)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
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

private struct EvidenceSectionCard: View {
    let iconName: String
    let title: String
    let timestamp: String
    let photos: [WashPhoto]
    let emptyMessage: String
    let vm: ManagerViewModel
    let onSelectPhoto: (URL) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            // Cabecera de la tarjeta de evidencia
            HStack(spacing: 8) {
                Image(systemName: iconName)
                    .font(.system(size: 15, weight: .medium))
                    .foregroundStyle(AppTheme.brandTeal)

                Text(title)
                    .font(.system(size: 15.5, weight: .bold))
                    .foregroundStyle(AppTheme.textPrimary)

                Spacer()

                Text(timestamp)
                    .font(.system(size: 12.5, weight: .regular, design: .monospaced))
                    .foregroundStyle(AppTheme.textSecondary)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 14)

            Divider().overlay(AppTheme.border)

            // Cuerpo con fotografía grande (o carrusel si el trabajador envió varias)
            VStack(spacing: 10) {
                if photos.isEmpty {
                    VStack(spacing: 8) {
                        Image(systemName: "photo.badge.clock")
                            .font(.system(size: 24))
                            .foregroundStyle(AppTheme.textSecondary.opacity(0.7))
                        Text(emptyMessage)
                            .font(.system(size: 13))
                            .foregroundStyle(AppTheme.textSecondary)
                            .multilineTextAlignment(.center)
                    }
                    .frame(maxWidth: .infinity)
                    .frame(height: 170)
                    .padding(.horizontal, 16)
                    .background(AppTheme.fieldBg)
                    .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                } else if photos.count == 1, let first = photos.first {
                    EvidencePhotoImage(photo: first, vm: vm, onTap: onSelectPhoto)
                } else {
                    TabView {
                        ForEach(photos) { photo in
                            EvidencePhotoImage(photo: photo, vm: vm, onTap: onSelectPhoto)
                        }
                    }
                    .frame(height: 235)
                    .tabViewStyle(.page(indexDisplayMode: .automatic))
                }
            }
            .padding(14)
        }
        .background(AppTheme.cardBg)
        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .stroke(AppTheme.border, lineWidth: 1)
        )
    }
}

private struct EvidencePhotoImage: View {
    let photo: WashPhoto
    @ObservedObject var vm: ManagerViewModel
    let onTap: (URL) -> Void

    var body: some View {
        if let url = vm.fullPhotoUrl(photo.url) {
            AuthenticatedRemoteImage(
                url: url,
                token: vm.token,
                contentMode: .fill,
                onUnauthorized: { vm.logout(sessionExpired: true) }
            )
            .frame(maxWidth: .infinity)
            .frame(height: 230)
            .clipped()
            .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
            .contentShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
            .onTapGesture { onTap(url) }
        }
    }
}

private enum AuthenticatedImageMemoryCache {
    static let shared: NSCache<NSString, UIImage> = {
        let cache = NSCache<NSString, UIImage>()
        cache.countLimit = 60
        return cache
    }()
}

/// Descarga fotografías de `/uploads/...` enviando el encabezado `Authorization: Bearer <JWT>`
/// y manteniéndolas únicamente en memoria RAM (`NSCache`, sin caché en disco).
private struct AuthenticatedRemoteImage: View {
    let url: URL
    let token: String
    let contentMode: SwiftUI.ContentMode
    var tintWhiteSpinner: Bool = false
    var onUnauthorized: (@MainActor () -> Void)? = nil

    @State private var loadedImage: UIImage?
    @State private var didFail: Bool = false

    private var cacheKey: NSString {
        "\(url.absoluteString)|\(token.suffix(16))" as NSString
    }

    var body: some View {
        Group {
            if let uiImage = loadedImage {
                Image(uiImage: uiImage)
                    .resizable()
                    .aspectRatio(contentMode: contentMode)
            } else if didFail {
                ZStack {
                    (tintWhiteSpinner ? Color.black : AppTheme.fieldBg)
                    Image(systemName: "exclamationmark.triangle")
                        .foregroundStyle(tintWhiteSpinner ? Color.white.opacity(0.8) : AppTheme.textSecondary)
                }
            } else {
                ZStack {
                    (tintWhiteSpinner ? Color.black : AppTheme.fieldBg)
                    if tintWhiteSpinner {
                        ProgressView().tint(.white)
                    } else {
                        ProgressView()
                    }
                }
            }
        }
        .task(id: "\(url.absoluteString)|\(token)") {
            await loadImage()
        }
    }

    @MainActor
    private func loadImage() async {
        if let cached = AuthenticatedImageMemoryCache.shared.object(forKey: cacheKey) {
            loadedImage = cached
            didFail = false
            return
        }

        guard !token.isEmpty else {
            didFail = true
            return
        }

        didFail = false
        var req = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 20)
        req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")

        do {
            let (data, response) = try await URLSession.shared.data(for: req)
            guard !Task.isCancelled, let http = response as? HTTPURLResponse else { return }

            if http.statusCode == 401 {
                didFail = true
                onUnauthorized?()
                return
            }

            guard http.statusCode == 200, let decoded = UIImage(data: data) else {
                didFail = true
                return
            }

            AuthenticatedImageMemoryCache.shared.setObject(decoded, forKey: cacheKey)
            loadedImage = decoded
        } catch let err as URLError where err.code == .cancelled {
            return
        } catch {
            if !Task.isCancelled {
                didFail = true
            }
        }
    }
}

private struct ZoomablePhotoItem: Identifiable {
    let url: URL
    var id: URL { url }
}

private struct FullScreenPhotoSheet: View {
    let url: URL
    @ObservedObject var vm: ManagerViewModel
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            ZStack {
                Color.black.ignoresSafeArea()
                AuthenticatedRemoteImage(
                    url: url,
                    token: vm.token,
                    contentMode: .fit,
                    tintWhiteSpinner: true,
                    onUnauthorized: {
                        dismiss()
                        vm.logout(sessionExpired: true)
                    }
                )
            }
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Cerrar") { dismiss() }
                        .foregroundStyle(.white)
                }
            }
        }
    }
}
