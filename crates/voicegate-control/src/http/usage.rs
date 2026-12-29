//! Usage recording endpoint
//!
//! Records usage after job completion for billing.

use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};

use super::AppState;

/// Request to record usage
#[derive(Debug, Deserialize)]
pub struct RecordUsageRequest {
    pub tenant_id: String,
    pub job_id: String,
    pub duration_seconds: f64,
    pub model_tier: String,
    #[serde(default)]
    pub processing_time_ms: Option<i64>,
    #[serde(default)]
    pub status: Option<String>,
}

/// Response from usage recording
#[derive(Debug, Serialize)]
pub struct RecordUsageResponse {
    pub recorded: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining_balance_seconds: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Cost recorded for a job. voicegate meters usage time per tenant and does not
/// price it, so this is always zero; the column stays for schema compatibility
/// until usage accounting is reworked (see ROADMAP.md).
fn calculate_cost(_duration_seconds: f64, _model_tier: &str) -> i64 {
    0
}

/// Record usage time for a job
pub async fn record_usage(
    State(state): State<AppState>,
    Json(request): Json<RecordUsageRequest>,
) -> Result<Json<RecordUsageResponse>, StatusCode> {
    // Only record usage for completed jobs
    let status = request.status.as_deref().unwrap_or("completed");
    if status == "failed" {
        // Failed jobs are not counted
        return Ok(Json(RecordUsageResponse {
            recorded: true,
            remaining_balance_seconds: None,
            error: None,
        }));
    }

    // Calculate cost
    let cost_microdollars = calculate_cost(request.duration_seconds, &request.model_tier);

    // Record in database
    if let Err(e) = state.db.record_usage(
        &request.tenant_id,
        &request.job_id,
        request.duration_seconds,
        &request.model_tier,
        cost_microdollars,
    ) {
        tracing::error!(error = %e, "Failed to record usage");
        return Ok(Json(RecordUsageResponse {
            recorded: false,
            remaining_balance_seconds: None,
            error: Some("Failed to record usage".to_string()),
        }));
    }

    // Get updated balance
    let remaining = state
        .db
        .get_tenant_by_id(&request.tenant_id)
        .ok()
        .flatten()
        .map(|t| t.balance_seconds + t.free_balance_seconds);

    tracing::info!(
        tenant_id = %request.tenant_id,
        job_id = %request.job_id,
        duration = request.duration_seconds,
        cost_microdollars = cost_microdollars,
        "Usage recorded"
    );

    Ok(Json(RecordUsageResponse {
        recorded: true,
        remaining_balance_seconds: remaining,
        error: None,
    }))
}
