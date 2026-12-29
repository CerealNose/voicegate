//! Prometheus metrics for Voicegate Worker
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

/// Record ASR inference
pub fn record_asr_inference(model: &str, audio_duration_s: f64, processing_time_ms: f64) {
    counter!(
        "asr_inference_total",
        "model" => model.to_string()
    )
    .increment(1);

    histogram!(
        "asr_inference_duration_ms",
        "model" => model.to_string()
    )
    .record(processing_time_ms);

    histogram!("asr_audio_duration_seconds").record(audio_duration_s);

    // Real-time factor: processing_time / audio_duration
    if audio_duration_s > 0.0 {
        let rtf = (processing_time_ms / 1000.0) / audio_duration_s;
        histogram!(
            "asr_realtime_factor",
            "model" => model.to_string()
        )
        .record(rtf);
    }
}

/// Record NLP processing
pub fn record_nlp_inference(feature: &str, duration_ms: f64) {
    counter!(
        "nlp_inference_total",
        "feature" => feature.to_string()
    )
    .increment(1);

    histogram!(
        "nlp_inference_duration_ms",
        "feature" => feature.to_string()
    )
    .record(duration_ms);
}

/// Record job processing
pub fn record_job_processed(status: &str, audio_duration_s: f64, total_time_ms: f64) {
    counter!(
        "jobs_processed_total",
        "status" => status.to_string()
    )
    .increment(1);

    histogram!("job_audio_duration_seconds").record(audio_duration_s);
    histogram!("job_total_processing_time_ms").record(total_time_ms);
}

/// Record job start
pub fn record_job_started() {
    gauge!("jobs_in_progress").increment(1.0);
}

/// Record job end
pub fn record_job_finished() {
    gauge!("jobs_in_progress").decrement(1.0);
}

/// Record audio download
pub fn record_audio_download(success: bool, size_bytes: u64, duration_ms: f64) {
    counter!(
        "audio_downloads_total",
        "success" => success.to_string()
    )
    .increment(1);

    if success {
        histogram!("audio_download_size_bytes").record(size_bytes as f64);
        histogram!("audio_download_duration_ms").record(duration_ms);
    }
}

/// Record queue polling
pub fn record_queue_poll(queue: &str, jobs_found: u64) {
    counter!(
        "queue_polls_total",
        "queue" => queue.to_string()
    )
    .increment(1);

    gauge!(
        "queue_jobs_found",
        "queue" => queue.to_string()
    )
    .set(jobs_found as f64);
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

/// Record GPU memory usage (if available)
pub fn record_gpu_memory(used_mb: f64, total_mb: f64) {
    gauge!("gpu_memory_used_mb").set(used_mb);
    gauge!("gpu_memory_total_mb").set(total_mb);
    gauge!("gpu_memory_utilization").set(used_mb / total_mb);
}

/// Record worker type
pub fn record_worker_info(worker_type: &str, model: &str) {
    gauge!(
        "worker_info",
        "worker_type" => worker_type.to_string(),
        "model" => model.to_string()
    )
    .set(1.0);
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
