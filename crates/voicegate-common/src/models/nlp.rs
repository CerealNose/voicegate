//! NLP analysis result types
//!
//! Data models for sentiment analysis, named entity recognition,
//! topic extraction, and summarization.

use serde::{Deserialize, Serialize};

/// Complete NLP analysis results for a transcript
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NlpResults {
    /// Job ID these results belong to
    pub job_id: String,

    /// Sentiment analysis results
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sentiment: Option<SentimentResult>,

    /// Named entity recognition results
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entities: Option<NerResult>,

    /// Topic extraction results
    #[serde(skip_serializing_if = "Option::is_none")]
    pub topics: Option<TopicResult>,

    /// Summarization results
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<SummaryResult>,
}

impl NlpResults {
    /// Create new empty NLP results for a job
    pub fn new(job_id: &str) -> Self {
        Self {
            job_id: job_id.to_string(),
            sentiment: None,
            entities: None,
            topics: None,
            summary: None,
        }
    }

    /// Check if any NLP analysis was performed
    pub fn has_results(&self) -> bool {
        self.sentiment.is_some()
            || self.entities.is_some()
            || self.topics.is_some()
            || self.summary.is_some()
    }
}

// ============================================================
// Sentiment Analysis
// ============================================================

/// Sentiment analysis result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SentimentResult {
    /// Overall sentiment label
    pub label: SentimentLabel,

    /// Confidence score (0.0 - 1.0)
    pub score: f32,

    /// Per-monologue sentiment (if speaker diarization was used)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub monologue_sentiments: Option<Vec<MonologueSentiment>>,
}

/// Sentiment labels
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SentimentLabel {
    Positive,
    Negative,
    Neutral,
}

impl std::fmt::Display for SentimentLabel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SentimentLabel::Positive => write!(f, "positive"),
            SentimentLabel::Negative => write!(f, "negative"),
            SentimentLabel::Neutral => write!(f, "neutral"),
        }
    }
}

/// Sentiment for a specific speaker segment
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonologueSentiment {
    /// Speaker ID
    pub speaker: i32,

    /// Sentiment label for this segment
    pub label: SentimentLabel,

    /// Confidence score
    pub score: f32,

    /// Start timestamp
    pub ts: f64,

    /// End timestamp
    pub end_ts: f64,
}

// ============================================================
// Named Entity Recognition
// ============================================================

/// NER extraction result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NerResult {
    /// List of extracted entities
    pub entities: Vec<NamedEntity>,

    /// Entity counts by type
    pub entity_counts: EntityCounts,
}

/// A single named entity
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NamedEntity {
    /// The entity text as found in transcript
    pub text: String,

    /// Entity type/category
    pub entity_type: EntityType,

    /// Confidence score
    pub score: f32,

    /// Start timestamp in audio (if available)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ts: Option<f64>,

    /// End timestamp in audio (if available)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_ts: Option<f64>,

    /// Character offset in text
    pub char_start: usize,

    /// Character end offset in text
    pub char_end: usize,
}

/// Entity types (compatible with common NER schemas)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum EntityType {
    /// Person name
    #[serde(alias = "PER")]
    Person,

    /// Organization/company
    #[serde(alias = "ORG")]
    Organization,

    /// Location/place
    #[serde(alias = "LOC", alias = "GPE")]
    Location,

    /// Date or time expression
    #[serde(alias = "DATE", alias = "TIME")]
    DateTime,

    /// Monetary value
    #[serde(alias = "MONEY")]
    Money,

    /// Percentage
    #[serde(alias = "PERCENT")]
    Percent,

    /// Product name
    Product,

    /// Event name
    Event,

    /// Miscellaneous
    #[serde(alias = "MISC")]
    Other,
}

impl std::fmt::Display for EntityType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EntityType::Person => write!(f, "PERSON"),
            EntityType::Organization => write!(f, "ORGANIZATION"),
            EntityType::Location => write!(f, "LOCATION"),
            EntityType::DateTime => write!(f, "DATETIME"),
            EntityType::Money => write!(f, "MONEY"),
            EntityType::Percent => write!(f, "PERCENT"),
            EntityType::Product => write!(f, "PRODUCT"),
            EntityType::Event => write!(f, "EVENT"),
            EntityType::Other => write!(f, "OTHER"),
        }
    }
}

/// Entity counts by type
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntityCounts {
    #[serde(default, skip_serializing_if = "is_zero")]
    pub person: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub organization: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub location: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub datetime: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub money: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub other: usize,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

// ============================================================
// Topic Extraction
// ============================================================

/// Topic extraction result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopicResult {
    /// Extracted topics
    pub topics: Vec<Topic>,

    /// Keywords extracted from text
    pub keywords: Vec<Keyword>,
}

/// A topic cluster
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Topic {
    /// Topic label/name
    pub label: String,

    /// Confidence/relevance score
    pub score: f32,

    /// Representative keywords for this topic
    pub keywords: Vec<String>,
}

/// A keyword with score
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Keyword {
    /// The keyword text
    pub text: String,

    /// Relevance score
    pub score: f32,
}

// ============================================================
// Summarization
// ============================================================

/// Summarization result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SummaryResult {
    /// The generated summary text
    pub summary: String,

    /// Type of summary
    pub summary_type: SummaryType,

    /// Compression ratio (summary length / original length)
    pub compression_ratio: f32,

    /// Word count of summary
    pub word_count: usize,

    /// Word count of original text
    pub original_word_count: usize,
}

/// Summary type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SummaryType {
    /// AI-generated summary
    Abstractive,

    /// Extracted key sentences
    Extractive,
}

// ============================================================
// NLP Configuration
// ============================================================

/// Configuration for NLP processing
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NlpConfig {
    /// Enable sentiment analysis
    #[serde(default)]
    pub extract_sentiment: bool,

    /// Enable named entity recognition
    #[serde(default)]
    pub extract_entities: bool,

    /// Enable topic extraction
    #[serde(default)]
    pub extract_topics: bool,

    /// Enable summarization
    #[serde(default)]
    pub summarize: bool,

    /// Maximum words for summary (default: 150)
    #[serde(default = "default_summary_max_words")]
    pub summary_max_words: usize,
}

fn default_summary_max_words() -> usize {
    150
}

impl NlpConfig {
    /// Check if any NLP feature is enabled
    pub fn is_enabled(&self) -> bool {
        self.extract_sentiment || self.extract_entities || self.extract_topics || self.summarize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_nlp_results_new() {
        let results = NlpResults::new("job_123");
        assert_eq!(results.job_id, "job_123");
        assert!(results.sentiment.is_none());
        assert!(results.entities.is_none());
        assert!(results.topics.is_none());
        assert!(results.summary.is_none());
    }

    #[test]
    fn test_nlp_results_has_results() {
        let mut results = NlpResults::new("job_123");
        assert!(!results.has_results());

        results.sentiment = Some(SentimentResult {
            label: SentimentLabel::Positive,
            score: 0.95,
            monologue_sentiments: None,
        });
        assert!(results.has_results());
    }

    #[test]
    fn test_nlp_config_default() {
        let config: NlpConfig = Default::default();
        assert!(!config.extract_sentiment);
        assert!(!config.extract_entities);
        assert!(!config.extract_topics);
        assert!(!config.summarize);
        // Note: Default trait gives 0, serde default gives 150
        assert_eq!(config.summary_max_words, 0);
    }

    #[test]
    fn test_nlp_config_serde_default() {
        // Test that serde deserializes with proper defaults
        let json = "{}";
        let config: NlpConfig = serde_json::from_str(json).unwrap();
        assert_eq!(config.summary_max_words, 150);
    }

    #[test]
    fn test_nlp_config_is_enabled() {
        let mut config = NlpConfig::default();
        assert!(!config.is_enabled());

        config.extract_sentiment = true;
        assert!(config.is_enabled());

        config.extract_sentiment = false;
        config.summarize = true;
        assert!(config.is_enabled());
    }

    #[test]
    fn test_sentiment_label_display() {
        assert_eq!(format!("{}", SentimentLabel::Positive), "positive");
        assert_eq!(format!("{}", SentimentLabel::Negative), "negative");
        assert_eq!(format!("{}", SentimentLabel::Neutral), "neutral");
    }

    #[test]
    fn test_sentiment_label_serialization() {
        let label = SentimentLabel::Positive;
        let json = serde_json::to_string(&label).unwrap();
        assert_eq!(json, "\"positive\"");

        let label: SentimentLabel = serde_json::from_str("\"negative\"").unwrap();
        assert_eq!(label, SentimentLabel::Negative);
    }

    #[test]
    fn test_entity_type_display() {
        assert_eq!(format!("{}", EntityType::Person), "PERSON");
        assert_eq!(format!("{}", EntityType::Organization), "ORGANIZATION");
        assert_eq!(format!("{}", EntityType::Location), "LOCATION");
        assert_eq!(format!("{}", EntityType::DateTime), "DATETIME");
        assert_eq!(format!("{}", EntityType::Money), "MONEY");
        assert_eq!(format!("{}", EntityType::Percent), "PERCENT");
        assert_eq!(format!("{}", EntityType::Product), "PRODUCT");
        assert_eq!(format!("{}", EntityType::Event), "EVENT");
        assert_eq!(format!("{}", EntityType::Other), "OTHER");
    }

    #[test]
    fn test_entity_type_serialization() {
        let entity_type = EntityType::Person;
        let json = serde_json::to_string(&entity_type).unwrap();
        assert_eq!(json, "\"PERSON\"");

        // Test alias parsing
        let entity_type: EntityType = serde_json::from_str("\"PER\"").unwrap();
        assert_eq!(entity_type, EntityType::Person);

        let entity_type: EntityType = serde_json::from_str("\"ORG\"").unwrap();
        assert_eq!(entity_type, EntityType::Organization);

        let entity_type: EntityType = serde_json::from_str("\"LOC\"").unwrap();
        assert_eq!(entity_type, EntityType::Location);
    }

    #[test]
    fn test_summary_type_serialization() {
        let summary_type = SummaryType::Extractive;
        let json = serde_json::to_string(&summary_type).unwrap();
        assert_eq!(json, "\"extractive\"");

        let summary_type: SummaryType = serde_json::from_str("\"abstractive\"").unwrap();
        assert_eq!(summary_type, SummaryType::Abstractive);
    }

    #[test]
    fn test_entity_counts_default() {
        let counts: EntityCounts = Default::default();
        assert_eq!(counts.person, 0);
        assert_eq!(counts.organization, 0);
        assert_eq!(counts.location, 0);
        assert_eq!(counts.datetime, 0);
        assert_eq!(counts.money, 0);
        assert_eq!(counts.other, 0);
    }

    #[test]
    fn test_named_entity_serialization() {
        let entity = NamedEntity {
            text: "John Doe".to_string(),
            entity_type: EntityType::Person,
            score: 0.98,
            ts: Some(1.5),
            end_ts: Some(2.0),
            char_start: 0,
            char_end: 8,
        };

        let json = serde_json::to_string(&entity).unwrap();
        assert!(json.contains("\"text\":\"John Doe\""));
        assert!(json.contains("\"entity_type\":\"PERSON\""));
        assert!(json.contains("\"score\":0.98"));
    }

    #[test]
    fn test_sentiment_result_serialization() {
        let result = SentimentResult {
            label: SentimentLabel::Positive,
            score: 0.85,
            monologue_sentiments: Some(vec![MonologueSentiment {
                speaker: 0,
                label: SentimentLabel::Positive,
                score: 0.9,
                ts: 0.0,
                end_ts: 5.0,
            }]),
        };

        let json = serde_json::to_string(&result).unwrap();
        let parsed: SentimentResult = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.label, SentimentLabel::Positive);
        assert_eq!(parsed.score, 0.85);
        assert!(parsed.monologue_sentiments.is_some());
    }

    #[test]
    fn test_topic_result_serialization() {
        let result = TopicResult {
            topics: vec![Topic {
                label: "Technology".to_string(),
                score: 0.92,
                keywords: vec!["AI".to_string(), "machine learning".to_string()],
            }],
            keywords: vec![Keyword {
                text: "artificial intelligence".to_string(),
                score: 0.88,
            }],
        };

        let json = serde_json::to_string(&result).unwrap();
        let parsed: TopicResult = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.topics.len(), 1);
        assert_eq!(parsed.topics[0].label, "Technology");
        assert_eq!(parsed.keywords.len(), 1);
    }

    #[test]
    fn test_summary_result_serialization() {
        let result = SummaryResult {
            summary: "This is a summary of the transcript.".to_string(),
            summary_type: SummaryType::Extractive,
            compression_ratio: 0.25,
            word_count: 7,
            original_word_count: 28,
        };

        let json = serde_json::to_string(&result).unwrap();
        let parsed: SummaryResult = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.summary, "This is a summary of the transcript.");
        assert_eq!(parsed.summary_type, SummaryType::Extractive);
        assert_eq!(parsed.compression_ratio, 0.25);
    }

    #[test]
    fn test_ner_result_serialization() {
        let result = NerResult {
            entities: vec![NamedEntity {
                text: "New York".to_string(),
                entity_type: EntityType::Location,
                score: 0.95,
                ts: None,
                end_ts: None,
                char_start: 10,
                char_end: 18,
            }],
            entity_counts: EntityCounts {
                person: 0,
                organization: 0,
                location: 1,
                datetime: 0,
                money: 0,
                other: 0,
            },
        };

        let json = serde_json::to_string(&result).unwrap();
        let parsed: NerResult = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.entities.len(), 1);
        assert_eq!(parsed.entity_counts.location, 1);
    }
}
