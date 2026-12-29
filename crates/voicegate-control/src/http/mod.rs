//! Internal HTTP API for Control Plane
//!
//! Exposes internal endpoints for API Gateway and Worker communication.

use std::sync::Arc;

use axum::{
    Router, middleware,
    routing::{get, post},
};
use tower_http::trace::TraceLayer;

use crate::db::Database;

mod auth;
mod internal_auth;
mod limits;
mod usage;

/// Shared state for HTTP handlers
#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Database>,
}

/// Create the HTTP router for internal API
pub fn create_router(db: Arc<Database>, internal_secret: String) -> Router {
    let state = AppState { db };

    Router::new()
        // Health check (no auth required)
        .route("/internal/health", get(health_check))
        // Auth endpoints
        .route("/internal/auth/validate", post(auth::validate_api_key))
        // Rate limit endpoints
        .route("/internal/limits/check", post(limits::check_limits))
        // Usage endpoints
        .route("/internal/usage/record", post(usage::record_usage))
        // Apply internal auth middleware to all routes except health
        .layer(middleware::from_fn_with_state(
            internal_secret,
            internal_auth::verify_internal_auth,
        ))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

/// Health check endpoint
async fn health_check() -> &'static str {
    "ok"
}

/// Run the internal HTTP server
pub async fn run_server(
    db: Arc<Database>,
    port: u16,
    internal_secret: String,
) -> anyhow::Result<()> {
    let app = create_router(db, internal_secret);

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", port)).await?;

    tracing::info!(port = port, "Internal HTTP API listening");

    axum::serve(listener, app).await?;

    Ok(())
}
