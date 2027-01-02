use std::{
    collections::HashMap,
    hash::Hash,
    net::IpAddr,
    sync::{Arc, Mutex, RwLock},
    time::{Duration, Instant},
};

use chrono::Utc;
use tokio::sync::{broadcast, Semaphore};

use crate::{
    auth::hash_password_sync,
    config::AppConfig,
    db::SqlRepository,
    error::AppError,
    models::{AuditEntry, WashDto, WsEvent},
};

const MAX_CONCURRENT_ARGON2: usize = 4;
const MAX_CONCURRENT_IMAGE_DECODES: usize = 4;
const MAX_CONCURRENT_HTTP_REQUESTS: usize = 128;
const MAX_INFLIGHT_LOGINS_PER_IP: usize = 2;
const MAX_WS_PER_MANAGER: usize = 3;
const TOKEN_VERSION_CACHE_TTL: Duration = Duration::from_secs(5);
const LOGIN_FAILURE_DECAY: Duration = Duration::from_secs(15 * 60);

/// Retraso progresivo tras intentos fallidos consecutivos de login por usuario (evita bloqueo total DoS).
/// 0–2 fallos: 0s, 3: 1s, 4: 2s, 5: 4s, 6+: 8s.
pub fn progressive_login_delay(failures: u32) -> Duration {
    if failures <= 2 {
        Duration::ZERO
    } else {
        Duration::from_secs((1u64 << (failures - 3).min(3)).min(8))
    }
}

/// Rastreador en memoria de fallos consecutivos de login por nombre de usuario (exista o no).
#[derive(Clone)]
pub struct LoginFailureTracker {
    entries: Arc<Mutex<HashMap<String, (u32, Instant)>>>,
}

impl LoginFailureTracker {
    pub fn new() -> Self {
        Self {
            entries: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Incrementa el contador para `username_lower` (reiniciando si el último fallo fue hace > 15 min)
    /// y devuelve el retraso progresivo que se debe esperar antes de responder.
    pub fn register_failure(&self, username_lower: &str) -> Duration {
        let now = Instant::now();
        let Ok(mut map) = self.entries.lock() else {
            return Duration::ZERO;
        };

        if map.len() > 4096 {
            map.retain(|_, (_, last)| now.duration_since(*last) < LOGIN_FAILURE_DECAY);
        }

        let entry = map.entry(username_lower.to_string()).or_insert((0, now));
        if now.duration_since(entry.1) > LOGIN_FAILURE_DECAY {
            entry.0 = 0;
        }
        entry.0 = entry.0.saturating_add(1);
        entry.1 = now;
        progressive_login_delay(entry.0)
    }

    pub fn clear(&self, username_lower: &str) {
        if let Ok(mut map) = self.entries.lock() {
            map.remove(username_lower);
        }
    }
}

/// Limitador genérico en memoria con ventana deslizante (por `(IP, usuario)` o por `IP`).
#[derive(Clone)]
pub struct KeyedRateLimiter<K> {
    entries: Arc<Mutex<HashMap<K, Vec<Instant>>>>,
    max_events: usize,
    window: Duration,
}

impl<K: Eq + Hash + Clone> KeyedRateLimiter<K> {
    pub fn new(max_events: usize, window: Duration) -> Self {
        Self {
            entries: Arc::new(Mutex::new(HashMap::new())),
            max_events,
            window,
        }
    }

    /// Reserva atómicamente un intento ANTES de ejecutar operaciones costosas (M2).
    /// Devuelve `false` si la clave ya alcanzó el límite dentro de la ventana.
    pub fn check_and_record(&self, key: K) -> bool {
        let now = Instant::now();
        let Ok(mut map) = self.entries.lock() else {
            return true;
        };

        if map.len() > 4096 {
            let win = self.window;
            map.retain(|_, v| {
                v.retain(|t| now.duration_since(*t) < win);
                !v.is_empty()
            });
        }

        let list = map.entry(key).or_default();
        list.retain(|t| now.duration_since(*t) < self.window);
        if list.len() >= self.max_events {
            return false;
        }
        list.push(now);
        true
    }

    /// Descuenta el último intento reservado (se usa cuando el login resulta exitoso).
    pub fn pop_last(&self, key: &K) {
        if let Ok(mut map) = self.entries.lock() {
            if let Some(list) = map.get_mut(key) {
                list.pop();
                if list.is_empty() {
                    map.remove(key);
                }
            }
        }
    }

    pub fn clear(&self, key: &K) {
        if let Ok(mut map) = self.entries.lock() {
            map.remove(key);
        }
    }
}

pub struct IpLoginGuard {
    ip: IpAddr,
    inflight: Arc<Mutex<HashMap<IpAddr, usize>>>,
}

impl Drop for IpLoginGuard {
    fn drop(&mut self) {
        if let Ok(mut map) = self.inflight.lock() {
            if let Some(count) = map.get_mut(&self.ip) {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    map.remove(&self.ip);
                }
            }
        }
    }
}

pub struct WsConnectionGuard {
    manager_id: String,
    active: Arc<Mutex<HashMap<String, usize>>>,
}

impl Drop for WsConnectionGuard {
    fn drop(&mut self) {
        if let Ok(mut map) = self.active.lock() {
            if let Some(count) = map.get_mut(&self.manager_id) {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    map.remove(&self.manager_id);
                }
            }
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub db: SqlRepository,
    pub ws_tx: broadcast::Sender<String>,
    /// M1 + M2: Límite de 5 intentos fallidos / 5 min por `(IP, usuario)` (no bloquea todo el patio por NAT)
    pub login_user_ip_limiter: KeyedRateLimiter<(IpAddr, String)>,
    /// Tope anti-spray global por IP (25 intentos / 5 min a distintos usuarios desde una misma IP)
    pub login_ip_spray_limiter: KeyedRateLimiter<IpAddr>,
    /// B: Retrasos crecientes por usuario (exista o no) en lugar de bloqueo total de cuenta
    pub login_failures: LoginFailureTracker,
    /// Máximo 90 peticiones por minuto por IP en las rutas de trabajadores
    pub worker_limiter: KeyedRateLimiter<IpAddr>,
    /// M3: Semáforo global para limitar Argon2 concurrente a máximo 4 hilos (~76 MB RAM máx.)
    pub argon2_semaphore: Arc<Semaphore>,
    /// E: Semáforo global para limitar decodificación/recompresión de imágenes (máx. 4 simultáneas)
    pub image_semaphore: Arc<Semaphore>,
    /// M4: Semáforo global de concurrencia HTTP (128 solicitudes simultáneas)
    pub http_semaphore: Arc<Semaphore>,
    /// Hash Argon2 señuelo para evitar enumeración de usuarios por tiempo de respuesta
    pub dummy_password_hash: String,
    inflight_logins: Arc<Mutex<HashMap<IpAddr, usize>>>,
    ws_connections: Arc<Mutex<HashMap<String, usize>>>,
    token_versions: Arc<RwLock<HashMap<String, (i32, Instant)>>>,
}

impl AppState {
    pub fn new(config: AppConfig) -> Self {
        let (ws_tx, _) = broadcast::channel::<String>(256);
        let db = SqlRepository::new(config.clone());
        let dummy_password_hash = hash_password_sync("dummy_anti_enumeration_constant_time_pad")
            .expect("No se pudo inicializar Argon2");

        Self {
            config,
            db,
            ws_tx,
            login_user_ip_limiter: KeyedRateLimiter::new(5, Duration::from_secs(300)),
            login_ip_spray_limiter: KeyedRateLimiter::new(25, Duration::from_secs(300)),
            login_failures: LoginFailureTracker::new(),
            worker_limiter: KeyedRateLimiter::new(90, Duration::from_secs(60)),
            argon2_semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_ARGON2)),
            image_semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_IMAGE_DECODES)),
            http_semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_HTTP_REQUESTS)),
            dummy_password_hash,
            inflight_logins: Arc::new(Mutex::new(HashMap::new())),
            ws_connections: Arc::new(Mutex::new(HashMap::new())),
            token_versions: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn try_acquire_ip_login(&self, ip: IpAddr) -> Result<IpLoginGuard, AppError> {
        let mut map = self
            .inflight_logins
            .lock()
            .map_err(|_| AppError::Internal("Lock de login corrupto".into()))?;
        let count = map.entry(ip).or_insert(0);
        if *count >= MAX_INFLIGHT_LOGINS_PER_IP {
            return Err(AppError::TooManyRequests(
                "Ya hay un inicio de sesión en curso desde esta dirección. Espera un momento.".into(),
            ));
        }
        *count += 1;
        Ok(IpLoginGuard {
            ip,
            inflight: self.inflight_logins.clone(),
        })
    }

    pub fn try_acquire_ws_slot(&self, manager_id: &str) -> Result<WsConnectionGuard, AppError> {
        let mut map = self
            .ws_connections
            .lock()
            .map_err(|_| AppError::Internal("Lock de WebSocket corrupto".into()))?;
        let count = map.entry(manager_id.to_string()).or_insert(0);
        if *count >= MAX_WS_PER_MANAGER {
            return Err(AppError::TooManyRequests(
                "Se alcanzó el límite máximo de 3 conexiones en vivo para esta cuenta".into(),
            ));
        }
        *count += 1;
        Ok(WsConnectionGuard {
            manager_id: manager_id.to_string(),
            active: self.ws_connections.clone(),
        })
    }

    pub fn set_cached_token_version(&self, manager_id: &str, version: i32) {
        if let Ok(mut guard) = self.token_versions.write() {
            guard.insert(manager_id.to_string(), (version, Instant::now()));
        }
    }

    /// A1: Verifica que `token_version` del JWT coincida con la versión vigente de la cuenta en BD.
    pub async fn verify_active_token_version(
        &self,
        manager_id: &str,
        claim_version: i32,
    ) -> Result<(), AppError> {
        if let Ok(guard) = self.token_versions.read() {
            if let Some((cached_ver, ts)) = guard.get(manager_id) {
                if ts.elapsed() < TOKEN_VERSION_CACHE_TTL {
                    return if *cached_ver == claim_version {
                        Ok(())
                    } else {
                        Err(AppError::Unauthorized(
                            "Tu sesión fue revocada. Inicia sesión de nuevo.".into(),
                        ))
                    };
                }
            }
        }

        let db_ver = self
            .db
            .get_manager_token_version(manager_id)
            .await?
            .ok_or_else(|| AppError::Unauthorized("Sesión inválida o cuenta inexistente".into()))?;

        self.set_cached_token_version(manager_id, db_ver);

        if db_ver != claim_version {
            return Err(AppError::Unauthorized(
                "Tu sesión fue revocada. Inicia sesión de nuevo.".into(),
            ));
        }
        Ok(())
    }

    /// Registra un evento en la tabla append-only `dbo.audit_log` (A5).
    pub async fn audit(&self, entry: AuditEntry<'_>) {
        if let Err(err) = self.db.insert_audit_log(&entry).await {
            tracing::warn!("No se pudo escribir en audit_log ({}): {err}", entry.action);
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progressive_delay_scales_and_caps_at_8s() {
        assert_eq!(progressive_login_delay(0), Duration::ZERO);
        assert_eq!(progressive_login_delay(1), Duration::ZERO);
        assert_eq!(progressive_login_delay(2), Duration::ZERO);
        assert_eq!(progressive_login_delay(3), Duration::from_secs(1));
        assert_eq!(progressive_login_delay(4), Duration::from_secs(2));
        assert_eq!(progressive_login_delay(5), Duration::from_secs(4));
        assert_eq!(progressive_login_delay(6), Duration::from_secs(8));
        assert_eq!(progressive_login_delay(20), Duration::from_secs(8));
    }

    #[test]
    fn login_failure_tracker_escalates_and_resets_on_clear() {
        let tracker = LoginFailureTracker::new();
        assert_eq!(tracker.register_failure("encargado"), Duration::ZERO);
        assert_eq!(tracker.register_failure("encargado"), Duration::ZERO);
        assert_eq!(tracker.register_failure("encargado"), Duration::from_secs(1));
        assert_eq!(tracker.register_failure("encargado"), Duration::from_secs(2));

        tracker.clear("encargado");
        assert_eq!(tracker.register_failure("encargado"), Duration::ZERO);
    }
}
