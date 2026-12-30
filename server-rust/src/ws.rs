use std::{sync::Arc, time::Duration};

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Query, State,
    },
    http::{header, HeaderMap},
    response::IntoResponse,
};
use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use tokio::sync::broadcast::error::RecvError;

use crate::{
    auth::verify_jwt,
    error::AppError,
    models::{WsEvent, WsQuery},
    state::AppState,
};

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    Query(q): Query<WsQuery>,
    State(state): State<Arc<AppState>>,
) -> Result<impl IntoResponse, AppError> {
    // Soporta Authorization: Bearer <token> (recomendado, no aparece en URL)
    // con fallback a ?token=<token> por compatibilidad con clientes existentes.
    let bearer_token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer ").or_else(|| s.strip_prefix("bearer ")));

    let token = bearer_token
        .or(q.token.as_deref())
        .ok_or_else(|| AppError::Unauthorized("Token requerido para WebSocket".into()))?;

    verify_jwt(token, &state.config.jwt_secret)?;
    Ok(ws.on_upgrade(move |socket| handle_socket(socket, state)))
}

async fn handle_socket(socket: WebSocket, state: Arc<AppState>) {
    let (mut sender, mut receiver) = socket.split();
    let mut rx = state.ws_tx.subscribe();
    let mut ping_interval = tokio::time::interval(Duration::from_secs(25));
    // Consumir el primer tick inmediato
    ping_interval.tick().await;

    if let Ok(welcome) = serde_json::to_string(&WsEvent {
        event: "connected".into(),
        timestamp: Utc::now().to_rfc3339(),
        wash: None,
    }) {
        let _ = sender.send(Message::Text(welcome.into())).await;
    }

    loop {
        tokio::select! {
            res = rx.recv() => {
                match res {
                    Ok(msg) => {
                        if sender.send(Message::Text(msg.into())).await.is_err() {
                            break;
                        }
                    }
                    Err(RecvError::Lagged(skipped)) => {
                        tracing::warn!("Cliente WebSocket atrasado, omitió {skipped} eventos");
                        if let Ok(resync) = serde_json::to_string(&WsEvent {
                            event: "resync_required".into(),
                            timestamp: Utc::now().to_rfc3339(),
                            wash: None,
                        }) {
                            if sender.send(Message::Text(resync.into())).await.is_err() {
                                break;
                            }
                        }
                    }
                    Err(RecvError::Closed) => break,
                }
            }
            _ = ping_interval.tick() => {
                if sender.send(Message::Ping(Vec::new().into())).await.is_err() {
                    break;
                }
            }
            incoming = receiver.next() => {
                if matches!(incoming, Some(Ok(Message::Close(_))) | None) {
                    break;
                }
            }
        }
    }
}
