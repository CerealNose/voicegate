//! ASR engines
//!
//! The worker runs exactly one engine, chosen by `[asr] engine`:
//!
//! - `tinyasr` (default): CPU-only INT4 Zipformer models, see [`TinyAsrEngine`].
//! - `whisper`: whisper.cpp through whisper-rs, compiled only with the `whisper` cargo feature.
//!
//! If the configured engine cannot start (missing model files, a build without the
//! feature), [`build_engine`] returns an error. It never falls back to another engine.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};

use voicegate_common::{AsrConfig, AsrEngineKind, AsrProvenance, Transcript};

mod tinyasr_engine;
#[cfg(feature = "whisper")]
mod whisper;

pub use self::tinyasr_engine::{LOCK_FILE, TinyAsrEngine, VENDORED_COMMIT, words_to_monologue};
#[cfg(feature = "whisper")]
pub use self::whisper::WhisperEngine;

/// Script that downloads and verifies tinyasr model files.
pub const FETCH_SCRIPT: &str = "scripts/fetch-models.sh";

/// A speech-to-text engine.
pub trait AsrEngine: Send + Sync {
    /// Engine name, as used in `[asr] engine`.
    fn name(&self) -> &'static str;

    /// Transcribe 16 kHz mono f32 samples.
    ///
    /// * `language` - language code for the job; empty or `"auto"` lets the engine decide
    ///   (the configured language, or spoken-language identification).
    /// * `vocabulary` - phrases to bias recognition toward (custom vocabulary).
    ///
    /// The returned transcript carries [`AsrProvenance`] in its metadata.
    fn transcribe(
        &self,
        samples: &[f32],
        language: &str,
        vocabulary: &[String],
    ) -> anyhow::Result<Transcript>;

    /// One-line description of the loaded model(s), for logs and metrics.
    fn model_info(&self) -> String;

    /// Provenance of the default model (for logs at startup).
    fn provenance(&self) -> AsrProvenance;
}

/// Build the engine named by `config.engine`.
///
/// `use_gpu` applies to Whisper only; tinyasr always runs on the CPU.
pub fn build_engine(config: &AsrConfig, use_gpu: bool) -> anyhow::Result<Box<dyn AsrEngine>> {
    match config.engine {
        AsrEngineKind::Tinyasr => {
            if use_gpu {
                tracing::debug!("tinyasr runs on the CPU; the GPU setting is not used");
            }
            Ok(Box::new(TinyAsrEngine::new(
                &config.tinyasr,
                config.workers,
            )?))
        }
        AsrEngineKind::Whisper => build_whisper(config, use_gpu),
    }
}

#[cfg(feature = "whisper")]
fn build_whisper(config: &AsrConfig, use_gpu: bool) -> anyhow::Result<Box<dyn AsrEngine>> {
    Ok(Box::new(WhisperEngine::new(&config.model_path, use_gpu)?))
}

#[cfg(not(feature = "whisper"))]
fn build_whisper(_config: &AsrConfig, _use_gpu: bool) -> anyhow::Result<Box<dyn AsrEngine>> {
    anyhow::bail!(
        "[asr] engine = \"whisper\" was requested, but this voicegate-worker was built without \
         the `whisper` cargo feature. Rebuild with `cargo build -p voicegate-worker --features whisper`, \
         or set engine = \"tinyasr\"."
    )
}

/// SHA-256 of a file, as lowercase hex, read in 1 MiB blocks.
pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(to_hex(&hasher.finalize()))
}

fn to_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_of_known_content() {
        let dir = std::env::temp_dir().join(format!("vg-sha-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("abc.txt");
        std::fs::write(&p, b"abc").unwrap();
        assert_eq!(
            sha256_file(&p).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn tinyasr_without_models_fails_and_names_the_fetch_script() {
        let mut config = AsrConfig::default();
        config.tinyasr.model_dir = "/nonexistent/voicegate-test-models".to_string();
        let err = build_engine(&config, false)
            .err()
            .expect("must fail")
            .to_string();
        assert!(err.contains(FETCH_SCRIPT), "{err}");
        assert!(err.contains("/nonexistent/voicegate-test-models"), "{err}");
    }

    #[cfg(not(feature = "whisper"))]
    #[test]
    fn whisper_without_feature_is_an_error_not_a_fallback() {
        let config = AsrConfig {
            engine: AsrEngineKind::Whisper,
            ..AsrConfig::default()
        };
        let err = build_engine(&config, false)
            .err()
            .expect("must fail")
            .to_string();
        assert!(err.contains("--features whisper"), "{err}");
    }
}
