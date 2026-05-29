mod cache;
mod calendar;
mod config;
mod db;
mod domain;
mod error;
mod evolution;
mod fsm;
mod http;
mod reminder;

use std::sync::Arc;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

#[derive(Clone)]
pub struct AppState {
    pub db: sqlx::PgPool,
    pub redis: redis::aio::ConnectionManager,
    pub evolution: Arc<evolution::EvolutionClient>,
    pub calendar: Arc<calendar::CalendarClient>,
    pub config: Arc<config::Config>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenv::dotenv().ok();

    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .with(tracing_subscriber::fmt::layer().with_target(false))
        .init();

    let cfg = config::Config::from_env()?;
    let cfg = Arc::new(cfg);

    let db = sqlx::postgres::PgPoolOptions::new()
        .max_connections(10)
        .connect(&cfg.database_url)
        .await?;

    sqlx::migrate!("./migrations").run(&db).await?;
    tracing::info!("Migrations executadas com sucesso");

    let redis_client = redis::Client::open(cfg.redis_url.clone())?;
    let redis_conn = redis::aio::ConnectionManager::new(redis_client).await?;

    let evolution = Arc::new(evolution::EvolutionClient::new(
        cfg.evolution_base_url.clone(),
        cfg.evolution_api_key.clone(),
        cfg.evolution_instance.clone(),
    ));

    let calendar = Arc::new(
        calendar::CalendarClient::new(&cfg.google_service_account_key_path).await?,
    );

    let state = AppState {
        db,
        redis: redis_conn,
        evolution,
        calendar,
        config: cfg.clone(),
    };

    let reminder_state = state.clone();
    tokio::spawn(async move {
        reminder::iniciar_worker(reminder_state).await;
    });

    let addr = format!("0.0.0.0:{}", cfg.server_port);
    tracing::info!("AgendaBot iniciando em {}", addr);

    let router = http::create_router(state);
    let listener = tokio::net::TcpListener::bind(&addr).await?;

    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    tokio::signal::ctrl_c()
        .await
        .expect("Falha ao instalar handler de CTRL+C");
    tracing::info!("Sinal de shutdown recebido, encerrando...");
}
