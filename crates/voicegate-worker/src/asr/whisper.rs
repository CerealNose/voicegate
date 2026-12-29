//! Whisper ASR engine using whisper-rs (cargo feature `whisper`)

use std::path::Path;
use std::sync::Arc;

use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use voicegate_common::{AsrProvenance, Monologue, Transcript};

use super::{AsrEngine, sha256_file};

/// Whisper ASR engine
pub struct WhisperEngine {
    /// Whisper context
    ctx: Option<Arc<WhisperContext>>,

    /// Path to model
    model_path: String,

    /// Whether to use GPU
    use_gpu: bool,

    /// SHA-256 of the model file, for transcript provenance
    model_sha256: String,
}

impl WhisperEngine {
    /// Create a new Whisper engine
    pub fn new(model_path: &str, use_gpu: bool) -> anyhow::Result<Self> {
        tracing::info!(
            model_path = %model_path,
            use_gpu = %use_gpu,
            "Initializing Whisper engine"
        );

        // A missing model is a startup error, never an engine that returns empty transcripts
        if !Path::new(model_path).is_file() {
            anyhow::bail!(
                "Whisper model not found at {model_path}. Set [asr] model_path or VOICEGATE_MODEL_PATH \
                 to a ggml Whisper model file."
            );
        }
        let model_sha256 = sha256_file(Path::new(model_path))?;

        // Load the Whisper model
        let ctx_params = WhisperContextParameters::default();

        let ctx = WhisperContext::new_with_params(model_path, ctx_params)
            .map_err(|e| anyhow::anyhow!("Failed to load Whisper model: {}", e))?;

        tracing::info!("Whisper model loaded successfully");

        Ok(Self {
            ctx: Some(Arc::new(ctx)),
            model_path: model_path.to_string(),
            use_gpu,
            model_sha256,
        })
    }

    /// Transcribe audio samples (16kHz mono f32)
    ///
    /// # Arguments
    /// * `samples` - Audio samples at 16kHz, mono, f32 format
    /// * `language` - ISO 639-1 language code, or "auto" for auto-detection
    /// * `initial_prompt` - Optional prompt to bias transcription (e.g., custom vocabulary phrases)
    fn transcribe_with_prompt(
        &self,
        samples: &[f32],
        language: &str,
        initial_prompt: Option<&str>,
    ) -> anyhow::Result<Transcript> {
        let duration = samples.len() as f64 / 16000.0;

        tracing::debug!(
            samples_count = samples.len(),
            duration_seconds = duration,
            language = %language,
            has_prompt = initial_prompt.is_some(),
            "Transcribing audio"
        );

        // If no model loaded, return empty transcript
        let ctx = match &self.ctx {
            Some(ctx) => ctx,
            None => {
                tracing::warn!("No Whisper model loaded, returning empty transcript");
                return Ok(Transcript::new());
            }
        };

        // Create state for this transcription
        let mut state = ctx
            .create_state()
            .map_err(|e| anyhow::anyhow!("Failed to create Whisper state: {}", e))?;

        // Configure transcription parameters
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });

        // Set language (None for auto-detect)
        if language != "auto" && !language.is_empty() {
            params.set_language(Some(language));
        }

        // Set initial prompt for vocabulary biasing
        if let Some(prompt) = initial_prompt {
            params.set_initial_prompt(prompt);
            tracing::debug!(
                prompt_length = prompt.len(),
                "Set initial prompt for transcription"
            );
        }

        // Enable token-level timestamps for word timing
        params.set_token_timestamps(true);
        params.set_max_len(1); // Force word-level segmentation

        // Disable unnecessary output
        params.set_print_special(false);
        params.set_print_realtime(false);
        params.set_print_progress(false);

        // Run transcription
        state
            .full(params, samples)
            .map_err(|e| anyhow::anyhow!("Whisper transcription failed: {}", e))?;

        // Get detected language (only meaningful when auto-detection is used)
        let detected_language = if language == "auto" || language.is_empty() {
            state
                .full_lang_id_from_state()
                .ok()
                .and_then(|lang_id| whisper_rs::get_lang_str(lang_id).map(|s| s.to_string()))
        } else {
            None
        };

        if let Some(ref lang) = detected_language {
            tracing::info!(detected_language = %lang, "Auto-detected language");
        }

        // Extract segments and build transcript
        let num_segments = state
            .full_n_segments()
            .map_err(|e| anyhow::anyhow!("Failed to get segment count: {}", e))?;

        tracing::debug!(num_segments = num_segments, "Transcription complete");

        let mut transcript = Transcript::new().with_detected_language(detected_language);
        let mut monologue = Monologue::new(0); // Default speaker 0

        for i in 0..num_segments {
            let segment_text = state
                .full_get_segment_text(i)
                .map_err(|e| anyhow::anyhow!("Failed to get segment text: {}", e))?;

            let start_ts = state
                .full_get_segment_t0(i)
                .map_err(|e| anyhow::anyhow!("Failed to get segment start: {}", e))?;

            let end_ts = state
                .full_get_segment_t1(i)
                .map_err(|e| anyhow::anyhow!("Failed to get segment end: {}", e))?;

            // Convert Whisper timestamps (centiseconds) to seconds
            let start_sec = start_ts as f64 / 100.0;
            let end_sec = end_ts as f64 / 100.0;

            // Try to get token-level timestamps for word boundaries
            let num_tokens = state.full_n_tokens(i).unwrap_or(0);

            if num_tokens > 0 {
                // Process individual tokens for word-level timing
                let mut current_word = String::new();
                let mut word_start: Option<f64> = None;
                let mut last_end = start_sec;

                for t in 0..num_tokens {
                    if let (Ok(token_text), Ok(token_data)) = (
                        state.full_get_token_text(i, t),
                        state.full_get_token_data(i, t),
                    ) {
                        let token_start = token_data.t0 as f64 / 100.0;
                        let token_end = token_data.t1 as f64 / 100.0;
                        let confidence = token_data.p as f64;

                        // Check if this is a word boundary (starts with space or is punctuation)
                        let is_word_start = token_text.starts_with(' ') || current_word.is_empty();

                        if is_word_start && !current_word.is_empty() {
                            // Emit the previous word
                            let word = current_word.trim();
                            if !word.is_empty() {
                                monologue.add_word(
                                    word,
                                    word_start.unwrap_or(last_end),
                                    token_start,
                                    confidence,
                                );
                                monologue.add_punctuation(" ");
                            }
                            current_word.clear();
                            word_start = Some(token_start);
                        }

                        if word_start.is_none() {
                            word_start = Some(token_start);
                        }

                        current_word.push_str(&token_text);
                        last_end = token_end;
                    }
                }

                // Emit final word if any
                let word = current_word.trim();
                if !word.is_empty() {
                    monologue.add_word(word, word_start.unwrap_or(start_sec), end_sec, 0.9);
                }
            } else {
                // Fallback: use segment-level timing
                let text = segment_text.trim();
                if !text.is_empty() {
                    // Split segment into words with estimated timing
                    let words: Vec<&str> = text.split_whitespace().collect();
                    let word_duration = (end_sec - start_sec) / words.len().max(1) as f64;

                    for (idx, word) in words.iter().enumerate() {
                        let word_start = start_sec + (idx as f64 * word_duration);
                        let word_end = word_start + word_duration;
                        monologue.add_word(word, word_start, word_end, 0.85);
                        if idx < words.len() - 1 {
                            monologue.add_punctuation(" ");
                        }
                    }
                }
            }
        }

        // Add final punctuation if we have content
        if !monologue.elements.is_empty() {
            monologue.add_punctuation(".");
        }

        transcript.monologues.push(monologue);

        tracing::info!(
            duration_seconds = duration,
            segments = num_segments,
            "Transcription completed"
        );

        Ok(transcript)
    }

    /// Check if the model is loaded
    pub fn is_loaded(&self) -> bool {
        self.ctx.is_some()
    }
}

impl AsrEngine for WhisperEngine {
    fn name(&self) -> &'static str {
        "whisper"
    }

    fn transcribe(
        &self,
        samples: &[f32],
        language: &str,
        vocabulary: &[String],
    ) -> anyhow::Result<Transcript> {
        let prompt = (!vocabulary.is_empty()).then(|| vocabulary.join(", "));
        let transcript = self.transcribe_with_prompt(samples, language, prompt.as_deref())?;
        let language_used = if language.is_empty() || language == "auto" {
            transcript.detected_language.clone()
        } else {
            Some(language.to_string())
        };
        let source = if language.is_empty() || language == "auto" {
            "whisper"
        } else {
            "job"
        };
        Ok(transcript.with_provenance(AsrProvenance {
            language: language_used,
            language_source: Some(source.to_string()),
            ..self.provenance()
        }))
    }

    fn model_info(&self) -> String {
        let loaded = if self.ctx.is_some() {
            "loaded"
        } else {
            "not loaded"
        };
        format!(
            "Whisper model: {} ({}), GPU: {}",
            self.model_path, loaded, self.use_gpu
        )
    }

    fn provenance(&self) -> AsrProvenance {
        AsrProvenance {
            engine: "whisper".to_string(),
            engine_version: "whisper-rs 0.12".to_string(),
            model_id: Path::new(&self.model_path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| self.model_path.clone()),
            model_revision: None,
            model_sha256: self.model_sha256.clone(),
            loaded_sha256: None,
            language: None,
            language_source: None,
            language_probability: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_engine_without_model() {
        // A missing model is a startup error (it used to give an engine that returned
        // empty transcripts)
        let err = WhisperEngine::new("/tmp/nonexistent_model", false)
            .err()
            .expect("missing model must be an error")
            .to_string();
        assert!(err.contains("/tmp/nonexistent_model"), "{err}");
        assert!(err.contains("VOICEGATE_MODEL_PATH"), "{err}");
    }

    #[test]
    fn test_model_info() {
        let engine = WhisperEngine {
            ctx: None,
            model_path: "/tmp/model".to_string(),
            use_gpu: true,
            model_sha256: "00".repeat(32),
        };
        let info = engine.model_info();
        assert!(info.contains("/tmp/model"));
        assert!(info.contains("not loaded"));
        assert!(info.contains("GPU: true"));
        assert_eq!(engine.provenance().engine, "whisper");
        assert_eq!(engine.provenance().model_id, "model");
    }
}
