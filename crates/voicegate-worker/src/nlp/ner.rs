//! Named Entity Recognition
//!
//! Uses BERT-base-NER for extracting named entities.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use ndarray::Array2;
use ort::{Environment, Session, SessionBuilder};

use super::tokenizer::TokenizerWrapper;
use voicegate_common::{EntityCounts, EntityType, NamedEntity, NerResult};

/// Maximum sequence length for NER model
const MAX_SEQ_LENGTH: usize = 512;

/// NER label to entity type mapping (BIO scheme)
const LABEL_MAP: &[(&str, Option<EntityType>)] = &[
    ("O", None),
    ("B-PER", Some(EntityType::Person)),
    ("I-PER", Some(EntityType::Person)),
    ("B-ORG", Some(EntityType::Organization)),
    ("I-ORG", Some(EntityType::Organization)),
    ("B-LOC", Some(EntityType::Location)),
    ("I-LOC", Some(EntityType::Location)),
    ("B-MISC", Some(EntityType::Other)),
    ("I-MISC", Some(EntityType::Other)),
];

/// Named Entity Recognition extractor
pub struct NerExtractor {
    session: Session,
    tokenizer: TokenizerWrapper,
    label_map: HashMap<usize, (bool, Option<EntityType>)>, // (is_begin, entity_type)
}

impl NerExtractor {
    /// Create a new NER extractor
    pub fn new(
        environment: &Arc<Environment>,
        model_path: &Path,
        num_threads: usize,
    ) -> anyhow::Result<Self> {
        let model_file = model_path.join("model.onnx");

        if !model_file.exists() {
            return Err(anyhow::anyhow!(
                "NER model not found at {}. Download with: scripts/download-nlp-models.sh",
                model_file.display()
            ));
        }

        let session = SessionBuilder::new(environment)?
            .with_intra_threads(num_threads)?
            .with_model_from_file(&model_file)?;

        let tokenizer = TokenizerWrapper::from_file(model_path, MAX_SEQ_LENGTH)?;

        // Build label map
        let label_map: HashMap<usize, (bool, Option<EntityType>)> = LABEL_MAP
            .iter()
            .enumerate()
            .map(|(idx, (label, entity_type))| {
                let is_begin = label.starts_with("B-");
                (idx, (is_begin, *entity_type))
            })
            .collect();

        Ok(Self {
            session,
            tokenizer,
            label_map,
        })
    }

    /// Extract named entities from text
    pub fn extract(&self, text: &str) -> anyhow::Result<NerResult> {
        // Tokenize
        let encoding = self.tokenizer.encode(text)?;

        // Prepare inputs
        let input_ids =
            Array2::from_shape_vec((1, encoding.input_ids.len()), encoding.input_ids.clone())?;
        let attention_mask =
            Array2::from_shape_vec((1, encoding.attention_mask.len()), encoding.attention_mask)?;

        // Run inference
        let outputs = self.session.run(ort::inputs![
            "input_ids" => input_ids.view(),
            "attention_mask" => attention_mask.view(),
        ]?)?;

        // Get logits and convert to predictions
        let logits = outputs[0].try_extract_tensor::<f32>()?;
        let logits_view = logits.view();

        // Shape: [1, seq_len, num_labels]
        let shape = logits_view.shape();
        let seq_len = shape[1];
        let num_labels = shape[2];

        // Get argmax predictions
        let mut predictions: Vec<usize> = Vec::with_capacity(seq_len);
        for i in 0..seq_len {
            let mut max_idx = 0;
            let mut max_val = f32::NEG_INFINITY;
            for j in 0..num_labels {
                let val = logits_view[[0, i, j]];
                if val > max_val {
                    max_val = val;
                    max_idx = j;
                }
            }
            predictions.push(max_idx);
        }

        // Decode entities from predictions
        let entities = self.decode_entities(text, &predictions)?;

        // Count entities by type
        let mut counts = EntityCounts::default();
        for entity in &entities {
            match entity.entity_type {
                EntityType::Person => counts.person += 1,
                EntityType::Organization => counts.organization += 1,
                EntityType::Location => counts.location += 1,
                EntityType::DateTime => counts.datetime += 1,
                EntityType::Money => counts.money += 1,
                _ => counts.other += 1,
            }
        }

        Ok(NerResult {
            entities,
            entity_counts: counts,
        })
    }

    /// Decode BIO predictions to entities
    fn decode_entities(
        &self,
        text: &str,
        predictions: &[usize],
    ) -> anyhow::Result<Vec<NamedEntity>> {
        let mut entities: Vec<NamedEntity> = Vec::new();
        let mut current_entity: Option<(String, EntityType, usize, usize)> = None;

        // Simple word-level alignment (proper subword alignment would need tokenizer offsets)
        let words: Vec<&str> = text.split_whitespace().collect();
        let mut char_offset = 0;

        for (word_idx, word) in words.iter().enumerate() {
            // Skip if we've run out of predictions
            if word_idx + 1 >= predictions.len() {
                break;
            }

            let pred_idx = predictions[word_idx + 1]; // +1 to skip [CLS] token
            let (is_begin, entity_type) = self.label_map.get(&pred_idx).unwrap_or(&(false, None));

            let word_start = text[char_offset..]
                .find(word)
                .map(|i| i + char_offset)
                .unwrap_or(char_offset);
            let word_end = word_start + word.len();

            match (entity_type, *is_begin) {
                (Some(etype), true) => {
                    // Start of new entity - save current if exists
                    if let Some((entity_text, entity_type, start, end)) = current_entity.take() {
                        entities.push(NamedEntity {
                            text: entity_text,
                            entity_type,
                            score: 0.9, // Simplified confidence
                            ts: None,
                            end_ts: None,
                            char_start: start,
                            char_end: end,
                        });
                    }
                    current_entity = Some((word.to_string(), *etype, word_start, word_end));
                }
                (Some(etype), false) => {
                    // Continuation of entity
                    if let Some((ref mut entity_text, ref mut current_type, _, ref mut end)) =
                        current_entity
                    {
                        if *current_type == *etype {
                            entity_text.push(' ');
                            entity_text.push_str(word);
                            *end = word_end;
                        } else {
                            // Type mismatch - save current and start new
                            entities.push(NamedEntity {
                                text: entity_text.clone(),
                                entity_type: *current_type,
                                score: 0.9,
                                ts: None,
                                end_ts: None,
                                char_start: current_entity.as_ref().unwrap().2,
                                char_end: *end,
                            });
                            current_entity = Some((word.to_string(), *etype, word_start, word_end));
                        }
                    } else {
                        // No current entity, treat as begin
                        current_entity = Some((word.to_string(), *etype, word_start, word_end));
                    }
                }
                (None, _) => {
                    // Outside entity - save current if exists
                    if let Some((entity_text, entity_type, start, end)) = current_entity.take() {
                        entities.push(NamedEntity {
                            text: entity_text,
                            entity_type,
                            score: 0.9,
                            ts: None,
                            end_ts: None,
                            char_start: start,
                            char_end: end,
                        });
                    }
                }
            }

            char_offset = word_end;
        }

        // Don't forget last entity
        if let Some((entity_text, entity_type, start, end)) = current_entity {
            entities.push(NamedEntity {
                text: entity_text,
                entity_type,
                score: 0.9,
                ts: None,
                end_ts: None,
                char_start: start,
                char_end: end,
            });
        }

        Ok(entities)
    }
}
