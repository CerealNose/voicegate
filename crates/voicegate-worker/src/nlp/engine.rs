//! ONNX Runtime Engine
//!
//! Manages ONNX Runtime sessions for NLP models.

use std::path::Path;
use std::sync::Arc;

use ort::{Environment, Session, SessionBuilder};

use super::ner::NerExtractor;
use super::sentiment::SentimentAnalyzer;
use super::summarizer::Summarizer;
use super::topics::TopicExtractor;

/// NLP Engine configuration
#[derive(Debug, Clone)]
pub struct NlpEngineConfig {
    /// Path to model directory
    pub model_dir: String,

    /// Number of threads for ONNX Runtime
    pub num_threads: usize,
}

impl Default for NlpEngineConfig {
    fn default() -> Self {
        Self {
            model_dir: "/models/nlp".to_string(),
            num_threads: 4,
        }
    }
}

/// Central NLP engine managing all ONNX models
pub struct NlpEngine {
    environment: Arc<Environment>,
    sentiment: SentimentAnalyzer,
    ner: NerExtractor,
    topics: TopicExtractor,
    summarizer: Summarizer,
}

impl NlpEngine {
    /// Create a new NLP engine
    pub fn new(config: &NlpEngineConfig) -> anyhow::Result<Self> {
        // Create ONNX Runtime environment
        let environment = Arc::new(Environment::builder().with_name("voicegate_nlp").build()?);

        let model_dir = Path::new(&config.model_dir);

        // Initialize sentiment analyzer
        let sentiment = SentimentAnalyzer::new(
            &environment,
            &model_dir.join("sentiment"),
            config.num_threads,
        )?;

        // Initialize NER extractor
        let ner = NerExtractor::new(&environment, &model_dir.join("ner"), config.num_threads)?;

        // Initialize topic extractor
        let topics =
            TopicExtractor::new(&environment, &model_dir.join("topics"), config.num_threads)?;

        // Initialize summarizer
        let summarizer = Summarizer::new(
            &environment,
            &model_dir.join("summarizer"),
            config.num_threads,
        )?;

        tracing::info!(
            model_dir = %config.model_dir,
            "NLP engine initialized"
        );

        Ok(Self {
            environment,
            sentiment,
            ner,
            topics,
            summarizer,
        })
    }

    /// Get sentiment analyzer
    pub fn sentiment(&self) -> &SentimentAnalyzer {
        &self.sentiment
    }

    /// Get NER extractor
    pub fn ner(&self) -> &NerExtractor {
        &self.ner
    }

    /// Get topic extractor
    pub fn topics(&self) -> &TopicExtractor {
        &self.topics
    }

    /// Get summarizer
    pub fn summarizer(&self) -> &Summarizer {
        &self.summarizer
    }
}
