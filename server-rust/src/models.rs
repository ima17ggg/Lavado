use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct ManagerRecord {
    pub id: String,
    pub username: String,
    pub password_hash: String,
    pub display_name: String,
}

#[derive(Debug,  Serialize, Deserialize, Clone)]
pub struct WashPhotoDto {
    pub id: String,
    pub wash_id: String,
    pub stage: String,
    pub url: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct WashDto {
    pub id: String,
    pub truck_number: String,
    pub interior_wash: bool,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
    pub completed_at: Option<String>,
    pub before_photos: Vec<WashPhotoDto>,
    pub after_photos: Vec<WashPhotoDto>,
}

#[derive(Debug, Deserialize)]
pub struct loginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct WsQuery {
    pub token: String,
}

#[derive(Debug, Serialize)]
pub struct WsEvent {
    pub event: String,
    pub timestamp: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wash: Option<WashDto>,
}