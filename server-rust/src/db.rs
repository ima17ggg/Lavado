use std::{
    collections::HashMap,
    ops::{Deref, DerefMut},
    sync::{Arc, Mutex},
};

use chrono::{Duration, FixedOffset, NaiveDate};
use tiberius::{AuthMethod, Client, Config as SqlConfig};
use tokio::{
    net::TcpStream,
    sync::{OwnedSemaphorePermit, Semaphore},
};
use tokio_util::compat::{Compat, TokioAsyncWriteCompatExt};
use uuid::Uuid;

use crate::{
    auth::hash_password_sync,
    config::{parse_tz_offset, AppConfig},
    error::AppError,
    models::{
        AuditEntry, AuditLogDto, ManagerRecord, UpsertWashRequest, WashDto, WashPhotoDto,
        WorkerDeviceDto,
    },
};

type SqlClient = Client<Compat<TcpStream>>;

const MAX_SQL_CONNECTIONS: usize = 16;
const DEFAULT_LIST_LIMIT: i32 = 200;
pub const MAX_PHOTOS_PER_WASH: i32 = 4;

/// Construye los límites ISO-8601 [00:00:00, +24h) de un día calendario en la zona horaria indicada.
fn build_day_bounds(
    date_str: &str,
    tz_override: Option<&str>,
    default_offset: FixedOffset,
) -> Result<(String, String), AppError> {
    let date = NaiveDate::parse_from_str(date_str.trim(), "%Y-%m-%d").map_err(|_| {
        AppError::BadRequest("El parámetro 'date' debe tener formato YYYY-MM-DD".into())
    })?;

    let offset = match tz_override.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => parse_tz_offset(raw).ok_or_else(|| {
            AppError::BadRequest("El parámetro 'tz' debe tener formato ±HH:MM (ej. -06:00)".into())
        })?,
        None => default_offset,
    };

    let start_naive = date
        .and_hms_opt(0, 0, 0)
        .ok_or_else(|| AppError::BadRequest("Fecha inválida".into()))?;
    let next_naive = (date + Duration::days(1))
        .and_hms_opt(0, 0, 0)
        .ok_or_else(|| AppError::BadRequest("Fecha fuera de rango".into()))?;

    let start_dt = start_naive
        .and_local_timezone(offset)
        .single()
        .ok_or_else(|| AppError::BadRequest("Zona horaria inválida".into()))?;
    let end_dt = next_naive
        .and_local_timezone(offset)
        .single()
        .ok_or_else(|| AppError::BadRequest("Zona horaria inválida".into()))?;

    Ok((start_dt.to_rfc3339(), end_dt.to_rfc3339()))
}

struct PooledClient {
    client: Option<SqlClient>,
    idle_pool: Arc<Mutex<Vec<SqlClient>>>,
    _permit: OwnedSemaphorePermit,
}

impl PooledClient {
    fn release(mut self) {
        if let Some(conn) = self.client.take() {
            if let Ok(mut guard) = self.idle_pool.lock() {
                guard.push(conn);
            }
        }
    }
}

impl Deref for PooledClient {
    type Target = SqlClient;
    fn deref(&self) -> &Self::Target {
        self.client.as_ref().expect("SqlClient activo")
    }
}

impl DerefMut for PooledClient {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.client.as_mut().expect("SqlClient activo")
    }
}

#[derive(Clone)]
pub struct SqlRepository {
    config: AppConfig,
    idle_pool: Arc<Mutex<Vec<SqlClient>>>,
    semaphore: Arc<Semaphore>,
}

impl SqlRepository {
    pub fn new(config: AppConfig) -> Self {
        Self {
            config,
            idle_pool: Arc::new(Mutex::new(Vec::with_capacity(MAX_SQL_CONNECTIONS))),
            semaphore: Arc::new(Semaphore::new(MAX_SQL_CONNECTIONS)),
        }
    }

    async fn connect_raw(&self) -> Result<SqlClient, AppError> {
        let mut cfg = SqlConfig::new();
        cfg.host(&self.config.sql_host);
        cfg.port(self.config.sql_port);
        cfg.database(&self.config.sql_db);
        cfg.authentication(AuthMethod::sql_server(
            &self.config.sql_user,
            &self.config.sql_pass,
        ));
        if self.config.sql_trust_cert {
            cfg.trust_cert();
        }

        let tcp = TcpStream::connect(cfg.get_addr()).await?;
        tcp.set_nodelay(true).ok();

        let client = Client::connect(cfg, tcp.compat_write()).await?;
        Ok(client)
    }

    async fn acquire(&self) -> Result<PooledClient, AppError> {
        let permit = self
            .semaphore
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| AppError::Internal("Pool de SQL Server cerrado".into()))?;

        let candidate = self.idle_pool.lock().ok().and_then(|mut g| g.pop());

        if let Some(mut conn) = candidate {
            let healthy = match conn.simple_query("SELECT 1").await {
                Ok(stream) => stream.into_results().await.is_ok(),
                Err(_) => false,
            };
            if healthy {
                return Ok(PooledClient {
                    client: Some(conn),
                    idle_pool: self.idle_pool.clone(),
                    _permit: permit,
                });
            }
        }

        let fresh = self.connect_raw().await?;
        Ok(PooledClient {
            client: Some(fresh),
            idle_pool: self.idle_pool.clone(),
            _permit: permit,
        })
    }

    pub async fn seed_default_manager(&self) -> Result<(), AppError> {
        let (Some(user), Some(pass)) = (
            self.config.default_manager_user.as_deref(),
            self.config.default_manager_pass.as_deref(),
        ) else {
            return Ok(());
        };

        let mut client = self.acquire().await?;
        let exists = client
            .query(
                "SELECT TOP 1 id FROM dbo.managers WHERE username = @P1",
                &[&user],
            )
            .await?
            .into_row()
            .await?
            .is_some();

        if !exists {
            let hash = hash_password_sync(pass)?;
            let id = Uuid::new_v4().to_string();
            let display_name = "Encargado General";
            client
                .execute(
                    "INSERT INTO dbo.managers (id, username, password_hash, display_name, token_version, must_change_password)
                     VALUES (@P1, @P2, @P3, @P4, 1, 1)",
                    &[&id.as_str(), &user, &hash.as_str(), &display_name],
                )
                .await?;
            tracing::info!("Usuario encargado inicial creado: {user}");
        }

        client.release();
        Ok(())
    }

    fn map_manager_row(r: tiberius::Row) -> ManagerRecord {
        ManagerRecord {
            id: r.get::<&str, _>("id").unwrap_or_default().to_string(),
            username: r.get::<&str, _>("username").unwrap_or_default().to_string(),
            password_hash: r
                .get::<&str, _>("password_hash")
                .unwrap_or_default()
                .to_string(),
            display_name: r
                .get::<&str, _>("display_name")
                .unwrap_or_default()
                .to_string(),
            token_version: r.get::<i32, _>("token_version").unwrap_or(1),
            must_change_password: r.get::<bool, _>("must_change_password").unwrap_or(false),
            failed_attempts: r.get::<i32, _>("failed_attempts").unwrap_or(0),
        }
    }

    pub async fn find_manager_by_username(
        &self,
        username: &str,
    ) -> Result<Option<ManagerRecord>, AppError> {
        let mut client = self.acquire().await?;
        let row = client
            .query(
                "SELECT id, username, password_hash, display_name,
                        token_version, must_change_password, failed_attempts
                 FROM dbo.managers WHERE username = @P1",
                &[&username],
            )
            .await?
            .into_row()
            .await?;

        let record = row.map(Self::map_manager_row);
        client.release();
        Ok(record)
    }

    pub async fn find_manager_by_id(
        &self,
        manager_id: &str,
    ) -> Result<Option<ManagerRecord>, AppError> {
        let mut client = self.acquire().await?;
        let row = client
            .query(
                "SELECT id, username, password_hash, display_name,
                        token_version, must_change_password, failed_attempts
                 FROM dbo.managers WHERE id = @P1",
                &[&manager_id],
            )
            .await?
            .into_row()
            .await?;

        let record = row.map(Self::map_manager_row);
        client.release();
        Ok(record)
    }

    pub async fn get_manager_token_version(
        &self,
        manager_id: &str,
    ) -> Result<Option<i32>, AppError> {
        let mut client = self.acquire().await?;
        let row = client
            .query(
                "SELECT token_version FROM dbo.managers WHERE id = @P1",
                &[&manager_id],
            )
            .await?
            .into_row()
            .await?;

        let version = row.map(|r| r.get::<i32, _>("token_version").unwrap_or(1));
        client.release();
        Ok(version)
    }

    /// Registra el intento fallido por usuario para auditoría (sin bloqueo total de la cuenta).
    pub async fn record_manager_login_failure(&self, manager_id: &str) -> Result<(), AppError> {
        let mut client = self.acquire().await?;
        client
            .execute(
                "UPDATE dbo.managers
                 SET failed_attempts = failed_attempts + 1
                 WHERE id = @P1",
                &[&manager_id],
            )
            .await?;
        client.release();
        Ok(())
    }

    pub async fn clear_manager_login_failures(&self, manager_id: &str) -> Result<(), AppError> {
        let mut client = self.acquire().await?;
        client
            .execute(
                "UPDATE dbo.managers
                 SET failed_attempts = 0, locked_until = NULL
                 WHERE id = @P1 AND (failed_attempts > 0 OR locked_until IS NOT NULL)",
                &[&manager_id],
            )
            .await?;
        client.release();
        Ok(())
    }

    /// A1 + M8: Actualiza contraseña, desactiva `must_change_password` e incrementa `token_version`
    /// para invalidar inmediatamente todos los JWT emitidos anteriormente.
    pub async fn update_manager_password_and_bump_version(
        &self,
        manager_id: &str,
        new_password_hash: &str,
    ) -> Result<i32, AppError> {
        let mut client = self.acquire().await?;
        let row = client
            .query(
                "UPDATE dbo.managers
                 SET password_hash = @P2,
                     must_change_password = 0,
                     token_version = token_version + 1,
                     failed_attempts = 0,
                     locked_until = NULL
                 OUTPUT INSERTED.token_version
                 WHERE id = @P1",
                &[&manager_id, &new_password_hash],
            )
            .await?
            .into_row()
            .await?
            .ok_or_else(|| AppError::NotFound("Cuenta de encargado no encontrada".into()))?;

        let new_ver = row.get::<i32, _>("token_version").unwrap_or(2);
        client.release();
        Ok(new_ver)
    }

    /// A1: Incrementa `token_version` para cerrar todas las sesiones activas y WebSockets del encargado.
    pub async fn bump_manager_token_version(&self, manager_id: &str) -> Result<i32, AppError> {
        let mut client = self.acquire().await?;
        let row = client
            .query(
                "UPDATE dbo.managers
                 SET token_version = token_version + 1
                 OUTPUT INSERTED.token_version
                 WHERE id = @P1",
                &[&manager_id],
            )
            .await?
            .into_row()
            .await?
            .ok_or_else(|| AppError::NotFound("Cuenta de encargado no encontrada".into()))?;

        let new_ver = row.get::<i32, _>("token_version").unwrap_or(2);
        client.release();
        Ok(new_ver)
    }

    // ========================================================================
    // Dispositivos de Trabajadores (C3 — Alta por QR y revocación individual)
    // ========================================================================

    pub async fn create_worker_device(
        &self,
        device_id: &str,
        device_name: &str,
        key_hash: &str,
        key_prefix: &str,
        created_by: &str,
    ) -> Result<WorkerDeviceDto, AppError> {
        let mut client = self.acquire().await?;
        client
            .execute(
                "INSERT INTO dbo.worker_devices (id, device_name, key_hash, key_prefix, created_by)
                 VALUES (@P1, @P2, @P3, @P4, @P5)",
                &[&device_id, &device_name, &key_hash, &key_prefix, &created_by],
            )
            .await?;

        let row = client
            .query(
                "SELECT id, device_name, key_prefix, revoked,
                        CONVERT(NVARCHAR(40), created_at, 127) AS created_at,
                        CONVERT(NVARCHAR(40), last_seen_at, 127) AS last_seen_at,
                        CONVERT(NVARCHAR(40), revoked_at, 127) AS revoked_at
                 FROM dbo.worker_devices WHERE id = @P1",
                &[&device_id],
            )
            .await?
            .into_row()
            .await?
            .ok_or_else(|| AppError::Internal("No se pudo recuperar el dispositivo creado".into()))?;

        let dto = Self::map_device_row(&row);
        client.release();
        Ok(dto)
    }

    pub async fn list_worker_devices(&self) -> Result<Vec<WorkerDeviceDto>, AppError> {
        let mut client = self.acquire().await?;
        let rows = client
            .query(
                "SELECT id, device_name, key_prefix, revoked,
                        CONVERT(NVARCHAR(40), created_at, 127) AS created_at,
                        CONVERT(NVARCHAR(40), last_seen_at, 127) AS last_seen_at,
                        CONVERT(NVARCHAR(40), revoked_at, 127) AS revoked_at
                 FROM dbo.worker_devices
                 ORDER BY revoked ASC, created_at DESC",
                &[],
            )
            .await?
            .into_first_result()
            .await?;

        let devices = rows.iter().map(Self::map_device_row).collect();
        client.release();
        Ok(devices)
    }

    pub async fn revoke_worker_device(&self, device_id: &str) -> Result<bool, AppError> {
        let mut client = self.acquire().await?;
        let res = client
            .execute(
                "UPDATE dbo.worker_devices
                 SET revoked = 1,
                     revoked_at = COALESCE(revoked_at, SYSDATETIMEOFFSET())
                 WHERE id = @P1",
                &[&device_id],
            )
            .await?;

        let affected = res.total() > 0;
        client.release();
        Ok(affected)
    }

    pub async fn authenticate_worker_device(
        &self,
        key_hash: &str,
    ) -> Result<Option<(String, String)>, AppError> {
        let mut client = self.acquire().await?;
        let row = client
            .query(
                "UPDATE dbo.worker_devices
                 SET last_seen_at = SYSDATETIMEOFFSET()
                 OUTPUT INSERTED.id, INSERTED.device_name
                 WHERE key_hash = @P1 AND revoked = 0",
                &[&key_hash],
            )
            .await?
            .into_row()
            .await?;

        let found = row.map(|r| {
            (
                r.get::<&str, _>("id").unwrap_or_default().to_string(),
                r.get::<&str, _>("device_name").unwrap_or_default().to_string(),
            )
        });
        client.release();
        Ok(found)
    }

    fn map_device_row(r: &tiberius::Row) -> WorkerDeviceDto {
        WorkerDeviceDto {
            id: r.get::<&str, _>("id").unwrap_or_default().to_string(),
            device_name: r
                .get::<&str, _>("device_name")
                .unwrap_or_default()
                .to_string(),
            key_prefix: r
                .get::<&str, _>("key_prefix")
                .unwrap_or_default()
                .to_string(),
            revoked: r.get::<bool, _>("revoked").unwrap_or(false),
            created_at: r_str(r, "created_at"),
            last_seen_at: r.get::<&str, _>("last_seen_at").map(|s| s.to_string()),
            revoked_at: r.get::<&str, _>("revoked_at").map(|s| s.to_string()),
        }
    }

    // ========================================================================
    // Bitácora de Auditoría Append-Only (A5)
    // ========================================================================

    pub async fn insert_audit_log(&self, entry: &AuditEntry<'_>) -> Result<(), AppError> {
        let mut client = self.acquire().await?;
        client
            .execute(
                "INSERT INTO dbo.audit_log (actor_type, actor_id, action, target_id, client_ip, details)
                 VALUES (@P1, @P2, @P3, @P4, @P5, @P6)",
                &[
                    &entry.actor_type,
                    &entry.actor_id,
                    &entry.action,
                    &entry.target_id,
                    &entry.client_ip,
                    &entry.details,
                ],
            )
            .await?;
        client.release();
        Ok(())
    }

    pub async fn list_audit_logs(&self, limit: i32) -> Result<Vec<AuditLogDto>, AppError> {
        let clamped = limit.clamp(1, 250);
        let mut client = self.acquire().await?;
        let rows = client
            .query(
                "SELECT TOP (@P1) id, actor_type, actor_id, action, target_id, client_ip, details,
                        CONVERT(NVARCHAR(40), created_at, 127) AS created_at
                 FROM dbo.audit_log
                 ORDER BY id DESC",
                &[&clamped],
            )
            .await?
            .into_first_result()
            .await?;

        let list = rows
            .into_iter()
            .map(|r| AuditLogDto {
                id: r.get::<i64, _>("id").unwrap_or(0),
                actor_type: r_str(&r, "actor_type"),
                actor_id: r_str(&r, "actor_id"),
                action: r_str(&r, "action"),
                target_id: r.get::<&str, _>("target_id").map(|s| s.to_string()),
                client_ip: r_str(&r, "client_ip"),
                details: r.get::<&str, _>("details").map(|s| s.to_string()),
                created_at: r_str(&r, "created_at"),
            })
            .collect();

        client.release();
        Ok(list)
    }

    // ========================================================================
    // Lavados y Evidencias Fotográficas (C3: Inmutabilidad COMPLETED + máx 4 fotos)
    // ========================================================================

    pub async fn upsert_wash(
        &self,
        wash_id: &str,
        req: &UpsertWashRequest,
        device_id: Option<&str>,
    ) -> Result<WashDto, AppError> {
        let truck_number = req.truck_number.trim();
        let status = match req.status.as_deref() {
            Some("COMPLETED") => "COMPLETED",
            _ => "IN_PROGRESS",
        };
        let created_iso = req.created_at.as_deref().unwrap_or("");
        let completed_iso = req.completed_at.as_deref().unwrap_or("");

        let mut client = self.acquire().await?;
        client
            .simple_query("BEGIN TRAN;")
            .await?
            .into_results()
            .await?;

        let existing_row = client
            .query(
                "SELECT status FROM dbo.truck_washes WITH (UPDLOCK, HOLDLOCK) WHERE id = @P1",
                &[&wash_id],
            )
            .await?
            .into_row()
            .await?;

        if let Some(row) = existing_row {
            let current_status = row.get::<&str, _>("status").unwrap_or("IN_PROGRESS");
            if current_status == "COMPLETED" {
                let _ = client.simple_query("ROLLBACK TRAN;").await;
                client.release();
                return Err(AppError::Conflict(
                    "El lavado ya fue marcado como COMPLETED y no permite modificaciones".into(),
                ));
            }

            client
                .execute(
                    "UPDATE dbo.truck_washes
                     SET truck_number  = @P2,
                         interior_wash = @P3,
                         status        = @P4,
                         device_id     = COALESCE(device_id, @P6),
                         updated_at    = SYSDATETIMEOFFSET(),
                         completed_at  = CASE
                             WHEN @P4 = N'COMPLETED'
                             THEN COALESCE(completed_at, TRY_CAST(NULLIF(@P5, N'') AS DATETIMEOFFSET(3)), SYSDATETIMEOFFSET())
                             ELSE completed_at
                         END
                     WHERE id = @P1;
                     COMMIT TRAN;",
                    &[
                        &wash_id,
                        &truck_number,
                        &req.interior_wash,
                        &status,
                        &completed_iso,
                        &device_id,
                    ],
                )
                .await?;
        } else {
            client
                .execute(
                    "INSERT INTO dbo.truck_washes (id, truck_number, interior_wash, status, device_id, created_at, updated_at, completed_at)
                     VALUES (
                         @P1, @P2, @P3, @P4, @P7,
                         COALESCE(TRY_CAST(NULLIF(@P5, N'') AS DATETIMEOFFSET(3)), SYSDATETIMEOFFSET()),
                         SYSDATETIMEOFFSET(),
                         CASE WHEN @P4 = N'COMPLETED'
                              THEN COALESCE(TRY_CAST(NULLIF(@P6, N'') AS DATETIMEOFFSET(3)), SYSDATETIMEOFFSET())
                              ELSE NULL
                         END
                     );
                     COMMIT TRAN;",
                    &[
                        &wash_id,
                        &truck_number,
                        &req.interior_wash,
                        &status,
                        &created_iso,
                        &completed_iso,
                        &device_id,
                    ],
                )
                .await?;
        }

        let dto = Self::fetch_wash_with_client(&mut client, wash_id).await?;
        client.release();
        Ok(dto)
    }

    /// Valida antes de escribir en disco que:
    /// 1) El lavado exista y NO esté `COMPLETED`.
    /// 2) El `photo_id` no exista previamente (evita sobrescritura — C3).
    /// 3) El lavado tenga menos de 4 fotografías (`MAX_PHOTOS_PER_WASH = 4`).
    pub async fn validate_photo_upload_preconditions(
        &self,
        wash_id: &str,
        photo_id: &str,
    ) -> Result<(), AppError> {
        let mut client = self.acquire().await?;
        let row = client
            .query(
                "SELECT
                    (SELECT TOP 1 status FROM dbo.truck_washes WHERE id = @P1) AS wash_status,
                    (SELECT COUNT(*) FROM dbo.wash_photos WHERE id = @P2) AS id_exists,
                    (SELECT COUNT(*) FROM dbo.wash_photos WHERE wash_id = @P1) AS photo_count",
                &[&wash_id, &photo_id],
            )
            .await?
            .into_row()
            .await?;

        client.release();

        let Some(r) = row else {
            return Err(AppError::NotFound("Lavado no encontrado".into()));
        };

        let Some(status) = r.get::<&str, _>("wash_status") else {
            return Err(AppError::NotFound(
                "El lavado indicado no existe; sincroniza primero los datos del camión".into(),
            ));
        };

        if status == "COMPLETED" {
            return Err(AppError::Conflict(
                "No se pueden agregar ni alterar fotografías en un lavado ya finalizado".into(),
            ));
        }

        if r.get::<i32, _>("id_exists").unwrap_or(0) > 0 {
            return Err(AppError::Conflict(
                "El identificador de fotografía ya fue registrado y es inmutable".into(),
            ));
        }

        if r.get::<i32, _>("photo_count").unwrap_or(0) >= MAX_PHOTOS_PER_WASH {
            return Err(AppError::Conflict(format!(
                "Límite alcanzado: máximo {MAX_PHOTOS_PER_WASH} fotografías por lavado"
            )));
        }

        Ok(())
    }

    pub async fn insert_photo(
        &self,
        wash_id: &str,
        photo_id: &str,
        stage: &str,
        public_url: &str,
        device_id: Option<&str>,
    ) -> Result<WashDto, AppError> {
        let mut client = self.acquire().await?;
        client
            .simple_query("BEGIN TRAN;")
            .await?
            .into_results()
            .await?;

        let check_row = client
            .query(
                "SELECT
                    (SELECT TOP 1 status FROM dbo.truck_washes WITH (UPDLOCK, HOLDLOCK) WHERE id = @P1) AS wash_status,
                    (SELECT COUNT(*) FROM dbo.wash_photos WITH (UPDLOCK, HOLDLOCK) WHERE id = @P2) AS id_exists,
                    (SELECT COUNT(*) FROM dbo.wash_photos WITH (UPDLOCK, HOLDLOCK) WHERE wash_id = @P1) AS photo_count",
                &[&wash_id, &photo_id],
            )
            .await?
            .into_row()
            .await?;

        let Some(r) = check_row else {
            let _ = client.simple_query("ROLLBACK TRAN;").await;
            client.release();
            return Err(AppError::NotFound("Lavado no encontrado".into()));
        };

        if r.get::<&str, _>("wash_status") == Some("COMPLETED") {
            let _ = client.simple_query("ROLLBACK TRAN;").await;
            client.release();
            return Err(AppError::Conflict(
                "El lavado ya fue marcado como COMPLETED y es inmutable".into(),
            ));
        }

        if r.get::<i32, _>("id_exists").unwrap_or(0) > 0 {
            let _ = client.simple_query("ROLLBACK TRAN;").await;
            client.release();
            return Err(AppError::Conflict(
                "El identificador de fotografía ya existe y no puede sobrescribirse".into(),
            ));
        }

        if r.get::<i32, _>("photo_count").unwrap_or(0) >= MAX_PHOTOS_PER_WASH {
            let _ = client.simple_query("ROLLBACK TRAN;").await;
            client.release();
            return Err(AppError::Conflict(format!(
                "Límite máximo de {MAX_PHOTOS_PER_WASH} fotografías por lavado alcanzado"
            )));
        }

        client
            .execute(
                "INSERT INTO dbo.wash_photos (id, wash_id, stage, file_url, device_id)
                 VALUES (@P1, @P2, @P3, @P4, @P5);
                 UPDATE dbo.truck_washes SET updated_at = SYSDATETIMEOFFSET() WHERE id = @P2;
                 COMMIT TRAN;",
                &[&photo_id, &wash_id, &stage, &public_url, &device_id],
            )
            .await?;

        let dto = Self::fetch_wash_with_client(&mut client, wash_id).await?;
        client.release();
        Ok(dto)
    }

    pub async fn list_washes(
        &self,
        date_filter: Option<&str>,
        tz_filter: Option<&str>,
    ) -> Result<Vec<WashDto>, AppError> {
        let day_bounds = match date_filter.map(str::trim).filter(|s| !s.is_empty()) {
            Some(date_str) => Some(build_day_bounds(
                date_str,
                tz_filter,
                self.config.app_tz_offset,
            )?),
            None => None,
        };

        let limit = DEFAULT_LIST_LIMIT;
        let mut client = self.acquire().await?;

        client
            .simple_query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ; BEGIN TRAN;")
            .await?
            .into_results()
            .await?;

        let (wash_rows, photo_rows) = if let Some((start_iso, end_iso)) = day_bounds.as_ref() {
            let s = start_iso.as_str();
            let e = end_iso.as_str();

            let washes = client
                .query(
                    "SELECT TOP (@P3) id, truck_number, interior_wash, status, device_id,
                            CONVERT(NVARCHAR(40), created_at, 127) AS created_at,
                            CONVERT(NVARCHAR(40), updated_at, 127) AS updated_at,
                            CONVERT(NVARCHAR(40), completed_at, 127) AS completed_at
                     FROM dbo.truck_washes
                     WHERE created_at >= CAST(@P1 AS DATETIMEOFFSET(3))
                       AND created_at <  CAST(@P2 AS DATETIMEOFFSET(3))
                     ORDER BY updated_at DESC",
                    &[&s, &e, &limit],
                )
                .await?
                .into_first_result()
                .await?;

            let photos = client
                .query(
                    "SELECT p.id, p.wash_id, p.stage, p.file_url,
                            CONVERT(NVARCHAR(40), p.created_at, 127) AS created_at
                     FROM dbo.wash_photos p
                     INNER JOIN (
                         SELECT TOP (@P3) id
                         FROM dbo.truck_washes
                         WHERE created_at >= CAST(@P1 AS DATETIMEOFFSET(3))
                           AND created_at <  CAST(@P2 AS DATETIMEOFFSET(3))
                         ORDER BY updated_at DESC
                     ) w ON w.id = p.wash_id
                     ORDER BY p.created_at ASC",
                    &[&s, &e, &limit],
                )
                .await?
                .into_first_result()
                .await?;

            (washes, photos)
        } else {
            let washes = client
                .query(
                    "SELECT TOP (@P1) id, truck_number, interior_wash, status, device_id,
                            CONVERT(NVARCHAR(40), created_at, 127) AS created_at,
                            CONVERT(NVARCHAR(40), updated_at, 127) AS updated_at,
                            CONVERT(NVARCHAR(40), completed_at, 127) AS completed_at
                     FROM dbo.truck_washes
                     ORDER BY updated_at DESC",
                    &[&limit],
                )
                .await?
                .into_first_result()
                .await?;

            let photos = client
                .query(
                    "SELECT p.id, p.wash_id, p.stage, p.file_url,
                            CONVERT(NVARCHAR(40), p.created_at, 127) AS created_at
                     FROM dbo.wash_photos p
                     INNER JOIN (
                         SELECT TOP (@P1) id
                         FROM dbo.truck_washes
                         ORDER BY updated_at DESC
                     ) w ON w.id = p.wash_id
                     ORDER BY p.created_at ASC",
                    &[&limit],
                )
                .await?
                .into_first_result()
                .await?;

            (washes, photos)
        };

        client
            .simple_query("COMMIT TRAN; SET TRANSACTION ISOLATION LEVEL READ COMMITTED;")
            .await?
            .into_results()
            .await?;

        let mut grouped: HashMap<String, (Vec<WashPhotoDto>, Vec<WashPhotoDto>)> = HashMap::new();
        for p in photo_rows {
            let wash_id = p.get::<&str, _>("wash_id").unwrap_or_default().to_string();
            let stage = p.get::<&str, _>("stage").unwrap_or("BEFORE").to_string();
            let dto = WashPhotoDto {
                id: p.get::<&str, _>("id").unwrap_or_default().to_string(),
                wash_id: wash_id.clone(),
                stage: stage.clone(),
                url: p.get::<&str, _>("file_url").unwrap_or_default().to_string(),
                created_at: p.get::<&str, _>("created_at").unwrap_or_default().to_string(),
            };
            let entry = grouped.entry(wash_id).or_default();
            if stage == "AFTER" {
                entry.1.push(dto);
            } else {
                entry.0.push(dto);
            }
        }

        let mut list = Vec::with_capacity(wash_rows.len());
        for r in wash_rows {
            let id = r.get::<&str, _>("id").unwrap_or_default().to_string();
            let (before_photos, after_photos) = grouped.remove(&id).unwrap_or_default();
            list.push(WashDto {
                id,
                truck_number: r
                    .get::<&str, _>("truck_number")
                    .unwrap_or_default()
                    .to_string(),
                interior_wash: r.get::<bool, _>("interior_wash").unwrap_or(false),
                status: r
                    .get::<&str, _>("status")
                    .unwrap_or("IN_PROGRESS")
                    .to_string(),
                device_id: r.get::<&str, _>("device_id").map(|s| s.to_string()),
                created_at: r
                    .get::<&str, _>("created_at")
                    .unwrap_or_default()
                    .to_string(),
                updated_at: r
                    .get::<&str, _>("updated_at")
                    .unwrap_or_default()
                    .to_string(),
                completed_at: r.get::<&str, _>("completed_at").map(|s| s.to_string()),
                before_photos,
                after_photos,
            });
        }

        client.release();
        Ok(list)
    }

    async fn fetch_wash_with_client(
        client: &mut SqlClient,
        wash_id: &str,
    ) -> Result<WashDto, AppError> {
        let row = client
            .query(
                "SELECT id, truck_number, interior_wash, status, device_id,
                        CONVERT(NVARCHAR(40), created_at, 127) AS created_at,
                        CONVERT(NVARCHAR(40), updated_at, 127) AS updated_at,
                        CONVERT(NVARCHAR(40), completed_at, 127) AS completed_at
                 FROM dbo.truck_washes WHERE id = @P1",
                &[&wash_id],
            )
            .await?
            .into_row()
            .await?
            .ok_or_else(|| AppError::NotFound("Lavado no encontrado".into()))?;

        let photo_rows = client
            .query(
                "SELECT id, wash_id, stage, file_url,
                        CONVERT(NVARCHAR(40), created_at, 127) AS created_at
                 FROM dbo.wash_photos
                 WHERE wash_id = @P1
                 ORDER BY created_at ASC",
                &[&wash_id],
            )
            .await?
            .into_first_result()
            .await?;

        let mut before_photos = Vec::new();
        let mut after_photos = Vec::new();

        for p in photo_rows {
            let stage = p.get::<&str, _>("stage").unwrap_or("BEFORE").to_string();
            let dto = WashPhotoDto {
                id: p.get::<&str, _>("id").unwrap_or_default().to_string(),
                wash_id: p.get::<&str, _>("wash_id").unwrap_or_default().to_string(),
                stage: stage.clone(),
                url: p.get::<&str, _>("file_url").unwrap_or_default().to_string(),
                created_at: p
                    .get::<&str, _>("created_at")
                    .unwrap_or_default()
                    .to_string(),
            };
            if stage == "AFTER" {
                after_photos.push(dto);
            } else {
                before_photos.push(dto);
            }
        }

        Ok(WashDto {
            id: row.get::<&str, _>("id").unwrap_or_default().to_string(),
            truck_number: row
                .get::<&str, _>("truck_number")
                .unwrap_or_default()
                .to_string(),
            interior_wash: row.get::<bool, _>("interior_wash").unwrap_or(false),
            status: row
                .get::<&str, _>("status")
                .unwrap_or("IN_PROGRESS")
                .to_string(),
            device_id: row.get::<&str, _>("device_id").map(|s| s.to_string()),
            created_at: r_str(&row, "created_at"),
            updated_at: r_str(&row, "updated_at"),
            completed_at: row.get::<&str, _>("completed_at").map(|s| s.to_string()),
            before_photos,
            after_photos,
        })
    }
}

fn r_str(row: &tiberius::Row, col: &str) -> String {
    row.get::<&str, _>(col).unwrap_or_default().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::DateTime;

    #[test]
    fn day_bounds_cover_evening_washes_in_mexico_tz() {
        let default_mx = FixedOffset::west_opt(6 * 3600).unwrap();
        let (start, end) = build_day_bounds("2026-12-18", Some("-06:00"), default_mx).unwrap();

        assert_eq!(start, "2026-12-18T00:00:00-06:00");
        assert_eq!(end, "2026-12-19T00:00:00-06:00");

        let wash_utc = DateTime::parse_from_rfc3339("2026-12-19T01:00:00Z").unwrap();
        let start_dt = DateTime::parse_from_rfc3339(&start).unwrap();
        let end_dt = DateTime::parse_from_rfc3339(&end).unwrap();

        assert!(wash_utc >= start_dt && wash_utc < end_dt);
    }
}
