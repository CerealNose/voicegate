//! Disfluency removal for transcripts
//!
//! Removes filler words (um, uh, like, you know, etc.) from transcripts.

use std::collections::HashSet;

use voicegate_common::{Element, ElementType, Monologue, Transcript};

/// Disfluency remover that cleans up filler words from transcripts
pub struct DisfluencyRemover {
    /// Single-word disfluencies
    single_word: HashSet<String>,
    /// Multi-word disfluency patterns (stored as lowercase)
    multi_word: Vec<Vec<String>>,
}

impl DisfluencyRemover {
    /// Create a new disfluency remover with default patterns
    pub fn new() -> Self {
        Self {
            single_word: Self::default_single_word(),
            multi_word: Self::default_multi_word(),
        }
    }

    /// Default single-word filler patterns
    fn default_single_word() -> HashSet<String> {
        [
            "um", "uh", "er", "ah", "hmm", "hm", "mm", "mmm", "mhm", "erm", "eh",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect()
    }

    /// Default multi-word filler patterns
    fn default_multi_word() -> Vec<Vec<String>> {
        [
            vec!["you", "know"],
            vec!["i", "mean"],
            vec!["kind", "of"],
            vec!["sort", "of"],
        ]
        .into_iter()
        .map(|v| v.into_iter().map(|s| s.to_string()).collect())
        .collect()
    }

    /// Check if a value is a single-word disfluency
    fn is_single_disfluency(&self, value: &str) -> bool {
        let cleaned = value
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
            .to_lowercase();
        self.single_word.contains(&cleaned)
    }

    /// Check for multi-word disfluency starting at index, returns number of elements to skip
    fn check_multi_word(&self, elements: &[Element], start_idx: usize) -> Option<usize> {
        for pattern in &self.multi_word {
            if let Some(skip_count) = self.match_pattern(elements, start_idx, pattern) {
                return Some(skip_count);
            }
        }
        None
    }

    /// Try to match a multi-word pattern starting at index
    fn match_pattern(
        &self,
        elements: &[Element],
        start_idx: usize,
        pattern: &[String],
    ) -> Option<usize> {
        let mut pattern_idx = 0;
        let mut element_count = 0;

        for elem in &elements[start_idx..] {
            if pattern_idx >= pattern.len() {
                break;
            }

            if elem.element_type == ElementType::Text {
                let word = elem
                    .value
                    .chars()
                    .filter(|c| c.is_alphanumeric())
                    .collect::<String>()
                    .to_lowercase();

                if word != pattern[pattern_idx] {
                    return None;
                }
                pattern_idx += 1;
            }
            element_count += 1;
        }

        if pattern_idx == pattern.len() {
            Some(element_count)
        } else {
            None
        }
    }

    /// Process a monologue, removing disfluency elements
    fn process_monologue(&self, monologue: Monologue) -> Monologue {
        let elements = monologue.elements;
        let mut result = Vec::new();
        let mut i = 0;

        while i < elements.len() {
            let elem = &elements[i];

            // Check for multi-word disfluency first
            if elem.element_type == ElementType::Text {
                if let Some(skip_count) = self.check_multi_word(&elements, i) {
                    i += skip_count;
                    // Also skip trailing space if present
                    if i < elements.len()
                        && elements[i].element_type == ElementType::Punct
                        && elements[i].value.trim().is_empty()
                    {
                        i += 1;
                    }
                    continue;
                }

                // Check for single-word disfluency
                if self.is_single_disfluency(&elem.value) {
                    i += 1;
                    // Also skip trailing space if present
                    if i < elements.len()
                        && elements[i].element_type == ElementType::Punct
                        && elements[i].value.trim().is_empty()
                    {
                        i += 1;
                    }
                    continue;
                }
            }

            result.push(elements[i].clone());
            i += 1;
        }

        // Clean up leading/trailing spaces and consecutive spaces
        let cleaned = Self::clean_spaces(result);

        Monologue {
            speaker: monologue.speaker,
            elements: cleaned,
        }
    }

    /// Remove consecutive space elements and leading/trailing spaces
    fn clean_spaces(elements: Vec<Element>) -> Vec<Element> {
        if elements.is_empty() {
            return elements;
        }

        let mut result = Vec::new();
        let mut last_was_space = true; // Start as true to skip leading spaces

        for elem in elements {
            let is_space = elem.element_type == ElementType::Punct && elem.value.trim().is_empty();

            if is_space {
                if !last_was_space {
                    result.push(elem);
                    last_was_space = true;
                }
                // Skip consecutive spaces
            } else {
                result.push(elem);
                last_was_space = false;
            }
        }

        // Remove trailing space
        if result.last().is_some_and(|last| {
            last.element_type == ElementType::Punct && last.value.trim().is_empty()
        }) {
            result.pop();
        }

        result
    }

    /// Remove disfluencies from a transcript
    pub fn remove(&self, transcript: Transcript) -> Transcript {
        let monologues = transcript
            .monologues
            .into_iter()
            .map(|m| self.process_monologue(m))
            .collect();

        Transcript {
            monologues,
            detected_language: transcript.detected_language,
            metadata: transcript.metadata,
        }
    }
}

impl Default for DisfluencyRemover {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_single_disfluency() {
        let remover = DisfluencyRemover::new();

        // Basic disfluencies
        assert!(remover.is_single_disfluency("um"));
        assert!(remover.is_single_disfluency("UM")); // case insensitive
        assert!(remover.is_single_disfluency("Uh"));
        assert!(remover.is_single_disfluency("hmm"));
        assert!(remover.is_single_disfluency("er"));

        // Non-disfluencies
        assert!(!remover.is_single_disfluency("hello"));
        assert!(!remover.is_single_disfluency("the"));
        assert!(!remover.is_single_disfluency("umbrella")); // contains "um" but not a disfluency
    }

    #[test]
    fn test_remove_single_disfluency() {
        let remover = DisfluencyRemover::new();

        let mut monologue = Monologue::new(0);
        monologue.add_word("Hello", 0.0, 0.3, 0.95);
        monologue.add_punctuation(" ");
        monologue.add_word("um", 0.3, 0.5, 0.90);
        monologue.add_punctuation(" ");
        monologue.add_word("world", 0.5, 0.8, 0.95);
        monologue.add_punctuation(".");

        let transcript = Transcript {
            monologues: vec![monologue],
            detected_language: None,
            metadata: None,
        };

        let cleaned = remover.remove(transcript);

        assert_eq!(cleaned.monologues.len(), 1);
        let elements = &cleaned.monologues[0].elements;

        // Should have: "Hello" " " "world" "."
        let text_elements: Vec<&str> = elements
            .iter()
            .filter(|e| e.element_type == ElementType::Text)
            .map(|e| e.value.as_str())
            .collect();
        assert_eq!(text_elements, vec!["Hello", "world"]);
    }

    #[test]
    fn test_remove_multi_word_disfluency() {
        let remover = DisfluencyRemover::new();

        let mut monologue = Monologue::new(0);
        monologue.add_word("So", 0.0, 0.2, 0.95);
        monologue.add_punctuation(" ");
        monologue.add_word("you", 0.2, 0.4, 0.95);
        monologue.add_punctuation(" ");
        monologue.add_word("know", 0.4, 0.6, 0.95);
        monologue.add_punctuation(" ");
        monologue.add_word("it", 0.6, 0.8, 0.95);
        monologue.add_punctuation(" ");
        monologue.add_word("works", 0.8, 1.0, 0.95);
        monologue.add_punctuation(".");

        let transcript = Transcript {
            monologues: vec![monologue],
            detected_language: None,
            metadata: None,
        };

        let cleaned = remover.remove(transcript);

        let text_elements: Vec<&str> = cleaned.monologues[0]
            .elements
            .iter()
            .filter(|e| e.element_type == ElementType::Text)
            .map(|e| e.value.as_str())
            .collect();

        // "you know" should be removed
        assert_eq!(text_elements, vec!["So", "it", "works"]);
    }

    #[test]
    fn test_clean_consecutive_spaces() {
        let elements = vec![
            Element {
                element_type: ElementType::Punct,
                value: " ".to_string(),
                ts: None,
                end_ts: None,
                confidence: None,
            },
            Element {
                element_type: ElementType::Punct,
                value: " ".to_string(),
                ts: None,
                end_ts: None,
                confidence: None,
            },
            Element {
                element_type: ElementType::Text,
                value: "hello".to_string(),
                ts: Some(0.0),
                end_ts: Some(0.5),
                confidence: Some(0.95),
            },
        ];

        let cleaned = DisfluencyRemover::clean_spaces(elements);

        // Leading spaces should be removed
        assert_eq!(cleaned.len(), 1);
        assert_eq!(cleaned[0].value, "hello");
    }

    #[test]
    fn test_preserves_regular_words() {
        let remover = DisfluencyRemover::new();

        let mut monologue = Monologue::new(0);
        monologue.add_word("The", 0.0, 0.2, 0.95);
        monologue.add_punctuation(" ");
        monologue.add_word("quick", 0.2, 0.4, 0.95);
        monologue.add_punctuation(" ");
        monologue.add_word("brown", 0.4, 0.6, 0.95);
        monologue.add_punctuation(" ");
        monologue.add_word("fox", 0.6, 0.8, 0.95);
        monologue.add_punctuation(".");

        let transcript = Transcript {
            monologues: vec![monologue],
            detected_language: None,
            metadata: None,
        };

        let cleaned = remover.remove(transcript);

        let text_elements: Vec<&str> = cleaned.monologues[0]
            .elements
            .iter()
            .filter(|e| e.element_type == ElementType::Text)
            .map(|e| e.value.as_str())
            .collect();

        // All words should be preserved
        assert_eq!(text_elements, vec!["The", "quick", "brown", "fox"]);
    }

    #[test]
    fn test_preserves_detected_language() {
        let remover = DisfluencyRemover::new();

        let mut monologue = Monologue::new(0);
        monologue.add_word("um", 0.0, 0.3, 0.95);
        monologue.add_punctuation(" ");
        monologue.add_word("hello", 0.3, 0.6, 0.95);

        let transcript = Transcript {
            monologues: vec![monologue],
            detected_language: Some("en".to_string()),
            metadata: None,
        };

        let cleaned = remover.remove(transcript);
        assert_eq!(cleaned.detected_language, Some("en".to_string()));
    }

    #[test]
    fn test_multiple_disfluencies() {
        let remover = DisfluencyRemover::new();

        let mut monologue = Monologue::new(0);
        monologue.add_word("um", 0.0, 0.2, 0.90);
        monologue.add_punctuation(" ");
        monologue.add_word("I", 0.2, 0.3, 0.95);
        monologue.add_punctuation(" ");
        monologue.add_word("uh", 0.3, 0.5, 0.90);
        monologue.add_punctuation(" ");
        monologue.add_word("think", 0.5, 0.8, 0.95);
        monologue.add_punctuation(" ");
        monologue.add_word("hmm", 0.8, 1.0, 0.90);
        monologue.add_punctuation(" ");
        monologue.add_word("yes", 1.0, 1.2, 0.95);
        monologue.add_punctuation(".");

        let transcript = Transcript {
            monologues: vec![monologue],
            detected_language: None,
            metadata: None,
        };

        let cleaned = remover.remove(transcript);

        let text_elements: Vec<&str> = cleaned.monologues[0]
            .elements
            .iter()
            .filter(|e| e.element_type == ElementType::Text)
            .map(|e| e.value.as_str())
            .collect();

        assert_eq!(text_elements, vec!["I", "think", "yes"]);
    }
}
