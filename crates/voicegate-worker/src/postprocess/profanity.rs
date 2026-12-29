//! Profanity filtering for transcripts
//!
//! Replaces profane words with censored versions (e.g., "f***").

use std::collections::HashSet;

use voicegate_common::{Element, ElementType, Monologue, Transcript};

/// Profanity filter that censors inappropriate words in transcripts
pub struct ProfanityFilter {
    profane_words: HashSet<String>,
}

impl ProfanityFilter {
    /// Create a new profanity filter with the default word list
    pub fn new() -> Self {
        Self {
            profane_words: Self::default_word_list(),
        }
    }

    /// Default list of profane words to filter
    fn default_word_list() -> HashSet<String> {
        [
            // Common profanity (English)
            "fuck",
            "fucking",
            "fucked",
            "fucker",
            "fuckers",
            "fucks",
            "motherfucker",
            "motherfucking",
            "shit",
            "shitting",
            "shitty",
            "bullshit",
            "ass",
            "asshole",
            "assholes",
            "bitch",
            "bitches",
            "bitchy",
            "bastard",
            "bastards",
            "damn",
            "dammit",
            "goddamn",
            "goddammit",
            "crap",
            "crappy",
            "dick",
            "dicks",
            "dickhead",
            "cock",
            "cocks",
            "cocksucker",
            "piss",
            "pissed",
            "pissing",
            "cunt",
            "cunts",
            "whore",
            "whores",
            "slut",
            "sluts",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect()
    }

    /// Check if a word is profane (case-insensitive)
    fn is_profane(&self, word: &str) -> bool {
        // Strip surrounding punctuation and check
        let cleaned: String = word
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
            .to_lowercase();
        self.profane_words.contains(&cleaned)
    }

    /// Censor a profane word (keep first letter, replace rest with asterisks)
    fn censor_word(&self, word: &str) -> String {
        let chars: Vec<char> = word.chars().collect();
        if chars.is_empty() {
            return String::new();
        }
        if chars.len() == 1 {
            return "*".to_string();
        }

        // Keep first character, replace alphanumeric chars with asterisks
        let mut result = String::new();
        let mut first_alpha = true;

        for c in chars {
            if c.is_alphanumeric() {
                if first_alpha {
                    result.push(c);
                    first_alpha = false;
                } else {
                    result.push('*');
                }
            } else {
                // Preserve non-alphanumeric characters (punctuation, etc.)
                result.push(c);
            }
        }

        result
    }

    /// Process a single element, censoring profane words
    fn process_element(&self, element: Element) -> Element {
        if element.element_type != ElementType::Text {
            return element;
        }

        // Split value into words, process each, rejoin
        let words: Vec<&str> = element.value.split(' ').collect();
        let processed_words: Vec<String> = words
            .iter()
            .map(|word| {
                if self.is_profane(word) {
                    self.censor_word(word)
                } else {
                    word.to_string()
                }
            })
            .collect();

        Element {
            element_type: element.element_type,
            value: processed_words.join(" "),
            ts: element.ts,
            end_ts: element.end_ts,
            confidence: element.confidence,
        }
    }

    /// Filter profanity from a transcript
    pub fn filter(&self, transcript: Transcript) -> Transcript {
        let monologues = transcript
            .monologues
            .into_iter()
            .map(|monologue| Monologue {
                speaker: monologue.speaker,
                elements: monologue
                    .elements
                    .into_iter()
                    .map(|e| self.process_element(e))
                    .collect(),
            })
            .collect();

        Transcript {
            monologues,
            detected_language: transcript.detected_language,
            metadata: transcript.metadata,
        }
    }
}

impl Default for ProfanityFilter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_profane() {
        let filter = ProfanityFilter::new();

        // Basic profanity detection
        assert!(filter.is_profane("fuck"));
        assert!(filter.is_profane("FUCK")); // case insensitive
        assert!(filter.is_profane("Fucking"));
        assert!(filter.is_profane("shit!"));
        assert!(filter.is_profane("shit."));

        // Non-profane words
        assert!(!filter.is_profane("hello"));
        assert!(!filter.is_profane("duck"));
        assert!(!filter.is_profane("ship"));
    }

    #[test]
    fn test_censor_word() {
        let filter = ProfanityFilter::new();

        assert_eq!(filter.censor_word("fuck"), "f***");
        assert_eq!(filter.censor_word("shit"), "s***");
        assert_eq!(filter.censor_word("FUCK"), "F***");
        assert_eq!(filter.censor_word("a"), "*");
        assert_eq!(filter.censor_word(""), "");

        // Preserve punctuation
        assert_eq!(filter.censor_word("fuck!"), "f***!");
        assert_eq!(filter.censor_word("shit?"), "s***?");
    }

    #[test]
    fn test_process_element_text() {
        let filter = ProfanityFilter::new();

        let element = Element {
            element_type: ElementType::Text,
            value: "fuck".to_string(),
            ts: Some(0.0),
            end_ts: Some(0.5),
            confidence: Some(0.95),
        };

        let processed = filter.process_element(element);
        assert_eq!(processed.value, "f***");
        assert_eq!(processed.ts, Some(0.0));
        assert_eq!(processed.end_ts, Some(0.5));
        assert_eq!(processed.confidence, Some(0.95));
    }

    #[test]
    fn test_process_element_punct_unchanged() {
        let filter = ProfanityFilter::new();

        let element = Element {
            element_type: ElementType::Punct,
            value: ".".to_string(),
            ts: None,
            end_ts: None,
            confidence: None,
        };

        let processed = filter.process_element(element.clone());
        assert_eq!(processed.value, ".");
    }

    #[test]
    fn test_filter_transcript() {
        let filter = ProfanityFilter::new();

        let mut monologue = Monologue::new(0);
        monologue.add_word("What", 0.0, 0.3, 0.95);
        monologue.add_punctuation(" ");
        monologue.add_word("the", 0.3, 0.5, 0.95);
        monologue.add_punctuation(" ");
        monologue.add_word("fuck", 0.5, 0.8, 0.90);
        monologue.add_punctuation("!");

        let transcript = Transcript {
            monologues: vec![monologue],
            detected_language: Some("en".to_string()),
            metadata: None,
        };

        let filtered = filter.filter(transcript);

        assert_eq!(filtered.monologues.len(), 1);
        let elements = &filtered.monologues[0].elements;
        assert_eq!(elements[0].value, "What");
        assert_eq!(elements[2].value, "the");
        assert_eq!(elements[4].value, "f***");
        assert_eq!(filtered.detected_language, Some("en".to_string()));
    }

    #[test]
    fn test_filter_preserves_timestamps() {
        let filter = ProfanityFilter::new();

        let element = Element {
            element_type: ElementType::Text,
            value: "shit".to_string(),
            ts: Some(1.5),
            end_ts: Some(2.0),
            confidence: Some(0.88),
        };

        let processed = filter.process_element(element);

        assert_eq!(processed.value, "s***");
        assert_eq!(processed.ts, Some(1.5));
        assert_eq!(processed.end_ts, Some(2.0));
        assert_eq!(processed.confidence, Some(0.88));
    }
}
