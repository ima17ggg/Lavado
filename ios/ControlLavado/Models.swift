import Foundation

struct WashPhoto: Codable, Identifiable, Equatable {
    let id: String
    let wash_id: String
    let stage: String // "BEFORE" | "AFTER"
    let url: String
    let created_at: String
}

struct TruckWash: Codable, Identifiable, Equatable {
    let id: String
    let truck_number: String
    let interior_wash: Bool
    let status: String // "IN_PROGRESS" | "COMPLETED"
    let created_at: String
    let updated_at: String
    let completed_at: String?
    let before_photos: [WashPhoto]
    let after_photos: [WashPhoto]

    var isCompleted: Bool {
        status == "COMPLETED"
    }

    /// Texto mostrado en la lista y en el campo "Servicio" del detalle
    var serviceDescription: String {
        interior_wash ? "Lavado completo (con interior)" : "Lavado exterior"
    }

    var startTimeText: String {
        AppDateFormatter.timeAmPm(from: created_at)
    }

    var beforeTimestampText: String {
        if let first = before_photos.first {
            return AppDateFormatter.timeAmPm(from: first.created_at)
        }
        return startTimeText
    }

    var afterTimestampText: String {
        if let last = after_photos.last {
            return AppDateFormatter.timeAmPm(from: last.created_at)
        }
        if let completed = completed_at {
            return AppDateFormatter.timeAmPm(from: completed)
        }
        return "En espera"
    }

    var fullDateAndTimeText: String {
        AppDateFormatter.fullDateAndTime(from: created_at)
    }
}

struct ManagerProfile: Codable {
    let id: String
    let username: String
    let display_name: String
}

struct LoginResponse: Codable {
    let token: String
    let manager: ManagerProfile
}

struct WsEnvelope: Codable {
    let event: String
    let timestamp: String
    let wash: TruckWash?
}
