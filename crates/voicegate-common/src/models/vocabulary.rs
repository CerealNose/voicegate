//! Custom vocabulary models

use chrono::{DateTime, Utc};
use serde::{Deserialize as SerdeDeserialize, Serialize as SerdeSerialize};
use uuid::Uuid;

/// Vocabulary status
#[derive(Debug, Clone, Copy, PartialEq, Eq, SerdeSerialize, SerdeDeserialize)]
#[serde(rename_all = "snake_case")]
pub enum VocabularyStatus {
    InProgress,
    Complete,
    Failed,
}

/// Custom vocabulary request
#[derive(Debug, Clone, SerdeSerialize, SerdeDeserialize)]
pub struct CustomVocabularyRequest {
    /// List of custom phrases/terms (max 50)
    pub phrases: Vec<String>,

    /// Custom metadata (max 512 chars)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<String>,
}

/// Custom vocabulary (follows the Rev.ai job API shape)
#[derive(Debug, Clone, SerdeSerialize, SerdeDeserialize)]
pub struct CustomVocabulary {
    /// Vocabulary ID (format: vocab_xxx)
    pub id: String,

    /// Vocabulary status
    pub status: VocabularyStatus,

    /// Creation timestamp
    pub created_on: DateTime<Utc>,

    /// List of phrases
    pub phrases: Vec<String>,

    /// Custom metadata
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<String>,
}

impl CustomVocabulary {
    /// Create a new vocabulary with generated ID
    pub fn new(phrases: Vec<String>, metadata: Option<String>) -> Self {
        Self {
            id: format!("vocab_{}", Uuid::new_v4().simple()),
            status: VocabularyStatus::InProgress,
            created_on: Utc::now(),
            phrases,
            metadata,
        }
    }

    /// Mark vocabulary as complete
    pub fn complete(&mut self) {
        self.status = VocabularyStatus::Complete;
    }

    /// Mark vocabulary as failed
    pub fn fail(&mut self) {
        self.status = VocabularyStatus::Failed;
    }
}

/// Internal vocabulary metadata stored in S3
#[derive(Debug, Clone, SerdeSerialize, SerdeDeserialize)]
pub struct VocabularyMetadata {
    pub vocabulary: CustomVocabulary,
    pub tenant_id: String,
}
