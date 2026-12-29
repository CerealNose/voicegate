//! Voicegate ASR Worker
//!
//! Processes transcription jobs from the queue with the configured ASR engine
//! (tinyasr by default; Whisper with the `whisper` feature).

use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use tokio::signal;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use voicegate_worker::metrics;
use voicegate_worker::worker::Worker;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "voicegate_worker=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    tracing::info!(
        "Starting Voicegate Worker v{}",
        voicegate_common::VOICEGATE_VERSION
    );

    // Initialize Prometheus metrics
    let metrics_handle = metrics::init_metrics();
    tracing::info!("Prometheus metrics initialized");

    // Load configuration: defaults, then VOICEGATE_CONFIG (TOML), then VOICEGATE_* overrides
    let config = voicegate_worker::config::load()?;

    // Determine worker type from environment (GPU applies to the Whisper engine only)
    let worker_type = std::env::var("VOICEGATE_WORKER_TYPE").unwrap_or_else(|_| "gpu".to_string());
    let use_gpu = config.asr.engine == voicegate_common::AsrEngineKind::Whisper
        && worker_type.to_lowercase() != "cpu"
        && config.asr.use_gpu;

    tracing::info!(
        engine = config.asr.engine.as_str(),
        worker_type = %worker_type,
        use_gpu = %use_gpu,
        "Initializing worker"
    );

    // Initialize worker. A missing or mismatched model is an error here, and the process
    // exits non-zero.
    let worker = Arc::new(Worker::new(config, use_gpu).await?);
    metrics::record_worker_info(&worker_type, &worker.model_info());

    // Spawn metrics server
    let metrics_port: u16 = std::env::var("VOICEGATE_METRICS_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(9090);

    let metrics_app = Router::new()
        .route(
            "/metrics",
            axum::routing::get(move || {
                let handle = metrics_handle.clone();
                async move { handle.render() }
            }),
        )
        .route("/health", axum::routing::get(|| async { "OK" }));

    let metrics_addr = SocketAddr::from(([0, 0, 0, 0], metrics_port));
    tracing::info!("Metrics available at http://{}/metrics", metrics_addr);

    tokio::spawn(async move {
        let listener = tokio::net::TcpListener::bind(metrics_addr).await.unwrap();
        axum::serve(listener, metrics_app).await.unwrap();
    });

    // Spawn worker tasks
    let worker_clone = worker.clone();
    let worker_handle = tokio::spawn(async move { worker_clone.run().await });

    // Wait for shutdown signal
    shutdown_signal().await;

    tracing::info!("Shutdown signal received, stopping worker...");

    // Graceful shutdown
    worker.shutdown().await;
    worker_handle.abort();

    tracing::info!("Worker stopped");

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("Failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("Failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
