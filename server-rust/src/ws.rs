use std::{sync::Arc, time::Duration};

use axum::{
    extract::{
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
        State,
    },
    response::IntoResponse,
};
use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use tokio::sync::broadcast::error::RecvError;

use crate::{
    auth::{AuthManager, Claims},
    error::AppError,
    models::WsEvent,
    state::{AppState, WsConnectionGuard},
};

/// Conexión WebSocket exclusiva para Encargados autenticados mediante `Authorization: Bearer`.
/// - B6: Limita las conexiones simultáneas por encargado (máx. 3).
/// - A2: Cierra automáticamente el socket en cuanto expira `claims.exp` o se revoca `token_version`.
pub async fn ws_handler(
    AuthManager(claims): AuthManager,
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
) -> Result<impl IntoResponse, AppError> {
    let now_ts = Utc::now().timestamp();
    if (claims.exp as i64) <= now_ts {
        return Err(AppError::Unauthorized("El token ha expirado".into()));
    }

    let slot_guard = state.try_acquire_ws_slot(&claims.sub)?;

    Ok(ws.on_upgrade(move |socket| handle_socket(socket, state, claims, slot_guard)))
}

async fn handle_socket(
    socket: WebSocket,
    state: Arc<AppState>,
    claims: Claims,
    _slot_guard: WsConnectionGuard,
) {
    let (mut sender, mut receiver) = socket.split();
    let mut rx = state.ws_tx.subscribe();
    let mut ping_interval = tokio::time::interval(Duration::from_secs(25));
    ping_interval.tick().await;

    let remaining_secs = (claims.exp as i64 - Utc::now().timestamp()).max(1) as u64;
    let token_expiry = tokio::time::sleep(Duration::from_secs(remaining_secs));
    tokio::pin!(token_expiry);

    if let Ok(welcome) = serde_json::to_string(&WsEvent {
        event: "connected".into(),
        timestamp: Utc::now().to_rfc3339(),
        wash: None,
    }) {
        let _ = sender.send(Message::Text(welcome.into())).await;
    }

    loop {
        tokio::select! {
            _ = &mut token_expiry => {
                // A2: Cierre puntual al expirar el JWT
                let _ = sender
                    .send(Message::Close(Some(CloseFrame {
                        code: 4001,
                        reason: "token_expired".into(),
                    })))
                    .await;
                break;
            }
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
                // A1 + A2: Revalidar en cada heartbeat que la sesión no haya sido revocada
                if state
                    .verify_active_token_version(&claims.sub, claims.token_version)
                    .await
                    .is_err()
                {
                    let _ = sender
                        .send(Message::Close(Some(CloseFrame {
                            code: 4001,
                            reason: "token_revoked".into(),
                        })))
                        .await;
                    break;
                }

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
