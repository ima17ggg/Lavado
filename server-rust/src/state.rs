use chrono::Utc;
use tokio::sync::broadcast;

use crate::{
    config::AppConfig,
    db::SqlRepository,
    models::{WashDto, WsEvent},
};

#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub db: SqlRepository,
    pub ws_tx: broadcast::Sender<String>,
}

impl AppState {
    pub fn new(config: AppConfig) -> Self {
        let (ws_tx, _) = broadcast::channel::<String>(256);
        let db = SqlRepository::new(config.clone());
        Self { config, db, ws_tx }
    }

    pub fn broadcast_wash_event(&self, event: &str, wash: WashDto) {
        let payload = WsEvent {
            event: event.to_string(),
            timestamp: Utc::now().to_rfc3339(),
            wash: Some(wash),
        };

        if let Ok(json_text) = serde_json::to_string(&payload) {
            let _ = self.ws_tx.send(json_text);
        }
    }
}
