//! Transcript and caption routes
//!
//! Endpoints:
//! - GET /jobs/{id}/transcript - Get transcript
//! - GET /jobs/{id}/captions - Get captions (SRT/VTT)

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::IntoResponse,
    routing::get,
};
use serde::Deserialize;

use crate::handlers;
use crate::middleware::auth::AuthenticatedUser;
use crate::state::AppState;
use voicegate_common::{ApiError, content_types};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/jobs/{id}/transcript", get(get_transcript))
        .route("/jobs/{id}/captions", get(get_captions))
}

/// Query parameters for captions
#[derive(Debug, Deserialize)]
pub struct CaptionsQuery {
    pub speaker_channel: Option<u32>,
}

/// GET /jobs/{id}/transcript - Get transcript
async fn get_transcript(
    State(state): State<Arc<AppState>>,
    user: AuthenticatedUser,
    Path(job_id): Path<String>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, (StatusCode, Json<ApiError>)> {
    // Determine output format from Accept header
    let accept = headers
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or(content_types::TRANSCRIPT_JSON);

    let transcript = handlers::transcripts::get_transcript(&state, &user.tenant_id, &job_id)
        .await
        .map_err(|e| match e {
            voicegate_common::VoicegateError::NotFound(_) => {
                (StatusCode::NOT_FOUND, Json(e.into()))
            }
            voicegate_common::VoicegateError::Conflict(_) => (StatusCode::CONFLICT, Json(e.into())),
            _ => (StatusCode::INTERNAL_SERVER_ERROR, Json(e.into())),
        })?;

    if accept.contains("text/plain") {
        Ok((
            [(header::CONTENT_TYPE, content_types::PLAIN_TEXT)],
            transcript.to_plain_text(),
        )
            .into_response())
    } else {
        Ok((
            [(header::CONTENT_TYPE, content_types::TRANSCRIPT_JSON)],
            Json(transcript),
        )
            .into_response())
    }
}

/// GET /jobs/{id}/captions - Get captions (SRT/VTT)
async fn get_captions(
    State(state): State<Arc<AppState>>,
    user: AuthenticatedUser,
    Path(job_id): Path<String>,
    headers: HeaderMap,
    Query(_query): Query<CaptionsQuery>,
) -> Result<impl IntoResponse, (StatusCode, Json<ApiError>)> {
    // Determine output format from Accept header
    let accept = headers
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or(content_types::SRT);

    let transcript = handlers::transcripts::get_transcript(&state, &user.tenant_id, &job_id)
        .await
        .map_err(|e| match e {
            voicegate_common::VoicegateError::NotFound(_) => {
                (StatusCode::NOT_FOUND, Json(e.into()))
            }
            voicegate_common::VoicegateError::Conflict(_) => (StatusCode::CONFLICT, Json(e.into())),
            _ => (StatusCode::INTERNAL_SERVER_ERROR, Json(e.into())),
        })?;

    if accept.contains("text/vtt") {
        Ok((
            [(header::CONTENT_TYPE, content_types::VTT)],
            transcript.to_vtt(),
        )
            .into_response())
    } else {
        Ok((
            [(header::CONTENT_TYPE, content_types::SRT)],
            transcript.to_srt(),
        )
            .into_response())
    }
}
