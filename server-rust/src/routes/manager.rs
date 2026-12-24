use std::sync::Arc;

use axum::{
    extract::{Query, State},
    Json,
};
use serde_json::{json, Value};

use crate::{
    auth::{create_jwt, verify_password, AuthManager},
    error::AppError,
    models::{ListWashesQuery, LoginRequest, WashDto},
    state::AppState,
};

pub async fn manager_login(
    State(state): State<Arc<AppState>>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<Value>, AppError> {
    let manager = state
        .db
        .find_manager_by_username(req.username.trim())
        .await?
        .ok_or_else(|| AppError::Unauthorized("Usuario o contraseña incorrectos".into()))?;

    verify_password(&req.password, &manager.password_hash)?;

    let token = create_jwt(
        &manager,
        &state.config.jwt_secret,
        state.config.jwt_expiration_hours,
    )?;

    Ok(Json(json!({
        "token": token,
        "manager": {
            "id": manager.id,
            "username": manager.username,
            "display_name": manager.display_name
        }
    })))
}

pub async fn manager_me(AuthManager(claims): AuthManager) -> Json<Value> {
    Json(json!({
        "id": claims.sub,
        "username": claims.username,
        "display_name": claims.display_name,
        "exp": claims.exp,
    }))
}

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