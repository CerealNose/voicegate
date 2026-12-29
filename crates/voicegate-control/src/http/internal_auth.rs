//! Internal authentication middleware
//!
//! Validates shared secret for internal service-to-service communication.

use axum::{
    body::Body,
    extract::State,
    http::{Request, StatusCode},
    middleware::Next,
    response::Response,
};

/// Verify internal authentication using shared secret
pub async fn verify_internal_auth(
    State(secret): State<String>,
    request: Request<Body>,
    next: Next,
) -> Result<Response, StatusCode> {
    // Skip auth for health check
    if request.uri().path() == "/internal/health" {
        return Ok(next.run(request).await);
    }

    // Extract Authorization header
    let auth_header = request
        .headers()
        .get("Authorization")
        .and_then(|h| h.to_str().ok());

    let Some(auth_value) = auth_header else {
        tracing::warn!("Missing Authorization header for internal API");
        return Err(StatusCode::UNAUTHORIZED);
    };

    // Expect "Bearer <secret>"
    let provided_secret = auth_value.strip_prefix("Bearer ").unwrap_or(auth_value);

    if provided_secret != secret {
        tracing::warn!("Invalid internal secret provided");
        return Err(StatusCode::UNAUTHORIZED);
    }

    Ok(next.run(request).await)
}
