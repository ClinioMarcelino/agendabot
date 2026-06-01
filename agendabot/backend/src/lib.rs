pub mod cache;
pub mod calendar;
pub mod config;
pub mod db;
pub mod domain;
pub mod error;
pub mod evolution;
pub mod fsm;
pub mod http;
pub mod reminder;

use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub db: sqlx::PgPool,
    pub redis: redis::aio::ConnectionManager,
    pub evolution: Arc<evolution::EvolutionClient>,
    pub calendar: Arc<dyn calendar::CalendarService>,
    pub config: Arc<config::Config>,
}
