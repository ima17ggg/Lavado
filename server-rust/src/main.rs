mod auth;
mod config;
mod db;
mod error;
mod models;
mod routes;
mod state;
mod ws;

use std::{net::SocketAddr, sync::Arc};

use config::AppConfig;
use state::AppState;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "lavado_camiones_server=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = AppConfig::from_env();
    tokio::fs::create_dir_all(&config.uploads_dir)
        .await
        .expect("No se pudo crear la carpeta uploads");

    let addr: SocketAddr = config
        .server_addr
        .parse()
        .expect("SERVER_ADDR tiene un formato inválido");

    let state = Arc::new(AppState::new(config));

    if let Err(err) = state.db.seed_default_manager().await {
        tracing::warn!("No se pudo inicializar el usuario encargado en SQL Server: {err}");
    }

    let app = routes::create_router(state);

    tracing::info!("Servidor seguro escuchando en http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .unwrap();
}
