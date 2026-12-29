//! Prometheus metrics for Voicegate API Gateway
//!
//! Exposes metrics on /metrics endpoint for Prometheus scraping.

use metrics::{counter, gauge, histogram};
use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};
use std::time::Instant;

/// Initialize Prometheus metrics exporter
pub fn init_metrics() -> PrometheusHandle {
    PrometheusBuilder::new()
        .install_recorder()
        .expect("Failed to install Prometheus recorder")
}

/// Record an HTTP request
pub fn record_request(method: &str, path: &str, status: u16, duration_ms: f64) {
    counter!(
        "http_requests_total",
        "method" => method.to_string(),
        "path" => path.to_string(),
        "status" => status.to_string()
    )
    .increment(1);

    histogram!(
        "http_request_duration_ms",
        "method" => method.to_string(),
        "path" => path.to_string()
    )
    .record(duration_ms);
}

/// Record a job submission
pub fn record_job_submitted(tenant_id: &str, priority: &str) {
    counter!(
        "jobs_submitted_total",
        "tenant_id" => tenant_id.to_string(),
        "priority" => priority.to_string()
    )
    .increment(1);
}

/// Record a job completion
pub fn record_job_completed(tenant_id: &str, status: &str, audio_duration_s: f64) {
    counter!(
        "jobs_completed_total",
        "tenant_id" => tenant_id.to_string(),
        "status" => status.to_string()
    )
    .increment(1);

    if audio_duration_s > 0.0 {
        histogram!("job_audio_duration_seconds").record(audio_duration_s);
    }
}

/// Record a streaming session
pub fn record_streaming_session_start(tenant_id: &str) {
    counter!(
        "streaming_sessions_total",
        "tenant_id" => tenant_id.to_string()
    )
    .increment(1);

    gauge!("streaming_sessions_active").increment(1.0);
}

/// Record streaming session end
pub fn record_streaming_session_end(duration_s: f64) {
    gauge!("streaming_sessions_active").decrement(1.0);
    histogram!("streaming_session_duration_seconds").record(duration_s);
}

/// Record audio bytes received (for streaming)
pub fn record_audio_bytes_received(bytes: u64) {
    counter!("audio_bytes_received_total").increment(bytes);
}

/// Record transcript bytes generated
pub fn record_transcript_bytes(bytes: u64) {
    counter!("transcript_bytes_generated_total").increment(bytes);
}

/// Record authentication events
pub fn record_auth_event(result: &str) {
    counter!(
        "auth_events_total",
        "result" => result.to_string()
    )
    .increment(1);
}

/// Record rate limit events
pub fn record_rate_limit_event(tenant_id: &str, allowed: bool) {
    counter!(
        "rate_limit_checks_total",
        "tenant_id" => tenant_id.to_string(),
        "allowed" => allowed.to_string()
    )
    .increment(1);
}

/// Record S3 operation
pub fn record_s3_operation(operation: &str, success: bool, duration_ms: f64) {
    counter!(
        "s3_operations_total",
        "operation" => operation.to_string(),
        "success" => success.to_string()
    )
    .increment(1);

    histogram!(
        "s3_operation_duration_ms",
        "operation" => operation.to_string()
    )
    .record(duration_ms);
}

/// Record Redis operation
pub fn record_redis_operation(operation: &str, success: bool, duration_ms: f64) {
    counter!(
        "redis_operations_total",
        "operation" => operation.to_string(),
        "success" => success.to_string()
    )
    .increment(1);

    histogram!(
        "redis_operation_duration_ms",
        "operation" => operation.to_string()
    )
    .record(duration_ms);
}

/// Helper struct for timing operations
pub struct Timer {
    start: Instant,
}

impl Timer {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }

    pub fn elapsed_ms(&self) -> f64 {
        self.start.elapsed().as_secs_f64() * 1000.0
    }
}

impl Default for Timer {
    fn default() -> Self {
        Self::new()
    }
}
