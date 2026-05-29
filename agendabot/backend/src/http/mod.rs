pub mod handlers;
mod routes;

use axum::Router;
use crate::AppState;

pub fn create_router(state: AppState) -> Router {
    routes::build_router(state)
}
