use std::{env, fmt, path::PathBuf};

#[derive(Clone)]
pub struct AppConfig {
    pub server_addr: String,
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
    pub worker_api_key: Option<String>,
}

impl fmt::Debug for AppConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppConfig")
            .field("server_addr", &self.server_addr)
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
            .field(
                "worker_api_key",
                &self.worker_api_key.as_ref().map(|_| "[REDACTED]"),
            )
            .finish()
    }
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

        let sql_trust_cert = env::var("SQLSERVER_TRUST_CERT")
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or(true);

        Self {
            server_addr: env::var("SERVER_ADDR").unwrap_or_else(|_| "0.0.0.0:3000".into()),
            sql_host: required_env("SQLSERVER_HOST"),
            sql_port: env::var("SQLSERVER_PORT")
                .ok()
                .and_then(|p| p.parse().ok())
                .unwrap_or(1433),
            sql_db: required_env("SQLSERVER_DB"),
            sql_user: required_env("SQLSERVER_USER"),
            sql_pass: required_env("SQLSERVER_PASSWORD"),
            sql_trust_cert,
            uploads_dir: PathBuf::from(
                env::var("UPLOADS_DIR").unwrap_or_else(|_| "./uploads".into()),
            ),
            jwt_secret,
            jwt_expiration_hours: env::var("JWT_EXPIRATION_HOURS")
                .ok()
                .and_then(|h| h.parse().ok())
                .unwrap_or(72),
            default_manager_user: env::var("DEFAULT_MANAGER_USER")
                .ok()
                .filter(|s| !s.trim().is_empty()),
            default_manager_pass: env::var("DEFAULT_MANAGER_PASS")
                .ok()
                .filter(|s| !s.trim().is_empty()),
            worker_api_key: env::var("WORKER_API_KEY")
                .ok()
                .filter(|s| !s.trim().is_empty()),
        }
    }
}
