use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct ManagerRecord {
    pub id: String,
    pub username: String,
    pub password_hash: String,
    pub display_name: String,
    pub token_version: i32,
    pub must_change_password: bool,
    pub failed_attempts: i32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct WashPhotoDto {
    pub id: String,
    pub wash_id: String,
    pub stage: String, // "BEFORE" | "AFTER"
    pub url: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct WashDto {
    pub id: String,
    pub truck_number: String,
    pub interior_wash: bool,
    pub status: String, // "IN_PROGRESS" | "COMPLETED"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub completed_at: Option<String>,
    pub before_photos: Vec<WashPhotoDto>,
    pub after_photos: Vec<WashPhotoDto>,
}

#[derive(Debug, Deserialize)]
pub struct UpsertWashRequest {
    pub truck_number: String,
    pub interior_wash: bool,
    pub status: Option<String>,
    pub created_at: Option<String>,
    pub completed_at: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Deserialize)]
pub struct ListWashesQuery {
    /// Filtro opcional en formato YYYY-MM-DD para "Fecha de consulta"
    pub date: Option<String>,
    /// Offset horario opcional en formato ±HH:MM (ej. "-06:00"); por defecto usa la zona local del servidor
    pub tz: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct WorkerDeviceDto {
    pub id: String,
    pub device_name: String,
    pub key_prefix: String,
    pub revoked: bool,
    pub created_at: String,
    pub last_seen_at: Option<String>,
    pub revoked_at: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateDeviceRequest {
    pub device_name: String,
    pub server_url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CreateDeviceResponse {
    pub device: WorkerDeviceDto,
    pub api_key: String,
    pub qr_payload: String,
}

#[derive(Debug, Serialize)]
pub struct AuditLogDto {
    pub id: i64,
    pub actor_type: String,
    pub actor_id: String,
    pub action: String,
    pub target_id: Option<String>,
    pub client_ip: String,
    pub details: Option<String>,
    pub created_at: String,
}

pub struct AuditEntry<'a> {
    pub actor_type: &'a str,
    pub actor_id: &'a str,
    pub action: &'a str,
    pub target_id: Option<&'a str>,
    pub client_ip: &'a str,
    pub details: Option<&'a str>,
}

#[derive(Debug, Serialize)]
pub struct WsEvent {
    pub event: String, // "connected" | "wash_upserted" | "photo_uploaded" | "resync_required"
    pub timestamp: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wash: Option<WashDto>,
}
