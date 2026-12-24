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
    auth::hash_password,
    config::{parse_tz_offset, AppConfig},
    error::AppError,
    models::{ManagerRecord, UpsertWashRequest, WashDto, WashPhotoDto},
};

type SqlClient = Client<Compat<TcpStream>>;

const MAX_SQL_CONNECTIONS: usize = 16;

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
    /// Devuelve la conexión saludable al pool para reutilizarla en futuras peticiones.
    /// Si una operación falla antes de llamar a `release()`, la conexión se descarta de forma segura.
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
            if self.config.default_manager_user.is_some()
                || self.config.default_manager_pass.is_some()
            {
                tracing::warn!(
                    "Solo una de DEFAULT_MANAGER_USER / DEFAULT_MANAGER_PASS está definida en .env; se omite creación de encargado inicial"
                );
            }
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
            let hash = hash_password(pass)?;
            let id = Uuid::new_v4().to_string();
            client
                .execute(
                    "INSERT INTO dbo.managers (id, username, password_hash, display_name)
                     VALUES (@P1, @P2, @P3, N'Encargado General')",
                    &[&id.as_str(), &user, &hash.as_str()],
                )
                .await?;
            tracing::info!("Usuario encargado inicial creado: {user}");
        }

        client.release();
        Ok(())
    }

    pub async fn find_manager_by_username(
        &self,
        username: &str,
    ) -> Result<Option<ManagerRecord>, AppError> {
        let mut client = self.acquire().await?;
        let row = client
            .query(
                "SELECT id, username, password_hash, display_name
                 FROM dbo.managers WHERE username = @P1",
                &[&username],
            )
            .await?
            .into_row()
            .await?;

        let record = row.map(|r| ManagerRecord {
            id: r.get::<&str, _>("id").unwrap_or_default().to_string(),
            username: r.get::<&str, _>("username").unwrap_or_default().to_string(),
            password_hash: r.get::<&str, _>("password_hash").unwrap_or_default().to_string(),
            display_name: r.get::<&str, _>("display_name").unwrap_or_default().to_string(),
        });

        client.release();
        Ok(record)
    }

    pub async fn wash_exists(&self, wash_id: &str) -> Result<bool, AppError> {
        let mut client = self.acquire().await?;
        let exists = client
            .query(
                "SELECT TOP 1 id FROM dbo.truck_washes WHERE id = @P1",
                &[&wash_id],
            )
            .await?
            .into_row()
            .await?
            .is_some();

        client.release();
        Ok(exists)
    }

    pub async fn upsert_wash(
        &self,
        wash_id: &str,
        req: &UpsertWashRequest,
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
            .execute(
                "BEGIN TRAN;
                 IF EXISTS (SELECT 1 FROM dbo.truck_washes WITH (UPDLOCK, HOLDLOCK) WHERE id = @P1)
                 BEGIN
                     UPDATE dbo.truck_washes
                     SET truck_number  = @P2,
                         interior_wash = @P3,
                         status        = CASE
                             WHEN status = N'COMPLETED' THEN N'COMPLETED'
                             ELSE @P4
                         END,
                         updated_at    = SYSDATETIMEOFFSET(),
                         completed_at  = CASE
                             WHEN @P4 = N'COMPLETED' OR status = N'COMPLETED'
                             THEN COALESCE(completed_at, TRY_CAST(NULLIF(@P6, N'') AS DATETIMEOFFSET(3)), SYSDATETIMEOFFSET())
                             ELSE completed_at
                         END
                     WHERE id = @P1;
                 END
                 ELSE
                 BEGIN
                     INSERT INTO dbo.truck_washes (id, truck_number, interior_wash, status, created_at, updated_at, completed_at)
                     VALUES (
                         @P1, @P2, @P3, @P4,
                         COALESCE(TRY_CAST(NULLIF(@P5, N'') AS DATETIMEOFFSET(3)), SYSDATETIMEOFFSET()),
                         SYSDATETIMEOFFSET(),
                         CASE WHEN @P4 = N'COMPLETED'
                              THEN COALESCE(TRY_CAST(NULLIF(@P6, N'') AS DATETIMEOFFSET(3)), SYSDATETIMEOFFSET())
                              ELSE NULL
                         END
                     );
                 END
                 COMMIT TRAN;",
                &[
                    &wash_id,
                    &truck_number,
                    &req.interior_wash,
                    &status,
                    &created_iso,
                    &completed_iso,
                ],
            )
            .await?;

        let dto = Self::fetch_wash_with_client(&mut client, wash_id).await?;
        client.release();
        Ok(dto)
    }

    pub async fn insert_photo(
        &self,
        wash_id: &str,
        photo_id: &str,
        stage: &str,
        public_url: &str,
    ) -> Result<WashDto, AppError> {
        let mut client = self.acquire().await?;
        client
            .execute(
                "BEGIN TRAN;
                 IF NOT EXISTS (SELECT 1 FROM dbo.wash_photos WITH (UPDLOCK, HOLDLOCK) WHERE id = @P1)
                 BEGIN
                     INSERT INTO dbo.wash_photos (id, wash_id, stage, file_url)
                     VALUES (@P1, @P2, @P3, @P4);
                 END
                 UPDATE dbo.truck_washes SET updated_at = SYSDATETIMEOFFSET() WHERE id = @P2;
                 COMMIT TRAN;",
                &[&photo_id, &wash_id, &stage, &public_url],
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
        // Calcular el rango [inicio_día_local, inicio_día_siguiente_local) antes de abrir transacción
        let day_bounds = match date_filter.map(str::trim).filter(|s| !s.is_empty()) {
            Some(date_str) => Some(build_day_bounds(
                date_str,
                tz_filter,
                self.config.app_tz_offset,
            )?),
            None => None,
        };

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
                    "SELECT TOP 200 id, truck_number, interior_wash, status,
                            CONVERT(NVARCHAR(40), created_at, 127) AS created_at,
                            CONVERT(NVARCHAR(40), updated_at, 127) AS updated_at,
                            CONVERT(NVARCHAR(40), completed_at, 127) AS completed_at
                     FROM dbo.truck_washes
                     WHERE created_at >= CAST(@P1 AS DATETIMEOFFSET(3))
                       AND created_at <  CAST(@P2 AS DATETIMEOFFSET(3))
                     ORDER BY updated_at DESC",
                    &[&s, &e],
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
                         SELECT TOP 200 id
                         FROM dbo.truck_washes
                         WHERE created_at >= CAST(@P1 AS DATETIMEOFFSET(3))
                           AND created_at <  CAST(@P2 AS DATETIMEOFFSET(3))
                         ORDER BY updated_at DESC
                     ) w ON w.id = p.wash_id
                     ORDER BY p.created_at ASC",
                    &[&s, &e],
                )
                .await?
                .into_first_result()
                .await?;

            (washes, photos)
        } else {
            let washes = client
                .query(
                    "SELECT TOP 200 id, truck_number, interior_wash, status,
                            CONVERT(NVARCHAR(40), created_at, 127) AS created_at,
                            CONVERT(NVARCHAR(40), updated_at, 127) AS updated_at,
                            CONVERT(NVARCHAR(40), completed_at, 127) AS completed_at
                     FROM dbo.truck_washes
                     ORDER BY updated_at DESC",
                    &[],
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
                         SELECT TOP 200 id
                         FROM dbo.truck_washes
                         ORDER BY updated_at DESC
                     ) w ON w.id = p.wash_id
                     ORDER BY p.created_at ASC",
                    &[],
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
                truck_number: r.get::<&str, _>("truck_number").unwrap_or_default().to_string(),
                interior_wash: r.get::<bool, _>("interior_wash").unwrap_or(false),
                status: r.get::<&str, _>("status").unwrap_or("IN_PROGRESS").to_string(),
                created_at: r.get::<&str, _>("created_at").unwrap_or_default().to_string(),
                updated_at: r.get::<&str, _>("updated_at").unwrap_or_default().to_string(),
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
                "SELECT id, truck_number, interior_wash, status,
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
                created_at: p.get::<&str, _>("created_at").unwrap_or_default().to_string(),
            };
            if stage == "AFTER" {
                after_photos.push(dto);
            } else {
                before_photos.push(dto);
            }
        }

        Ok(WashDto {
            id: row.get::<&str, _>("id").unwrap_or_default().to_string(),
            truck_number: row.get::<&str, _>("truck_number").unwrap_or_default().to_string(),
            interior_wash: row.get::<bool, _>("interior_wash").unwrap_or(false),
            status: row.get::<&str, _>("status").unwrap_or("IN_PROGRESS").to_string(),
            created_at: row.get::<&str, _>("created_at").unwrap_or_default().to_string(),
            updated_at: row.get::<&str, _>("updated_at").unwrap_or_default().to_string(),
            completed_at: row.get::<&str, _>("completed_at").map(|s| s.to_string()),
            before_photos,
            after_photos,
        })
    }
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

        // Camión lavado el 18 de dic a las 7:00 p. m. en México (-06:00) = 2026-12-19T01:00:00Z en Android
        let wash_utc = DateTime::parse_from_rfc3339("2026-12-19T01:00:00Z").unwrap();
        let start_dt = DateTime::parse_from_rfc3339(&start).unwrap();
        let end_dt = DateTime::parse_from_rfc3339(&end).unwrap();

        assert!(wash_utc >= start_dt && wash_utc < end_dt);
    }
}
