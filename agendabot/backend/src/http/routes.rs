use axum::{routing::get, routing::post, Router};
use tower_http::cors::CorsLayer;

use crate::AppState;
use super::handlers::{health_handler, webhook_handler};

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/webhook", post(webhook_handler))
        .route("/health", get(health_handler))
        .layer(CorsLayer::permissive())
        .with_state(state)
}
