pub mod manager;
pub mod worker;

use std::{sync::Arc, time::Duration};

use axum::{
    body::Body,
    extract::{DefaultBodyLimit, State},
    http::{header, HeaderName, HeaderValue, Method, Request},
    middleware::{self, Next},
    response::Response,
    routing::{get, post, put},
    Json, Router,
};
use serde_json::{json, Value};
use tower_http::{
    cors::{AllowOrigin, CorsLayer},
    trace::TraceLayer,
};

use crate::{
    auth::require_manager_middleware, config::AppConfig, error::AppError, state::AppState,
    ws::ws_handler,
};

const HTTP_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

/// Construye una política CORS estricta (sin orígenes comodín `*`).
fn build_cors_layer(config: &AppConfig) -> CorsLayer {
    let base = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::OPTIONS])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            HeaderName::from_static("x-worker-api-key"),
        ])
        .max_age(Duration::from_secs(3600));

    let parsed_origins: Vec<HeaderValue> = config
        .cors_allowed_origins
        .iter()
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();

    if parsed_origins.is_empty() {
        base
    } else {
        base.allow_origin(AllowOrigin::list(parsed_origins))
    }
}

/// M4: Limita concurrencia HTTP global (128 solicitudes activas) e impone timeout de 30 s
/// en todas las peticiones HTTP estándar (omitiendo handshakes WebSocket de larga duración).
async fn concurrency_and_timeout_middleware(
    State(state): State<Arc<AppState>>,
    req: Request<Body>,
    next: Next,
) -> Result<Response, AppError> {
    let is_ws_upgrade = req
        .headers()
        .get(header::UPGRADE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.eq_ignore_ascii_case("websocket"))
        .unwrap_or(false);

    if is_ws_upgrade {
        return Ok(next.run(req).await);
    }

    let _permit = state
        .http_semaphore
        .clone()
        .try_acquire_owned()
        .map_err(|_| {
            AppError::ServiceUnavailable(
                "El servidor está procesando demasiadas solicitudes simultáneas".into(),
            )
        })?;

    tokio::time::timeout(HTTP_REQUEST_TIMEOUT, next.run(req))
        .await
        .map_err(|_| {
            AppError::RequestTimeout("La solicitud excedió el tiempo máximo de 30 segundos".into())
        })
}

/// Inyecta cabeceras de blindaje HTTP y HSTS en todas las respuestas del servidor.
async fn security_headers_middleware(req: Request<Body>, next: Next) -> Response {
    let mut res = next.run(req).await;
    let headers = res.headers_mut();

    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        header::STRICT_TRANSPORT_SECURITY,
        HeaderValue::from_static("max-age=31536000; includeSubDomains"),
    );
    if !headers.contains_key(header::CACHE_CONTROL) {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }

    res
}

pub fn create_router(state: Arc<AppState>) -> Router {
    let cors_layer = build_cors_layer(&state.config);

    // Registra únicamente método y ruta (sin query string) para no filtrar tokens en logs
    let safe_trace = TraceLayer::new_for_http().make_span_with(|req: &Request<_>| {
        tracing::info_span!(
            "http_request",
            method = %req.method(),
            path = %req.uri().path(),
        )
    });

    // Sub-router exclusivo de Trabajadores (llave individual por dispositivo + Rate Limiting)
    let worker_routes = Router::new()
        .route("/api/worker/washes/{id}", put(worker::upsert_worker_wash))
        .route(
            "/api/worker/washes/{id}/photos",
            post(worker::upload_worker_photo),
        );

    // Sub-router exclusivo del Encargado/Admin (blindado con JWT Bearer + validación de token_version)
    let admin_routes = Router::new()
        .route("/api/auth/me", get(manager::manager_me))
        .route(
            "/api/auth/change-password",
            post(manager::manager_change_password),
        )
        .route("/api/auth/logout-all", post(manager::manager_logout_all))
        .route(
            "/api/admin/devices",
            get(manager::list_worker_devices).post(manager::create_worker_device),
        )
        .route(
            "/api/admin/devices/{id}/revoke",
            post(manager::revoke_worker_device),
        )
        .route("/api/admin/audit", get(manager::list_audit_logs))
        .route("/api/washes", get(manager::list_washes))
        .route("/ws", get(ws_handler))
        .route(
            "/uploads/{wash_id}/{filename}",
            get(manager::serve_protected_photo),
        )
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            require_manager_middleware,
        ));

    Router::new()
        .route("/api/health", get(health))
        .route("/api/auth/login", post(manager::manager_login))
        .merge(worker_routes)
        .merge(admin_routes)
        .layer(DefaultBodyLimit::max(12 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            concurrency_and_timeout_middleware,
        ))
        .layer(middleware::from_fn(security_headers_middleware))
        .layer(cors_layer)
        .layer(safe_trace)
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{net::SocketAddr, path::PathBuf};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
    };

    use crate::{auth::create_jwt, models::ManagerRecord};

    fn test_config(uploads_dir: PathBuf) -> AppConfig {
        AppConfig {
            server_addr: "127.0.0.1:0".into(),
            public_https_url: Some("https://192.168.1.100:8443".into()),
            trust_proxy_headers: true,
            sql_host: "127.0.0.1".into(),
            sql_port: 1433,
            sql_db: "LavadoCamionesDB".into(),
            sql_user: "lavado_app".into(),
            sql_pass: "test_password_not_used_in_middleware_tests".into(),
            sql_trust_cert: true,
            uploads_dir,
            jwt_secret: "test_jwt_secret_key_with_at_least_32_characters_1234".into(),
            jwt_expiration_hours: 12,
            worker_api_key: None,
            cors_allowed_origins: vec!["https://panel.lavado.local".into()],
            app_tz_offset: chrono::FixedOffset::west_opt(6 * 3600).unwrap(),
            default_manager_user: None,
            default_manager_pass: None,
        }
    }

    async fn send_raw_http(addr: SocketAddr, raw_req: &str) -> String {
        let mut stream = TcpStream::connect(addr).await.expect("connect test server");
        stream
            .write_all(raw_req.as_bytes())
            .await
            .expect("write http request");
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).await.expect("read http resp");
        String::from_utf8_lossy(&buf).into_owned()
    }

    #[tokio::test]
    async fn enforces_device_auth_token_revocation_ws_limit_cors_and_headers() {
        let temp_uploads =
            std::env::temp_dir().join(format!("lavado_test_{}", uuid::Uuid::new_v4()));
        tokio::fs::create_dir_all(&temp_uploads).await.unwrap();

        let state = Arc::new(AppState::new(test_config(temp_uploads.clone())));
        assert_eq!(state.image_semaphore.available_permits(), 4);
        let mgr_id = "22222222-2222-2222-2222-222222222222";
        state.set_cached_token_version(mgr_id, 1);

        // B6: Verificar límite de máximo 3 conexiones WebSocket por encargado
        let g1 = state.try_acquire_ws_slot(mgr_id).unwrap();
        let g2 = state.try_acquire_ws_slot(mgr_id).unwrap();
        let g3 = state.try_acquire_ws_slot(mgr_id).unwrap();
        assert!(state.try_acquire_ws_slot(mgr_id).is_err());
        drop((g1, g2, g3));
        assert!(state.try_acquire_ws_slot(mgr_id).is_ok());

        let app = create_router(state.clone());

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await;
        });

        // 1. Health + HSTS + Security headers + bloqueo CORS a origen no autorizado
        let resp_evil_origin = send_raw_http(
            addr,
            "GET /api/health HTTP/1.1\r\nHost: localhost\r\nOrigin: https://evil.example\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(resp_evil_origin.starts_with("HTTP/1.1 200 OK"));
        let lower = resp_evil_origin.to_ascii_lowercase();
        assert!(lower.contains("x-content-type-options: nosniff"));
        assert!(lower.contains("x-frame-options: deny"));
        assert!(lower.contains("referrer-policy: no-referrer"));
        assert!(lower.contains("strict-transport-security: max-age=31536000"));
        assert!(lower.contains("cache-control: no-store"));
        assert!(!lower.contains("access-control-allow-origin: https://evil.example"));
        assert!(!lower.contains("access-control-allow-origin: *"));

        // 2. Origen explícitamente permitido en CORS_ALLOWED_ORIGINS sí recibe cabecera
        let resp_good_origin = send_raw_http(
            addr,
            "GET /api/health HTTP/1.1\r\nHost: localhost\r\nOrigin: https://panel.lavado.local\r\nConnection: close\r\n\r\n",
        )
        .await;
        assert!(resp_good_origin
            .to_ascii_lowercase()
            .contains("access-control-allow-origin: https://panel.lavado.local"));

        // 3. Ruta de trabajador rechaza peticiones sin llave de dispositivo (401)
        let resp_worker_no_key = send_raw_http(
            addr,
            "PUT /api/worker/washes/11111111-1111-1111-1111-111111111111 HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: 42\r\nConnection: close\r\n\r\n{\"truck_number\":\"TR-01\",\"interior_wash\":false}",
        )
        .await;
        assert!(resp_worker_no_key.starts_with("HTTP/1.1 401 Unauthorized"));

        // 4. Rutas admin (/api/washes, /api/admin/devices, /uploads y /ws?token=...) rechazan acceso sin Bearer
        for path in [
            "/api/washes",
            "/api/auth/me",
            "/api/admin/devices",
            "/uploads/11111111-1111-1111-1111-111111111111/BEFORE_test.jpg",
            "/ws?token=fake_query_token",
        ] {
            let resp = send_raw_http(
                addr,
                &format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"),
            )
            .await;
            assert!(
                resp.starts_with("HTTP/1.1 401 Unauthorized"),
                "Se esperaba 401 en {path}, se recibió: {resp}"
            );
        }

        // 5. Con JWT válido (token_version = 1), /uploads bloquea nombres maliciosos (400)
        let token_v1 = create_jwt(
            &ManagerRecord {
                id: mgr_id.into(),
                username: "encargado".into(),
                password_hash: String::new(),
                display_name: "Encargado".into(),
                token_version: 1,
                must_change_password: false,
                failed_attempts: 0,
            },
            &state.config.jwt_secret,
            12,
        )
        .unwrap();

        let resp_bad_photo = send_raw_http(
            addr,
            &format!(
                "GET /uploads/11111111-1111-1111-1111-111111111111/..secret.jpg HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {token_v1}\r\nConnection: close\r\n\r\n"
            ),
        )
        .await;
        assert!(resp_bad_photo.starts_with("HTTP/1.1 400 Bad Request"));

        // 6. A1: Al incrementar token_version (cambio de clave o logout-all), el token v1 queda revocado al instante (401)
        state.set_cached_token_version(mgr_id, 2);
        let resp_revoked = send_raw_http(
            addr,
            &format!(
                "GET /uploads/11111111-1111-1111-1111-111111111111/BEFORE_test.jpg HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {token_v1}\r\nConnection: close\r\n\r\n"
            ),
        )
        .await;
        assert!(resp_revoked.starts_with("HTTP/1.1 401 Unauthorized"));

        let _ = tokio::fs::remove_dir_all(&temp_uploads).await;
    }
}
