//! Zero-download, zero-key local fallback providers for CI, tests, and offline mode.

use std::collections::HashSet;

use async_trait::async_trait;
use uriel_core::{
    CompletionRequest, CompletionResponse, ConflictAssessment, DecisionProvider, EmbeddingProvider,
    LlmProvider, MemoryCandidate, MemoryKind, MessageKind, MessageRecord, NodeRef, Result,
    UrielError,
};

/// Default vector dimension aligned with `mixedbread-ai/mxbai-embed-large-v1` (1024-dim).
pub const DEFAULT_LOCAL_DIM: usize = 1024;

/// Deterministic Blake3 feature-hashing embedder preserving lexical & subword overlap.
#[derive(Debug, Clone)]
pub struct DeterministicEmbedder {
    dim: usize,
    model_id: String,
}

impl Default for DeterministicEmbedder {
    fn default() -> Self {
        Self::new(DEFAULT_LOCAL_DIM)
    }
}

impl DeterministicEmbedder {
    pub const MODEL_ID: &'static str = "uriel/deterministic-hash-v1";

    #[must_use]
    pub fn new(dim: usize) -> Self {
        Self {
            dim: dim.max(16),
            model_id: Self::MODEL_ID.to_owned(),
        }
    }

    fn embed_one(&self, text: &str) -> Vec<f32> {
        let mut vec = vec![0.0f32; self.dim];
        let tokens: Vec<String> = text
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|t| !t.is_empty())
            .map(ToOwned::to_owned)
            .collect();

        // Word unigrams (weight 2.0)
        for token in &tokens {
            Self::accumulate(&mut vec, "w:", token, 2.0);

            // Character trigrams (weight 0.5) for morphology & identifier similarity
            let chars: Vec<char> = token.chars().collect();
            if chars.len() >= 3 {
                for window in chars.windows(3) {
                    let gram: String = window.iter().collect();
                    Self::accumulate(&mut vec, "c:", &gram, 0.5);
                }
            }
        }

        // Word bigrams (weight 1.25)
        for pair in tokens.windows(2) {
            let bigram = format!("{}_{}", pair[0], pair[1]);
            Self::accumulate(&mut vec, "b:", &bigram, 1.25);
        }

        // L2-normalize so cosine distance is well-defined
        let norm = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
        if norm > f32::EPSILON {
            for v in &mut vec {
                *v /= norm;
            }
        }
        vec
    }

    fn accumulate(vec: &mut [f32], prefix: &str, feature: &str, weight: f32) {
        let mut hasher = blake3::Hasher::new();
        hasher.update(prefix.as_bytes());
        hasher.update(feature.as_bytes());
        let hash = hasher.finalize();
        let bytes = hash.as_bytes();
        let idx = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize % vec.len();
        let sign = if bytes[4] & 1 == 0 { 1.0 } else { -1.0 };
        vec[idx] += sign * weight;
    }
}

#[async_trait]
impl EmbeddingProvider for DeterministicEmbedder {
    fn model_id(&self) -> &str {
        &self.model_id
    }

    fn dimension(&self) -> usize {
        self.dim
    }

    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        Ok(texts.iter().map(|t| self.embed_one(t)).collect())
    }
}

/// Offline extractive reasoner used when no remote LLM is configured.
#[derive(Debug, Default, Clone)]
pub struct RuleBasedReasoner;

impl RuleBasedReasoner {
    pub const MODEL_ID: &'static str = "uriel/rule-based-v1";
}

#[async_trait]
impl LlmProvider for RuleBasedReasoner {
    fn model_id(&self) -> &str {
        Self::MODEL_ID
    }

    async fn complete(&self, req: CompletionRequest) -> Result<CompletionResponse> {
        if req.prompt.trim().is_empty() {
            return Err(UrielError::Validation("prompt cannot be empty".into()));
        }
        let preview: String = req.prompt.chars().take(160).collect();
        Ok(CompletionResponse {
            text: format!("[offline-rule-based] {preview}"),
            model: Self::MODEL_ID.to_owned(),
        })
    }

    async fn extract_memories(&self, transcript: &[MessageRecord]) -> Result<Vec<MemoryCandidate>> {
        let mut candidates = Vec::new();
        for msg in transcript {
            let has_tag = msg.tags.iter().any(|t| {
                matches!(
                    t.to_lowercase().as_str(),
                    "remember" | "fact" | "lesson" | "decision"
                )
            });
            let is_synthesis = matches!(
                msg.kind,
                MessageKind::Synthesis | MessageKind::DecisionNotice
            );

            if is_synthesis || (has_tag && msg.confidence >= 0.5) {
                let kind = if msg.tags.iter().any(|t| t.eq_ignore_ascii_case("lesson")) {
                    MemoryKind::Procedural
                } else if matches!(msg.kind, MessageKind::DecisionNotice) {
                    MemoryKind::Decision
                } else {
                    MemoryKind::Semantic
                };

                candidates.push(MemoryCandidate {
                    kind,
                    content: msg.content.clone(),
                    summary: None,
                    importance: if is_synthesis { 0.8 } else { 0.65 },
                    confidence: msg.confidence,
                    tags: msg.tags.clone(),
                    sources: vec![NodeRef::Message(msg.id.clone())],
                });
            }
        }
        Ok(candidates)
    }
}

/// Offline lexical/negation conflict heuristic.
#[derive(Debug, Default, Clone)]
pub struct HeuristicDecisionProvider;

const NEGATION_MARKERS: &[&str] = &[
    "not", "never", "no", "cannot", "cant", "don't", "dont", "avoid", "reject", "false",
];

fn content_words(text: &str) -> HashSet<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|w| w.len() >= 3)
        .map(ToOwned::to_owned)
        .collect()
}

#[async_trait]
impl DecisionProvider for HeuristicDecisionProvider {
    async fn check_conflict(&self, a: &str, b: &str) -> Result<ConflictAssessment> {
        let wa = content_words(a);
        let wb = content_words(b);
        if wa.is_empty() || wb.is_empty() {
            return Ok(ConflictAssessment {
                contradicts: false,
                probability: 0.0,
                rationale: None,
            });
        }

        let shared = wa.intersection(&wb).count() as f32;
        let union = wa.union(&wb).count() as f32;
        let jaccard = shared / union;

        let neg_a = wa.iter().any(|w| NEGATION_MARKERS.contains(&w.as_str()));
        let neg_b = wb.iter().any(|w| NEGATION_MARKERS.contains(&w.as_str()));
        let polarity_flip = neg_a != neg_b;

        let probability = if polarity_flip && jaccard >= 0.3 {
            (0.5 + jaccard * 0.5).clamp(0.0, 0.95)
        } else {
            0.05
        };

        Ok(ConflictAssessment {
            contradicts: probability >= 0.55,
            probability,
            rationale: polarity_flip
                .then(|| "polarity mismatch across overlapping terms (heuristic)".to_owned()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cosine(a: &[f32], b: &[f32]) -> f32 {
        a.iter().zip(b).map(|(x, y)| x * y).sum()
    }

    #[tokio::test]
    async fn deterministic_embedder_is_normalized_and_stable() {
        let emb = DeterministicEmbedder::default();
        assert_eq!(emb.dimension(), 1024);

        let inputs = vec![
            "surrealdb graph vector hybrid recall".to_owned(),
            "surrealdb vector hybrid search".to_owned(),
            "bananas pineapple mango smoothie".to_owned(),
        ];
        let v = emb.embed(&inputs).await.unwrap();
        let v_again = emb.embed(&inputs[..1]).await.unwrap();

        assert_eq!(v[0], v_again[0]);
        let norm: f32 = v[0].iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-5);
        assert!(cosine(&v[0], &v[1]) > cosine(&v[0], &v[2]));
    }

    #[tokio::test]
    async fn heuristic_detects_negation_conflict() {
        let dp = HeuristicDecisionProvider;
        let hit = dp
            .check_conflict(
                "we should use surrealdb rocksdb engine",
                "we should not use surrealdb rocksdb engine",
            )
            .await
            .unwrap();
        assert!(hit.contradicts);

        let miss = dp
            .check_conflict("use rust nightly edition 2024", "enable hnsw cosine index")
            .await
            .unwrap();
        assert!(!miss.contradicts);
    }
}
