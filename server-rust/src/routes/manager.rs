use std::sync::Arc;

use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::Response,
    Json,
};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::{
        create_jwt, generate_device_api_key, hash_password_async, validate_password_strength,
        verify_password_async, AuthManager, ClientIp,
    },
    error::AppError,
    models::{
        AuditEntry, AuditLogDto, ChangePasswordRequest, CreateDeviceRequest, CreateDeviceResponse,
        ListWashesQuery, LoginRequest, ManagerRecord, WashDto, WorkerDeviceDto,
    },
    state::AppState,
};

pub async fn manager_login(
    ClientIp(ip): ClientIp,
    State(state): State<Arc<AppState>>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<Value>, AppError> {
    // M2: Bloquea ráfagas paralelas desde una misma IP antes de tocar BD o Argon2
    let _inflight_guard = state.try_acquire_ip_login(ip)?;

    let username = req.username.trim();
    let username_lower = username.to_ascii_lowercase();
    let user_ip_key = (ip, username_lower.clone());

    // M1 + M2: Reserva el intento por (IP, usuario) y por IP global ANTES de ejecutar Argon2
    if !state.login_user_ip_limiter.check_and_record(user_ip_key.clone())
        || !state.login_ip_spray_limiter.check_and_record(ip)
    {
        return Err(AppError::TooManyRequests(
            "Demasiados intentos de inicio de sesión fallidos. Espera 5 minutos.".into(),
        ));
    }

    if username.is_empty()
        || username.len() > 100
        || req.password.is_empty()
        || req.password.len() > 256
    {
        let delay = state.login_failures.register_failure(&username_lower);
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        return Err(AppError::Unauthorized(
            "Usuario o contraseña incorrectos".into(),
        ));
    }

    let maybe_manager = state.db.find_manager_by_username(username).await?;
    let ip_str = ip.to_string();

    // B + M3 + Anti-enumeración: ejecuta siempre Argon2 en spawn_blocking acotado a 4 hilos,
    // sin bloqueo total de cuenta ni mensajes que revelen si el usuario existe.
    let manager = match maybe_manager {
        Some(mgr) => {
            match verify_password_async(&state, req.password.clone(), mgr.password_hash.clone())
                .await
            {
                Ok(()) => mgr,
                Err(AppError::Unauthorized(_)) => {
                    let attempt_num = mgr.failed_attempts + 1;
                    let detail_msg = format!("invalid_password attempt={attempt_num}");
                    let _ = state.db.record_manager_login_failure(&mgr.id).await;
                    state
                        .audit(AuditEntry {
                            actor_type: "MANAGER",
                            actor_id: &mgr.username,
                            action: "LOGIN_FAILED",
                            target_id: Some(&mgr.id),
                            client_ip: &ip_str,
                            details: Some(&detail_msg),
                        })
                        .await;
                    let delay = state.login_failures.register_failure(&username_lower);
                    if !delay.is_zero() {
                        tokio::time::sleep(delay).await;
                    }
                    return Err(AppError::Unauthorized(
                        "Usuario o contraseña incorrectos".into(),
                    ));
                }
                Err(other) => return Err(other),
            }
        }
        None => {
            if let Err(AppError::ServiceUnavailable(msg)) = verify_password_async(
                &state,
                req.password.clone(),
                state.dummy_password_hash.clone(),
            )
            .await
            {
                return Err(AppError::ServiceUnavailable(msg));
            }
            state
                .audit(AuditEntry {
                    actor_type: "ANONYMOUS",
                    actor_id: username,
                    action: "LOGIN_FAILED",
                    target_id: None,
                    client_ip: &ip_str,
                    details: Some("unknown_user"),
                })
                .await;
            let delay = state.login_failures.register_failure(&username_lower);
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            return Err(AppError::Unauthorized(
                "Usuario o contraseña incorrectos".into(),
            ));
        }
    };

    // Éxito: liberar contadores de rate limit, retrasos progresivos e intentos fallidos del usuario
    state.login_user_ip_limiter.clear(&user_ip_key);
    state.login_ip_spray_limiter.pop_last(&ip);
    state.login_failures.clear(&username_lower);
    let _ = state.db.clear_manager_login_failures(&manager.id).await;
    state.set_cached_token_version(&manager.id, manager.token_version);

    let token = create_jwt(
        &manager,
        &state.config.jwt_secret,
        state.config.jwt_expiration_hours,
    )?;

    state
        .audit(AuditEntry {
            actor_type: "MANAGER",
            actor_id: &manager.id,
            action: "LOGIN_SUCCESS",
            target_id: Some(&manager.id),
            client_ip: &ip_str,
            details: None,
        })
        .await;

    Ok(Json(json!({
        "token": token,
        "manager": {
            "id": manager.id,
            "username": manager.username,
            "display_name": manager.display_name,
            "must_change_password": manager.must_change_password
        }
    })))
}

pub async fn manager_me(
    AuthManager(claims): AuthManager,
    State(state): State<Arc<AppState>>,
) -> Json<Value> {
    let must_change = match state.db.find_manager_by_id(&claims.sub).await {
        Ok(Some(mgr)) => mgr.must_change_password,
        _ => false,
    };

    Json(json!({
        "id": claims.sub,
        "username": claims.username,
        "display_name": claims.display_name,
        "role": claims.role,
        "token_version": claims.token_version,
        "must_change_password": must_change,
        "exp": claims.exp,
    }))
}

/// A1 + M7 + M8: Cambia la contraseña con política fuerte, limpia `must_change_password`,
/// incrementa `token_version` (revocando cualquier token robado previo) y emite un nuevo JWT.
pub async fn manager_change_password(
    AuthManager(claims): AuthManager,
    ClientIp(ip): ClientIp,
    State(state): State<Arc<AppState>>,
    Json(req): Json<ChangePasswordRequest>,
) -> Result<Json<Value>, AppError> {
    if req.new_password == req.current_password {
        return Err(AppError::BadRequest(
            "La nueva contraseña debe ser diferente a la contraseña actual".into(),
        ));
    }

    validate_password_strength(&req.new_password, &claims.username)?;

    let manager = state
        .db
        .find_manager_by_id(&claims.sub)
        .await?
        .ok_or_else(|| AppError::NotFound("Cuenta de encargado no encontrada".into()))?;

    verify_password_async(
        &state,
        req.current_password.clone(),
        manager.password_hash.clone(),
    )
    .await?;

    let new_hash = hash_password_async(&state, req.new_password.clone()).await?;
    let new_version = state
        .db
        .update_manager_password_and_bump_version(&manager.id, &new_hash)
        .await?;

    state.set_cached_token_version(&manager.id, new_version);

    let updated_manager = ManagerRecord {
        token_version: new_version,
        must_change_password: false,
        ..manager
    };

    let fresh_token = create_jwt(
        &updated_manager,
        &state.config.jwt_secret,
        state.config.jwt_expiration_hours,
    )?;

    let ip_str = ip.to_string();
    state
        .audit(AuditEntry {
            actor_type: "MANAGER",
            actor_id: &updated_manager.id,
            action: "PASSWORD_CHANGED",
            target_id: Some(&updated_manager.id),
            client_ip: &ip_str,
            details: Some("token_version_bumped"),
        })
        .await;

    Ok(Json(json!({
        "status": "password_updated",
        "token": fresh_token,
        "must_change_password": false
    })))
}

/// A1: Revoca inmediatamente todos los JWT y WebSockets activos de la cuenta.
pub async fn manager_logout_all(
    AuthManager(claims): AuthManager,
    ClientIp(ip): ClientIp,
    State(state): State<Arc<AppState>>,
) -> Result<Json<Value>, AppError> {
    let new_version = state.db.bump_manager_token_version(&claims.sub).await?;
    state.set_cached_token_version(&claims.sub, new_version);

    let ip_str = ip.to_string();
    state
        .audit(AuditEntry {
            actor_type: "MANAGER",
            actor_id: &claims.sub,
            action: "TOKENS_REVOKED",
            target_id: Some(&claims.sub),
            client_ip: &ip_str,
            details: None,
        })
        .await;

    Ok(Json(json!({
        "status": "all_sessions_revoked",
        "token_version": new_version
    })))
}

// ============================================================================
// Gestión de Dispositivos Android por QR y Bitácora (C3 + A5)
// ============================================================================

pub async fn list_worker_devices(
    _auth: AuthManager,
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<WorkerDeviceDto>>, AppError> {
    let devices = state.db.list_worker_devices().await?;
    Ok(Json(devices))
}

pub async fn create_worker_device(
    AuthManager(claims): AuthManager,
    ClientIp(ip): ClientIp,
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateDeviceRequest>,
) -> Result<Json<CreateDeviceResponse>, AppError> {
    let clean_name = req.device_name.trim();
    if clean_name.is_empty() || clean_name.len() > 80 {
        return Err(AppError::BadRequest(
            "El nombre del dispositivo es obligatorio (máximo 80 caracteres)".into(),
        ));
    }

    let device_id = Uuid::new_v4().to_string();
    let (raw_key, key_hash, key_prefix) = generate_device_api_key()?;

    let device = state
        .db
        .create_worker_device(&device_id, clean_name, &key_hash, &key_prefix, &claims.sub)
        .await?;

    let effective_url = req
        .server_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.trim_end_matches('/').to_string())
        .or_else(|| state.config.public_https_url.clone())
        .unwrap_or_default();

    let qr_payload = serde_json::to_string(&json!({
        "v": 1,
        "url": effective_url,
        "device_id": device.id,
        "device_name": device.device_name,
        "api_key": raw_key,
    }))
    .map_err(|e| AppError::Internal(format!("Error serializando QR: {e}")))?;

    let ip_str = ip.to_string();
    state
        .audit(AuditEntry {
            actor_type: "MANAGER",
            actor_id: &claims.sub,
            action: "DEVICE_CREATED",
            target_id: Some(&device.id),
            client_ip: &ip_str,
            details: Some(clean_name),
        })
        .await;

    Ok(Json(CreateDeviceResponse {
        device,
        api_key: raw_key,
        qr_payload,
    }))
}

pub async fn revoke_worker_device(
    AuthManager(claims): AuthManager,
    ClientIp(ip): ClientIp,
    Path(device_id): Path<String>,
    State(state): State<Arc<AppState>>,
) -> Result<Json<Value>, AppError> {
    let canonical_id = Uuid::parse_str(device_id.trim())
        .map(|u| u.to_string())
        .map_err(|_| AppError::BadRequest("Identificador de dispositivo inválido".into()))?;

    let found = state.db.revoke_worker_device(&canonical_id).await?;
    if !found {
        return Err(AppError::NotFound("Dispositivo no encontrado".into()));
    }

    let ip_str = ip.to_string();
    state
        .audit(AuditEntry {
            actor_type: "MANAGER",
            actor_id: &claims.sub,
            action: "DEVICE_REVOKED",
            target_id: Some(&canonical_id),
            client_ip: &ip_str,
            details: None,
        })
        .await;

    Ok(Json(json!({ "status": "device_revoked", "id": canonical_id })))
}

pub async fn list_audit_logs(
    _auth: AuthManager,
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<AuditLogDto>>, AppError> {
    let logs = state.db.list_audit_logs(100).await?;
    Ok(Json(logs))
}

// ============================================================================
// Consultas de Lavados y Fotografías Protegidas
// ============================================================================

pub async fn list_washes(
    _auth: AuthManager,
    Query(query): Query<ListWashesQuery>,
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<WashDto>>, AppError> {
    let washes = state
        .db
        .list_washes(query.date.as_deref(), query.tz.as_deref())
        .await?;
    Ok(Json(washes))
}

/// Sirve fotografías de evidencia únicamente a encargados autenticados con JWT válido y activo,
/// bloqueando cualquier intento de Path Traversal o lectura de archivos fuera de `uploads/`.
pub async fn serve_protected_photo(
    _auth: AuthManager,
    Path((wash_id, filename)): Path<(String, String)>,
    State(state): State<Arc<AppState>>,
) -> Result<Response, AppError> {
    let canonical_wash_id = Uuid::parse_str(wash_id.trim())
        .map(|u| u.to_string())
        .map_err(|_| AppError::BadRequest("Identificador de lavado inválido".into()))?;

    let clean_name = filename.trim();
    let valid_chars = clean_name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
    let valid_prefix = clean_name.starts_with("BEFORE_") || clean_name.starts_with("AFTER_");

    if !valid_chars || !valid_prefix || clean_name.contains("..") {
        return Err(AppError::BadRequest("Nombre de archivo no permitido".into()));
    }

    let content_type = if clean_name.ends_with(".jpg") || clean_name.ends_with(".jpeg") {
        "image/jpeg"
    } else if clean_name.ends_with(".png") {
        "image/png"
    } else if clean_name.ends_with(".webp") {
        "image/webp"
    } else {
        return Err(AppError::BadRequest("Extensión de imagen inválida".into()));
    };

    let disk_path = state
        .config
        .uploads_dir
        .join(&canonical_wash_id)
        .join(clean_name);

    let bytes = match tokio::fs::read(&disk_path).await {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(AppError::NotFound("Fotografía no encontrada".into()));
        }
        Err(e) => return Err(AppError::Io(e)),
    };

    let mut resp = Response::new(Body::from(bytes));
    *resp.status_mut() = StatusCode::OK;
    resp.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=3600"),
    );
    resp.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );

    Ok(resp)
}
