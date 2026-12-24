use std::sync::Arc;

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use axum::{
    async_trait,
    extract::FromRequestParts,
    http::{header, request::Parts},
};
use chrono::Utc;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use password_hash::SaltString;
use rand_core::OsRng;
use serde::{Deserialize, Serialize};

use crate::{error::AppError, models::ManagerRecord, state::AppState};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub username: String,
    pub display_name: String,
    pub exp: usize,
}

pub fn hash_password(plain: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(plain.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(format!("Error cifrando contraseña: {e}")))
}

pub fn verify_password(plain: &str, hash: &str) -> Result<(), AppError> {
    let parsed = PasswordHash::new(hash)
        .map_err(|e| AppError::Internal(format!("Hash inválido: {e}")))?;

    Argon2::default()
        .verify_password(plain.as_bytes(), &parsed)
        .map_err(|_| AppError::Unauthorized("Usuario o contraseña incorrectos".into()))
}

pub fn create_jwt(user: &ManagerRecord, secret: &str, hours: i64) -> Result<String, AppError> {
    let exp = (Utc::now().timestamp() + hours * 3600) as usize;
    let claims = Claims {
        sub: user.id.clone(),
        username: user.username.clone(),
        display_name: user.display_name.clone(),
        exp,
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| AppError::Internal(format!("Error generando JWT: {e}")))
}

pub fn verify_jwt(token: &str, secret: &str) -> Result<Claims, AppError> {
    decode::<Claims>(
        token.trim(),
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .map(|data| data.claims)
    .map_err(|_| AppError::Unauthorized("Token inválido o expirado".into()))
}

/// Extractor para proteger automáticamente las rutas del Encargado
pub struct AuthManager(pub Claims);

#[async_trait]
impl FromRequestParts<Arc<AppState>> for AuthManager {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|h| h.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer ").or_else(|| s.strip_prefix("bearer ")))
            .ok_or_else(|| AppError::Unauthorized("Falta encabezado Bearer token".into()))?;

        let claims = verify_jwt(token, &state.config.jwt_secret)?;
        Ok(AuthManager(claims))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jwt_roundtrip_works_without_panic() {
        let manager = ManagerRecord {
            id: "11111111-1111-1111-1111-111111111111".into(),
            username: "encargado".into(),
            password_hash: "dummy".into(),
            display_name: "Encargado General".into(),
        };
        let secret = "secreto_de_prueba_con_mas_de_32_caracteres_ok";
        let token = create_jwt(&manager, secret, 24).expect("debe firmar JWT");
        let claims = verify_jwt(&token, secret).expect("debe verificar JWT");
        assert_eq!(claims.username, "encargado");
    }
}