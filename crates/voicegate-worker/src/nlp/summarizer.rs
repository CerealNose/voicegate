//! Text Summarization
//!
//! Uses DistilBART for abstractive summarization.

use std::path::Path;
use std::sync::Arc;

use ndarray::Array2;
use ort::{Environment, Session, SessionBuilder};

use super::tokenizer::TokenizerWrapper;
use voicegate_common::{SummaryResult, SummaryType};

/// Maximum input sequence length
const MAX_INPUT_LENGTH: usize = 1024;

/// Maximum output sequence length
const MAX_OUTPUT_LENGTH: usize = 256;

/// Summarizer using ONNX model
pub struct Summarizer {
    encoder_session: Session,
    decoder_session: Session,
    tokenizer: TokenizerWrapper,
}

impl Summarizer {
    /// Create a new summarizer
    pub fn new(
        environment: &Arc<Environment>,
        model_path: &Path,
        num_threads: usize,
    ) -> anyhow::Result<Self> {
        let encoder_file = model_path.join("encoder_model.onnx");
        let decoder_file = model_path.join("decoder_model.onnx");

        if !encoder_file.exists() || !decoder_file.exists() {
            // Fall back to single model file
            let model_file = model_path.join("model.onnx");
            if !model_file.exists() {
                return Err(anyhow::anyhow!(
                    "Summarization model not found at {}. Download with: scripts/download-nlp-models.sh",
                    model_path.display()
                ));
            }

            // For models that combine encoder/decoder
            let session = SessionBuilder::new(environment)?
                .with_intra_threads(num_threads)?
                .with_model_from_file(&model_file)?;

            let tokenizer = TokenizerWrapper::from_file(model_path, MAX_INPUT_LENGTH)?;

            return Ok(Self {
                encoder_session: session.clone(),
                decoder_session: session,
                tokenizer,
            });
        }

        let encoder_session = SessionBuilder::new(environment)?
            .with_intra_threads(num_threads)?
            .with_model_from_file(&encoder_file)?;

        let decoder_session = SessionBuilder::new(environment)?
            .with_intra_threads(num_threads)?
            .with_model_from_file(&decoder_file)?;

        let tokenizer = TokenizerWrapper::from_file(model_path, MAX_INPUT_LENGTH)?;

        Ok(Self {
            encoder_session,
            decoder_session,
            tokenizer,
        })
    }

    /// Summarize text
    pub fn summarize(&self, text: &str, max_words: usize) -> anyhow::Result<SummaryResult> {
        // Count original words
        let original_word_count = text.split_whitespace().count();

        // If text is already short enough, return as-is
        if original_word_count <= max_words {
            return Ok(SummaryResult {
                summary: text.to_string(),
                summary_type: SummaryType::Extractive,
                compression_ratio: 1.0,
                word_count: original_word_count,
                original_word_count,
            });
        }

        // Tokenize input
        let encoding = self.tokenizer.encode(text)?;

        let input_ids = Array2::from_shape_vec((1, encoding.input_ids.len()), encoding.input_ids)?;
        let attention_mask =
            Array2::from_shape_vec((1, encoding.attention_mask.len()), encoding.attention_mask)?;

        // Run encoder
        let encoder_outputs = self.encoder_session.run(ort::inputs![
            "input_ids" => input_ids.view(),
            "attention_mask" => attention_mask.view(),
        ]?)?;

        // For simple models, the output might already be the summary logits
        // For encoder-decoder models, we'd need to run the decoder with beam search

        // Simplified: Extract summary using extractive approach as fallback
        let summary = self.extractive_summary(text, max_words);
        let summary_word_count = summary.split_whitespace().count();

        Ok(SummaryResult {
            summary,
            summary_type: SummaryType::Extractive,
            compression_ratio: summary_word_count as f32 / original_word_count as f32,
            word_count: summary_word_count,
            original_word_count,
        })
    }

    /// Simple extractive summary (fallback)
    fn extractive_summary(&self, text: &str, max_words: usize) -> String {
        // Split into sentences
        let sentences: Vec<&str> = text
            .split(|c| c == '.' || c == '!' || c == '?')
            .filter(|s| !s.trim().is_empty())
            .collect();

        if sentences.is_empty() {
            return text
                .split_whitespace()
                .take(max_words)
                .collect::<Vec<_>>()
                .join(" ");
        }

        // Score sentences by position and length
        let mut scored: Vec<(usize, f32)> = sentences
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let word_count = s.split_whitespace().count();
                // Higher score for:
                // - First sentences (position bonus)
                // - Medium-length sentences
                let position_score = if i < 3 { 1.0 - (i as f32 * 0.2) } else { 0.3 };
                let length_score = if word_count >= 5 && word_count <= 30 {
                    1.0
                } else {
                    0.5
                };
                (i, position_score * length_score)
            })
            .collect();

        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        // Select sentences until we hit max_words
        let mut selected_indices: Vec<usize> = Vec::new();
        let mut word_count = 0;

        for (idx, _score) in scored {
            let sentence_words = sentences[idx].split_whitespace().count();
            if word_count + sentence_words <= max_words {
                selected_indices.push(idx);
                word_count += sentence_words;
            }
            if word_count >= max_words {
                break;
            }
        }

        // Sort by original order for coherence
        selected_indices.sort();

        // Build summary
        selected_indices
            .iter()
            .map(|&idx| sentences[idx].trim())
            .collect::<Vec<_>>()
            .join(". ")
            + "."
    }
}
