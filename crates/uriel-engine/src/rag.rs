//! Multi-query hybrid retrieval over the scoped `MemoryStore` interface.

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use uriel_core::{
    AgentContext, EmbeddingProvider, MemoryStore, NodeRef, RecallFilters, RecallRequest,
    RecalledItem, Result, ScoringConfig, UrielError, fuse_rrf,
};

const MAX_QUERY_CHARS: usize = 4096;

/// Generates alternate search formulations without changing the caller's original query.
#[async_trait]
pub trait QueryExpander: Send + Sync {
    fn model_id(&self) -> &str;

    /// Return at most `max_alternatives` semantically distinct query alternatives.
    async fn expand(&self, query: &str, max_alternatives: usize) -> Result<Vec<String>>;
}

/// Limits and rank-fusion settings for multi-query recall.
#[derive(Debug, Clone, PartialEq)]
pub struct RagConfig {
    /// Maximum number of retrieval queries, including the original query.
    pub max_queries: usize,
    /// Maximum number of memories returned, regardless of the requested limit.
    pub max_results: usize,
    /// RRF constant for combining the per-query hybrid rankings.
    pub fusion_rrf_k: f32,
}

impl Default for RagConfig {
    fn default() -> Self {
        Self {
            max_queries: 4,
            max_results: 20,
            fusion_rrf_k: 60.0,
        }
    }
}

/// One memory ranked across multiple expanded query formulations.
#[derive(Debug, Clone)]
pub struct QueryFusedItem {
    pub item: RecalledItem,
    /// Outer RRF score from the per-query hybrid recall rankings.
    pub query_rrf_score: f32,
    /// Number of query formulations whose recall results included this memory.
    pub matched_query_count: usize,
}

/// Multi-query retrieval results and their search provenance.
#[derive(Debug, Clone)]
pub struct MultiQueryRecall {
    /// Original query followed by unique, non-empty alternatives.
    pub queries: Vec<String>,
    /// Expander identifier, or `None` when expansion was not requested.
    pub expansion_model: Option<String>,
    pub items: Vec<QueryFusedItem>,
}

/// Opt-in query expansion and rank fusion layered over the existing hybrid recall.
pub struct MultiQueryRetriever {
    store: Arc<dyn MemoryStore>,
    embedder: Arc<dyn EmbeddingProvider>,
    expander: Arc<dyn QueryExpander>,
    config: RagConfig,
}

impl MultiQueryRetriever {
    pub fn new(
        store: Arc<dyn MemoryStore>,
        embedder: Arc<dyn EmbeddingProvider>,
        expander: Arc<dyn QueryExpander>,
        config: RagConfig,
    ) -> Result<Self> {
        if !(1..=16).contains(&config.max_queries)
            || !(1..=1000).contains(&config.max_results)
            || !config.fusion_rrf_k.is_finite()
            || config.fusion_rrf_k <= 0.0
        {
            return Err(UrielError::Validation(
                "RAG limits must be within range and fusion RRF k must be finite and positive"
                    .into(),
            ));
        }
        Ok(Self {
            store,
            embedder,
            expander,
            config,
        })
    }

    /// Retrieve memories through the original query and bounded expansion alternatives.
    ///
    /// Each query is embedded and passed independently to `MemoryStore::recall`,
    /// which retains its scope/validity filters, BM25/vector fusion, and reranking.
    /// The resulting per-query rankings are fused with a second RRF pass.
    pub async fn retrieve(
        &self,
        ctx: AgentContext,
        query: &str,
        limit: usize,
        filters: RecallFilters,
        scoring: ScoringConfig,
    ) -> Result<MultiQueryRecall> {
        let query = query.trim();
        if query.is_empty() {
            return Err(UrielError::Validation("RAG query cannot be empty".into()));
        }
        if query.chars().count() > MAX_QUERY_CHARS {
            return Err(UrielError::Validation(format!(
                "RAG query cannot exceed {MAX_QUERY_CHARS} characters"
            )));
        }
        if limit == 0 {
            return Err(UrielError::Validation(
                "RAG result limit must be greater than zero".into(),
            ));
        }

        let expansion_model =
            (self.config.max_queries > 1).then(|| self.expander.model_id().to_owned());
        let alternatives = if self.config.max_queries > 1 {
            self.expander
                .expand(query, self.config.max_queries - 1)
                .await?
        } else {
            Vec::new()
        };
        let queries = unique_queries(query, alternatives, self.config.max_queries);
        if queries
            .iter()
            .skip(1)
            .any(|alternative| alternative.chars().count() > MAX_QUERY_CHARS)
        {
            return Err(UrielError::Provider {
                provider: self.expander.model_id().to_owned(),
                message: format!(
                    "query expander returned an alternative longer than {MAX_QUERY_CHARS} characters"
                ),
            });
        }
        let owned_queries: Vec<String> = queries.clone();
        let embeddings = self.embedder.embed(&owned_queries).await?;
        if embeddings.len() != queries.len() {
            return Err(UrielError::Provider {
                provider: self.embedder.model_id().to_owned(),
                message: format!(
                    "embedding provider returned {} vectors for {} RAG queries",
                    embeddings.len(),
                    queries.len()
                ),
            });
        }
        if embeddings.iter().any(|embedding| {
            embedding.len() != self.embedder.dimension()
                || embedding.iter().any(|value| !value.is_finite())
        }) {
            return Err(UrielError::Provider {
                provider: self.embedder.model_id().to_owned(),
                message: "embedding provider returned a vector with an unexpected dimension or non-finite values".into(),
            });
        }

        let recall_limit = limit.min(self.config.max_results);
        let mut ranked_lists = Vec::with_capacity(queries.len());
        let mut items_by_id: HashMap<NodeRef, (RecalledItem, usize)> = HashMap::new();
        for (query, embedding) in queries.iter().zip(embeddings) {
            let results = self
                .store
                .recall(RecallRequest {
                    ctx: ctx.clone(),
                    query_text: query.clone(),
                    query_embedding: Some(embedding),
                    limit: recall_limit,
                    filters: filters.clone(),
                    scoring: scoring.clone(),
                })
                .await?;

            ranked_lists.push(
                results
                    .iter()
                    .map(|item| NodeRef::Memory(item.memory.id.clone()))
                    .collect(),
            );
            for item in results {
                let id = NodeRef::Memory(item.memory.id.clone());
                match items_by_id.entry(id) {
                    std::collections::hash_map::Entry::Occupied(mut entry) => {
                        let (best_item, match_count) = entry.get_mut();
                        *match_count += 1;
                        if item.final_score > best_item.final_score {
                            *best_item = item;
                        }
                    }
                    std::collections::hash_map::Entry::Vacant(entry) => {
                        entry.insert((item, 1));
                    }
                }
            }
        }

        let fused = fuse_rrf(&ranked_lists, self.config.fusion_rrf_k);
        let items = fused
            .into_iter()
            .filter_map(|(id, query_rrf_score)| {
                items_by_id
                    .remove(&id)
                    .map(|(item, matched_query_count)| QueryFusedItem {
                        item,
                        query_rrf_score,
                        matched_query_count,
                    })
            })
            .take(recall_limit)
            .collect();

        Ok(MultiQueryRecall {
            queries,
            expansion_model,
            items,
        })
    }
}

fn unique_queries(original: &str, alternatives: Vec<String>, max_queries: usize) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    seen.insert(original.to_lowercase());
    let mut queries = vec![original.to_owned()];
    for alternative in alternatives {
        let alternative = alternative.trim();
        let normalized = alternative.to_lowercase();
        if alternative.is_empty() || !seen.insert(normalized) {
            continue;
        }
        queries.push(alternative.to_owned());
        if queries.len() == max_queries {
            break;
        }
    }
    queries
}
