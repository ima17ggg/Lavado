use std::{
    convert::Infallible,
    fmt::Write as _,
    hint::black_box,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::Arc,
    time::Duration,
};

use argon2::{
    password_hash::{phc::PasswordHash, PasswordHasher, PasswordVerifier},
    Argon2,
};
use axum::{
    body::Body,
    extract::{ConnectInfo, FromRequestParts, State},
    http::{header, request::Parts, HeaderMap, Request},
    middleware::Next,
    response::Response,
};
use chrono::Utc;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{error::AppError, models::ManagerRecord, state::AppState};

const JWT_ISSUER: &str = "lavado-camiones-server";
const JWT_AUDIENCE: &str = "control-lavado-admin";
const ROLE_MANAGER: &str = "manager";

const COMMON_WEAK_PASSWORDS: &[&str] = &[
    "123456789012",
    "123456789abc",
    "password1234",
    "password12345",
    "qwerty123456",
    "qwertyuiop12",
    "administrador",
    "administrador1",
    "lavado123456",
    "lavadocamiones",
    "controllavado",
    "encargado123",
    "encargado2026",
    "encargado2027",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub username: String,
    pub display_name: String,
    pub role: String,
    #[serde(default = "default_token_version")]
    pub token_version: i32,
    pub iss: String,
    pub aud: String,
    pub iat: usize,
    pub exp: usize,
}

fn default_token_version() -> i32 {
    1
}

/// Comparación en tiempo constante para evitar ataques de canal lateral (timing side-channel).
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= black_box(x ^ y);
    }
    black_box(diff) == 0
}

pub fn sha256_hex(input: &[u8]) -> String {
    let digest = Sha256::digest(input);
    let bytes: &[u8] = digest.as_ref();
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Genera una llave criptográfica de 256 bits por dispositivo (`wdev_<64-hex>`), su hash SHA-256 y su prefijo visible.
pub fn generate_device_api_key() -> Result<(String, String, String), AppError> {
    let mut random_bytes = [0u8; 32];
    getrandom::fill(&mut random_bytes)
        .map_err(|e| AppError::Internal(format!("Fallo de entropía del sistema: {e}")))?;

    let mut hex_part = String::with_capacity(64);
    for b in random_bytes {
        let _ = write!(&mut hex_part, "{b:02x}");
    }

    let raw_key = format!("wdev_{hex_part}");
    let key_hash = sha256_hex(raw_key.as_bytes());
    let key_prefix = raw_key[..13].to_string(); // "wdev_" + 8 chars
    Ok((raw_key, key_hash, key_prefix))
}

/// M7: Política estricta de contraseñas (mínimo 12 caracteres, diversidad, sin usuario ni claves comunes).
pub fn validate_password_strength(new_pw: &str, username: &str) -> Result<(), AppError> {
    let char_count = new_pw.chars().count();
    if !(12..=256).contains(&char_count) {
        return Err(AppError::BadRequest(
            "La nueva contraseña debe tener entre 12 y 256 caracteres".into(),
        ));
    }

    if new_pw.trim().is_empty() {
        return Err(AppError::BadRequest(
            "La contraseña no puede consistir solo en espacios".into(),
        ));
    }

    let lower = new_pw.to_ascii_lowercase();
    let clean_user = username.trim().to_ascii_lowercase();
    if clean_user.len() >= 3 && lower.contains(&clean_user) {
        return Err(AppError::BadRequest(
            "La contraseña no puede contener tu nombre de usuario".into(),
        ));
    }

    if COMMON_WEAK_PASSWORDS.iter().any(|&w| lower == w || lower.contains(w)) {
        return Err(AppError::BadRequest(
            "La contraseña elegida es demasiado común; usa una combinación única".into(),
        ));
    }

    let first_char = new_pw.chars().next().unwrap_or('\0');
    if new_pw.chars().all(|c| c == first_char) {
        return Err(AppError::BadRequest(
            "La contraseña no puede repetir un único carácter".into(),
        ));
    }

    let has_alpha = new_pw.chars().any(|c| c.is_alphabetic());
    let has_digit_or_symbol = new_pw
        .chars()
        .any(|c| c.is_ascii_digit() || c.is_ascii_punctuation() || (!c.is_alphanumeric() && !c.is_whitespace()));

    if !has_alpha || !has_digit_or_symbol {
        return Err(AppError::BadRequest(
            "La contraseña debe combinar letras con al menos un número o símbolo".into(),
        ));
    }

    Ok(())
}

/// Uso exclusivo en arranque o dentro de `spawn_blocking`.
pub fn hash_password_sync(plain: &str) -> Result<String, AppError> {
    Argon2::default()
        .hash_password(plain.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(format!("Error cifrando contraseña: {e}")))
}

fn verify_password_sync(plain: &str, hash: &str) -> Result<(), AppError> {
    let parsed = PasswordHash::new(hash)
        .map_err(|e| AppError::Internal(format!("Hash inválido: {e}")))?;

    Argon2::default()
        .verify_password(plain.as_bytes(), &parsed)
        .map_err(|_| AppError::Unauthorized("Usuario o contraseña incorrectos".into()))
}

/// M3: Ejecuta Argon2id en `spawn_blocking` acotado por un semáforo global de 4 permisos.
pub async fn hash_password_async(state: &AppState, plain: String) -> Result<String, AppError> {
    let _permit = tokio::time::timeout(
        Duration::from_secs(10),
        state.argon2_semaphore.clone().acquire_owned(),
    )
    .await
    .map_err(|_| {
        AppError::ServiceUnavailable("Servidor ocupado verificando credenciales, reintenta".into())
    })?
    .map_err(|_| AppError::Internal("Semáforo Argon2 cerrado".into()))?;

    tokio::task::spawn_blocking(move || hash_password_sync(&plain))
        .await
        .map_err(|e| AppError::Internal(format!("Fallo en hilo Argon2: {e}")))?
}

/// M3: Verifica Argon2id en `spawn_blocking` acotado por un semáforo global de 4 permisos.
pub async fn verify_password_async(
    state: &AppState,
    plain: String,
    hash: String,
) -> Result<(), AppError> {
    let _permit = tokio::time::timeout(
        Duration::from_secs(10),
        state.argon2_semaphore.clone().acquire_owned(),
    )
    .await
    .map_err(|_| {
        AppError::ServiceUnavailable("Servidor ocupado verificando credenciales, reintenta".into())
    })?
    .map_err(|_| AppError::Internal("Semáforo Argon2 cerrado".into()))?;

    tokio::task::spawn_blocking(move || verify_password_sync(&plain, &hash))
        .await
        .map_err(|e| AppError::Internal(format!("Fallo en hilo Argon2: {e}")))?
}

pub fn create_jwt(user: &ManagerRecord, secret: &str, hours: i64) -> Result<String, AppError> {
    let now = Utc::now().timestamp();
    let exp = (now + hours * 3600) as usize;
    let claims = Claims {
        sub: user.id.clone(),
        username: user.username.clone(),
        display_name: user.display_name.clone(),
        role: ROLE_MANAGER.to_string(),
        token_version: user.token_version,
        iss: JWT_ISSUER.to_string(),
        aud: JWT_AUDIENCE.to_string(),
        iat: now as usize,
        exp,
    };

    let key = EncodingKey::from_secret(secret.as_bytes())
        .map_err(|e| AppError::Internal(format!("Clave JWT inválida: {e}")))?;

    encode(&Header::new(Algorithm::HS256), &claims, &key)
        .map_err(|e| AppError::Internal(format!("Error generando JWT: {e}")))
}

pub fn verify_jwt(token: &str, secret: &str) -> Result<Claims, AppError> {
    let key = DecodingKey::from_secret(secret.as_bytes())
        .map_err(|e| AppError::Internal(format!("Clave JWT inválida: {e}")))?;

    let mut validation = Validation::new(Algorithm::HS256);
    validation.validate_exp = true;
    validation.leeway = 15;
    validation.set_issuer(&[JWT_ISSUER]);
    validation.set_audience(&[JWT_AUDIENCE]);

    let claims = decode::<Claims>(token.trim(), &key, &validation)
        .map(|data| data.claims)
        .map_err(|_| AppError::Unauthorized("Sesión inválida o expirada".into()))?;

    if claims.role != ROLE_MANAGER {
        return Err(AppError::Forbidden("Permisos insuficientes".into()));
    }

    Ok(claims)
}

pub fn extract_bearer_from_headers(headers: &HeaderMap) -> Result<&str, AppError> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|s| {
            s.strip_prefix("Bearer ")
                .or_else(|| s.strip_prefix("bearer "))
        })
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::Unauthorized("Autenticación Bearer requerida".into()))
}

/// Middleware administrativo: verifica firma, expiración Y `token_version` activo en BD (A1).
pub async fn require_manager_middleware(
    State(state): State<Arc<AppState>>,
    mut req: Request<Body>,
    next: Next,
) -> Result<Response, AppError> {
    let token = extract_bearer_from_headers(req.headers())?;
    let claims = verify_jwt(token, &state.config.jwt_secret)?;
    state
        .verify_active_token_version(&claims.sub, claims.token_version)
        .await?;
    req.extensions_mut().insert(claims);
    Ok(next.run(req).await)
}

/// Extractor para rutas exclusivas del Encargado (Admin)
pub struct AuthManager(pub Claims);

impl FromRequestParts<Arc<AppState>> for AuthManager {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        if let Some(claims) = parts.extensions.get::<Claims>().cloned() {
            return Ok(AuthManager(claims));
        }

        let token = extract_bearer_from_headers(&parts.headers)?;
        let claims = verify_jwt(token, &state.config.jwt_secret)?;
        state
            .verify_active_token_version(&claims.sub, claims.token_version)
            .await?;
        Ok(AuthManager(claims))
    }
}

/// Extractor de IP real del cliente: solo acepta `X-Real-IP` / `X-Forwarded-For` si la conexión TCP
/// proviene directamente del proxy inverso local (`127.0.0.1` / `::1`) y `trust_proxy_headers` está activo.
#[derive(Debug, Clone, Copy)]
pub struct ClientIp(pub IpAddr);

fn extract_forwarded_ip(headers: &HeaderMap) -> Option<IpAddr> {
    if let Some(real_ip) = headers
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<IpAddr>().ok())
    {
        return Some(real_ip);
    }

    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|raw| {
            raw.split(',')
                .next()
                .and_then(|first| first.trim().parse::<IpAddr>().ok())
        })
}

impl FromRequestParts<Arc<AppState>> for ClientIp {
    type Rejection = Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let peer_ip = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ci| ci.0.ip())
            .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));

        let resolved = if peer_ip.is_loopback() && state.config.trust_proxy_headers {
            extract_forwarded_ip(&parts.headers).unwrap_or(peer_ip)
        } else {
            peer_ip
        };

        Ok(ClientIp(resolved))
    }
}

/// Extractor de autenticación de dispositivos Android:
/// valida llaves individuales en `dbo.worker_devices` (revocables al instante) o llave de respaldo opcional.
#[derive(Debug, Clone)]
pub struct WorkerAuth {
    pub device_id: Option<String>,
    pub device_name: String,
}

impl FromRequestParts<Arc<AppState>> for WorkerAuth {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let provided = parts
            .headers
            .get("x-worker-api-key")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .unwrap_or("");

        if provided.len() < 24 || provided.len() > 200 {
            return Err(AppError::Unauthorized(
                "Dispositivo no autorizado: llave inválida o ausente".into(),
            ));
        }

        // 1. Verificar contra dispositivos individuales registrados por QR en SQL Server (C3)
        if provided.starts_with("wdev_") {
            let key_hash = sha256_hex(provided.as_bytes());
            if let Some((dev_id, dev_name)) = state.db.authenticate_worker_device(&key_hash).await? {
                return Ok(WorkerAuth {
                    device_id: Some(dev_id),
                    device_name: dev_name,
                });
            }
            return Err(AppError::Unauthorized(
                "Dispositivo revocado o no registrado. Solicita un nuevo código QR al encargado.".into(),
            ));
        }

        // 2. Respaldo opcional si se definió WORKER_API_KEY en entorno (útil en pruebas o migración)
        if let Some(ref legacy_expected) = state.config.worker_api_key {
            if constant_time_eq(provided.as_bytes(), legacy_expected.as_bytes()) {
                return Ok(WorkerAuth {
                    device_id: None,
                    device_name: "legacy-key".into(),
                });
            }
        }

        Err(AppError::Unauthorized(
            "Dispositivo no autorizado: llave inválida o revocada".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jwt_argon2_and_password_policy_work() {
        assert!(validate_password_strength("corta123!", "encargado").is_err());
        assert!(validate_password_strength("encargado_super_clave1!", "encargado").is_err());
        assert!(validate_password_strength("password1234", "admin").is_err());
        assert!(validate_password_strength("PatioNorte#2027Segura", "encargado").is_ok());

        let hash = hash_password_sync("PatioNorte#2027Segura").expect("debe cifrar con Argon2");
        verify_password_sync("PatioNorte#2027Segura", &hash).expect("debe verificar hash Argon2");

        let manager = ManagerRecord {
            id: "11111111-1111-1111-1111-111111111111".into(),
            username: "encargado".into(),
            password_hash: hash,
            display_name: "Encargado General".into(),
            token_version: 3,
            must_change_password: false,
            failed_attempts: 0,
        };
        let secret = "secreto_de_prueba_con_mas_de_32_caracteres_ok";
        let token = create_jwt(&manager, secret, 12).expect("debe firmar JWT");
        let claims = verify_jwt(&token, secret).expect("debe verificar JWT");
        assert_eq!(claims.username, "encargado");
        assert_eq!(claims.token_version, 3);
        assert_eq!(claims.role, "manager");
    }

    #[test]
    fn device_key_generation_produces_256bit_entropy_and_sha256() {
        let (raw, hash, prefix) = generate_device_api_key().expect("key gen");
        assert!(raw.starts_with("wdev_"));
        assert_eq!(raw.len(), 69);
        assert_eq!(hash.len(), 64);
        assert_eq!(prefix.len(), 13);
        assert_eq!(sha256_hex(raw.as_bytes()), hash);
    }

    #[test]
    fn constant_time_comparison_rejects_mismatches() {
        assert!(constant_time_eq(b"wk_secret_12345678901234", b"wk_secret_12345678901234"));
        assert!(!constant_time_eq(b"wk_secret_12345678901234", b"wk_secret_12345678901235"));
        assert!(!constant_time_eq(b"short", b"longer_secret"));
    }
}
