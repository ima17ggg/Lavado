pub mod manager;
pub mod worker;

use std::sync::Arc;

use axum::{
    extract::DefaultBodyLimit,
    http::Request,
    routing::{get, post, put},
    Json, Router,
};
use serde_json::{json, Value};
use tower_http::{cors::CorsLayer, services::ServeDir, trace::TraceLayer};

use crate::{state::AppState, ws::ws_handler};

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

pub fn create_router(state: Arc<AppState>) -> Router {
    let uploads_dir = state.config.uploads_dir.clone();

    // Registra únicamente método y ruta (sin query string) para no filtrar tokens en logs
    let safe_trace = TraceLayer::new_for_http().make_span_with(|req: &Request<_>| {
        tracing::info_span!(
            "http_request",
            method = %req.method(),
            path = %req.uri().path(),
        )
    });

    Router::new()
        .route("/api/health", get(health))
        // Rutas Trabajadores (Android - Sin Login, opcionalmente con X-Worker-Api-Key)
        .route("/api/worker/washes/{id}", put(worker::upsert_worker_wash))
        .route(
            "/api/worker/washes/{id}/photos",
            post(worker::upload_worker_photo),
        )
        // Rutas Encargado (iOS - Login JWT + Tiempo Real)
        .route("/api/auth/login", post(manager::manager_login))
        .route("/api/auth/me", get(manager::manager_me))
        .route("/api/washes", get(manager::list_washes))
        .route("/ws", get(ws_handler))
        // Fotos almacenadas
        .nest_service("/uploads", ServeDir::new(uploads_dir))
        .layer(DefaultBodyLimit::max(12 * 1024 * 1024))
        .layer(CorsLayer::permissive())
        .layer(safe_trace)
        .with_state(state)
}
