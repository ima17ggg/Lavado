import SwiftUI

enum AppTheme {
    // Paleta exacta del diseño "Control de Lavado"
    static let brandTeal    = Color(red: 10 / 255, green: 92 / 255, blue: 82 / 255)   // #0A5C52
    static let pageBg       = Color(red: 248 / 255, green: 250 / 255, blue: 252 / 255) // #F8FAFC
    static let cardBg       = Color.white                                              // #FFFFFF
    static let fieldBg      = Color(red: 241 / 255, green: 245 / 255, blue: 249 / 255) // #F1F5F9
    static let border       = Color(red: 226 / 255, green: 232 / 255, blue: 240 / 255) // #E2E8F0

    static let textPrimary   = Color(red: 15 / 255, green: 23 / 255, blue: 42 / 255)   // #0F172A
    static let textSecondary = Color(red: 100 / 255, green: 116 / 255, blue: 139 / 255)// #64748B

    static let doneBg       = Color(red: 216 / 255, green: 245 / 255, blue: 232 / 255) // #D8F5E8
    static let doneText     = Color(red: 13 / 255, green: 122 / 255, blue: 104 / 255)  // #0D7A68

    static let pendingBg    = Color(red: 254 / 255, green: 243 / 255, blue: 199 / 255) // #FEF3C7
    static let pendingText  = Color(red: 161 / 255, green: 98 / 255, blue: 7 / 255)    // #A16207
}

struct StatusBadge: View {
    let isCompleted: Bool

    var body: some View {
        HStack(spacing: 5) {
            Image(systemName: isCompleted ? "checkmark.circle" : "clock")
                .font(.system(size: 12, weight: .semibold))
            Text(isCompleted ? "Terminado" : "Pendiente")
                .font(.system(size: 12.5, weight: .semibold))
        }
        .padding(.horizontal, 11)
        .padding(.vertical, 6)
        .background(isCompleted ? AppTheme.doneBg : AppTheme.pendingBg)
        .foregroundStyle(isCompleted ? AppTheme.doneText : AppTheme.pendingText)
        .clipShape(Capsule())
    }
}

enum AppDateFormatter {
    private static let esLocale = Locale(identifier: "es_MX")

    private static let isoWithFractional: ISO8601DateFormatter = {
        let f = ISO8601DateFormatter()
        f.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        return f
    }()

    private static let isoStandard: ISO8601DateFormatter = {
        let f = ISO8601DateFormatter()
        f.formatOptions = [.withInternetDateTime]
        return f
    }()

    private static let apiDateFormatter: DateFormatter = {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "yyyy-MM-dd"
        return f
    }()

    private static let slashFormatter: DateFormatter = {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "MM/dd/yyyy"
        return f
    }()

    private static let shortEsDateFormatter: DateFormatter = {
        let f = DateFormatter()
        f.locale = esLocale
        f.dateFormat = "dd MMM yyyy"
        return f
    }()

    private static let timeEsFormatter: DateFormatter = {
        let f = DateFormatter()
        f.locale = esLocale
        f.amSymbol = "a. m."
        f.pmSymbol = "p. m."
        f.dateFormat = "hh:mm a"
        return f
    }()

    static func parseIso(_ raw: String) -> Date? {
        isoWithFractional.date(from: raw) ?? isoStandard.date(from: raw)
    }

    static func apiQueryDate(from date: Date) -> String {
        apiDateFormatter.string(from: date)
    }

    /// Devuelve el offset horario local del iPhone en formato ISO (±HH:MM), p. ej. "-06:00"
    static func currentTzOffsetString(for date: Date = Date()) -> String {
        let totalSeconds = TimeZone.current.secondsFromGMT(for: date)
        let sign = totalSeconds >= 0 ? "+" : "-"
        let absSeconds = abs(totalSeconds)
        let hours = Int32(absSeconds / 3600)
        let minutes = Int32((absSeconds % 3600) / 60)
        return "\(sign)\(String(format: "%02d:%02d", hours, minutes))"
    }

    static func slashDate(from date: Date) -> String {
        slashFormatter.string(from: date)
    }

    static func shortSpanishDate(from date: Date) -> String {
        shortEsDateFormatter.string(from: date).replacingOccurrences(of: ".", with: "")
    }

    static func timeAmPm(from iso: String) -> String {
        guard let date = parseIso(iso) else { return "--:--" }
        return timeEsFormatter.string(from: date)
    }

    static func fullDateAndTime(from iso: String) -> String {
        guard let date = parseIso(iso) else { return iso }
        let d = shortSpanishDate(from: date)
        let t = timeEsFormatter.string(from: date)
        return "\(d) · \(t)"
    }
}
