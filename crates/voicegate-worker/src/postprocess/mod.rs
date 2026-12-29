//! Transcript post-processing module
//!
//! Provides filtering and cleanup of transcripts after ASR processing.

mod disfluency;
mod profanity;

pub use disfluency::DisfluencyRemover;
pub use profanity::ProfanityFilter;

use voicegate_common::Transcript;

/// Configuration for post-processing
pub struct PostProcessConfig {
    pub filter_profanity: bool,
    pub remove_disfluencies: bool,
}

/// Main post-processor that orchestrates all transformations
pub struct TranscriptPostProcessor {
    profanity_filter: Option<ProfanityFilter>,
    disfluency_remover: Option<DisfluencyRemover>,
}

impl TranscriptPostProcessor {
    /// Create a new post-processor with the given configuration
    pub fn new(config: &PostProcessConfig) -> Self {
        Self {
            profanity_filter: if config.filter_profanity {
                Some(ProfanityFilter::new())
            } else {
                None
            },
            disfluency_remover: if config.remove_disfluencies {
                Some(DisfluencyRemover::new())
            } else {
                None
            },
        }
    }

    /// Process a transcript, applying all enabled transformations
    pub fn process(&self, mut transcript: Transcript) -> Transcript {
        // Apply profanity filter first (modifies word values)
        if let Some(filter) = &self.profanity_filter {
            transcript = filter.filter(transcript);
        }

        // Apply disfluency removal (removes elements)
        if let Some(remover) = &self.disfluency_remover {
            transcript = remover.remove(transcript);
        }

        transcript
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_post_processor_no_ops() {
        let config = PostProcessConfig {
            filter_profanity: false,
            remove_disfluencies: false,
        };
        let processor = TranscriptPostProcessor::new(&config);
        assert!(processor.profanity_filter.is_none());
        assert!(processor.disfluency_remover.is_none());
    }

    #[test]
    fn test_post_processor_all_enabled() {
        let config = PostProcessConfig {
            filter_profanity: true,
            remove_disfluencies: true,
        };
        let processor = TranscriptPostProcessor::new(&config);
        assert!(processor.profanity_filter.is_some());
        assert!(processor.disfluency_remover.is_some());
    }
}
