use std::{env, fmt, path::PathBuf};

use chrono::{FixedOffset, Local, Offset};

#[derive(Clone)]
pub struct AppConfig {
    pub server_addr: String,
    pub public_https_url: Option<String>,
    pub trust_proxy_headers: bool,
    pub sql_host: String,
    pub sql_port: u16,
    pub sql_db: String,
    pub sql_user: String,
    pub sql_pass: String,
    pub sql_trust_cert: bool,
    pub uploads_dir: PathBuf,
    pub jwt_secret: String,
    pub jwt_expiration_hours: i64,
    pub default_manager_user: Option<String>,
    pub default_manager_pass: Option<String>,
    /// Llave maestra opcional de respaldo; en producción los celulares usan llaves individuales en `dbo.worker_devices`.
    pub worker_api_key: Option<String>,
    pub cors_allowed_origins: Vec<String>,
    pub app_tz_offset: FixedOffset,
}

impl fmt::Debug for AppConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppConfig")
            .field("server_addr", &self.server_addr)
            .field("public_https_url", &self.public_https_url)
            .field("trust_proxy_headers", &self.trust_proxy_headers)
            .field("sql_host", &self.sql_host)
            .field("sql_port", &self.sql_port)
            .field("sql_db", &self.sql_db)
            .field("sql_user", &self.sql_user)
            .field("sql_pass", &"[REDACTED]")
            .field("sql_trust_cert", &self.sql_trust_cert)
            .field("uploads_dir", &self.uploads_dir)
            .field("jwt_secret", &"[REDACTED]")
            .field("jwt_expiration_hours", &self.jwt_expiration_hours)
            .field("default_manager_user", &self.default_manager_user)
            .field("default_manager_pass", &"[REDACTED]")
            .field("worker_api_key", &"[REDACTED]")
            .field("cors_allowed_origins", &self.cors_allowed_origins)
            .field("app_tz_offset", &self.app_tz_offset)
            .finish()
    }
}

/// Parsea offsets horarios ISO como "-06:00", "+02:00", "-0600" o "Z".
pub fn parse_tz_offset(raw: &str) -> Option<FixedOffset> {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("Z") {
        return FixedOffset::east_opt(0);
    }

    let (sign, rest) = if let Some(r) = trimmed.strip_prefix('-') {
        (-1i32, r)
    } else if let Some(r) = trimmed.strip_prefix('+') {
        (1i32, r)
    } else {
        return None;
    };

    let (h_str, m_str) = if let Some((h, m)) = rest.split_once(':') {
        (h, m)
    } else if rest.len() == 4 {
        (&rest[..2], &rest[2..])
    } else {
        return None;
    };

    let hours: i32 = h_str.parse().ok()?;
    let mins: i32 = m_str.parse().ok()?;
    if hours > 14 || mins >= 60 || (hours == 14 && mins > 0) {
        return None;
    }

    FixedOffset::east_opt(sign * (hours * 3600 + mins * 60))
}

fn required_env(key: &str) -> String {
    let val = env::var(key).unwrap_or_else(|_| panic!("Falta la variable de entorno: {key}"));
    if val.trim().is_empty() {
        panic!("La variable de entorno {key} no puede estar vacía");
    }
    val
}

impl AppConfig {
    pub fn from_env() -> Self {
        let _ = dotenvy::dotenv();

        let jwt_secret = required_env("JWT_SECRET");
        if jwt_secret.len() < 32 {
            panic!("JWT_SECRET debe tener al menos 32 caracteres por seguridad");
        }

        let worker_api_key = env::var("WORKER_API_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if let Some(ref key) = worker_api_key {
            if key.len() < 24 {
                panic!("Si se define WORKER_API_KEY, debe tener al menos 24 caracteres");
            }
        }

        let sql_user = required_env("SQLSERVER_USER");
        let allow_sa = env::var("ALLOW_SQL_SA")
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or(false);
        if sql_user.trim().eq_ignore_ascii_case("sa") && !allow_sa {
            panic!(
                "Por seguridad no se permite usar el superusuario 'sa' en SQLSERVER_USER. Usa un usuario de menor privilegio (ej. 'lavado_app')."
            );
        }

        let sql_trust_cert = env::var("SQLSERVER_TRUST_CERT")
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or(false);

        let trust_proxy_headers = env::var("TRUST_PROXY_HEADERS")
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or(true);

        let jwt_expiration_hours = env::var("JWT_EXPIRATION_HOURS")
            .ok()
            .and_then(|h| h.parse::<i64>().ok())
            .unwrap_or(12)
            .clamp(1, 72);

        let cors_allowed_origins = env::var("CORS_ALLOWED_ORIGINS")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .collect();

        // Por defecto escucha únicamente en loopback 127.0.0.1:3000 detrás de Caddy/nginx HTTPS (C1)
        let server_addr = env::var("SERVER_ADDR")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "127.0.0.1:3000".into());

        let public_https_url = env::var("PUBLIC_HTTPS_URL")
            .ok()
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty());

        Self {
            server_addr,
            public_https_url,
            trust_proxy_headers,
            sql_host: required_env("SQLSERVER_HOST"),
            sql_port: env::var("SQLSERVER_PORT")
                .ok()
                .and_then(|p| p.parse().ok())
                .unwrap_or(1433),
            sql_db: required_env("SQLSERVER_DB"),
            sql_user,
            sql_pass: required_env("SQLSERVER_PASSWORD"),
            sql_trust_cert,
            uploads_dir: PathBuf::from(
                env::var("UPLOADS_DIR").unwrap_or_else(|_| "./uploads".into()),
            ),
            jwt_secret,
            jwt_expiration_hours,
            default_manager_user: env::var("DEFAULT_MANAGER_USER")
                .ok()
                .filter(|s| !s.trim().is_empty()),
            default_manager_pass: env::var("DEFAULT_MANAGER_PASS")
                .ok()
                .filter(|s| !s.trim().is_empty()),
            worker_api_key,
            cors_allowed_origins,
            app_tz_offset: env::var("APP_TZ_OFFSET")
                .ok()
                .and_then(|s| parse_tz_offset(&s))
                .unwrap_or_else(|| Local::now().offset().fix()),
        }
    }
}
