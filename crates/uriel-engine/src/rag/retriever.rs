//! Internal multi-query retrieval pipeline over the scoped `MemoryStore` interface.

use std::collections::HashMap;
use std::sync::Arc;

use super::{
    QueryExpander, RagConfig, RerankDocument, RerankProvider, RerankScore,
    types::{MultiQueryRecall, QueryFusedItem},
};
use uriel_core::{
    AgentContext, EmbeddingProvider, MemoryStore, NodeRef, RecallFilters, RecallRequest,
    RecalledItem, Result, ScoringConfig, UrielError, fuse_rrf,
};

const MAX_QUERY_CHARS: usize = 4096;

struct RerankerConfig {
    provider: Arc<dyn RerankProvider>,
    candidate_count: usize,
}

/// Opt-in query expansion and rank fusion layered over the existing hybrid recall.
pub struct MultiQueryRetriever {
    store: Arc<dyn MemoryStore>,
    embedder: Arc<dyn EmbeddingProvider>,
    expander: Option<Arc<dyn QueryExpander>>,
    config: RagConfig,
    reranker: Option<RerankerConfig>,
}

impl MultiQueryRetriever {
    pub fn new(
        store: Arc<dyn MemoryStore>,
        embedder: Arc<dyn EmbeddingProvider>,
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
            expander: None,
            config,
            reranker: None,
        })
    }

    /// Add optional query expansion before per-query hybrid recall.
    #[must_use]
    pub fn with_query_expander(mut self, expander: Arc<dyn QueryExpander>) -> Self {
        self.expander = Some(expander);
        self
    }

    /// Add a reranking stage over the fused candidate pool.
    ///
    /// The provider receives only the original query and candidate content and
    /// summaries, not caller context, tags, or private metadata.
    pub fn with_reranker(
        mut self,
        provider: Arc<dyn RerankProvider>,
        candidate_count: usize,
    ) -> Result<Self> {
        if !(1..=self.config.max_results).contains(&candidate_count) {
            return Err(UrielError::Validation(format!(
                "RAG rerank candidate count must be between 1 and {}",
                self.config.max_results
            )));
        }
        self.reranker = Some(RerankerConfig {
            provider,
            candidate_count,
        });
        Ok(self)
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

        let queries = self.build_queries(query).await?;
        let embeddings = self.embed_queries(&queries).await?;
        let recall_limit = self.recall_candidate_limit(limit);
        let mut candidates = self
            .recall_and_fuse(ctx, &queries, embeddings, recall_limit, filters, scoring)
            .await?;
        let expansion_model = self
            .expander
            .as_ref()
            .filter(|_| self.config.max_queries > 1)
            .map(|expander| expander.model_id().to_owned());
        let reranker_model = self.rerank(query, &mut candidates).await?;
        candidates.truncate(limit.min(self.config.max_results));

        Ok(MultiQueryRecall {
            queries,
            expansion_model,
            reranker_model,
            items: candidates,
        })
    }

    async fn build_queries(&self, query: &str) -> Result<Vec<String>> {
        let alternatives = match (&self.expander, self.config.max_queries > 1) {
            (Some(expander), true) => expander.expand(query, self.config.max_queries - 1).await?,
            _ => Vec::new(),
        };
        let queries = unique_queries(query, alternatives, self.config.max_queries);
        if queries
            .iter()
            .skip(1)
            .any(|alternative| alternative.chars().count() > MAX_QUERY_CHARS)
        {
            return Err(UrielError::Provider {
                provider: self.expander.as_ref().map_or_else(
                    || "query-expander".to_owned(),
                    |provider| provider.model_id().to_owned(),
                ),
                message: format!(
                    "query expander returned an alternative longer than {MAX_QUERY_CHARS} characters"
                ),
            });
        }
        Ok(queries)
    }

    async fn embed_queries(&self, queries: &[String]) -> Result<Vec<Vec<f32>>> {
        let embeddings = self.embedder.embed(queries).await?;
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
        Ok(embeddings)
    }

    fn recall_candidate_limit(&self, requested_limit: usize) -> usize {
        let requested_limit = requested_limit.min(self.config.max_results);
        self.reranker.as_ref().map_or(requested_limit, |reranker| {
            requested_limit.max(reranker.candidate_count)
        })
    }

    async fn recall_and_fuse(
        &self,
        ctx: AgentContext,
        queries: &[String],
        embeddings: Vec<Vec<f32>>,
        recall_limit: usize,
        filters: RecallFilters,
        scoring: ScoringConfig,
    ) -> Result<Vec<QueryFusedItem>> {
        let mut ranked_lists = Vec::with_capacity(queries.len());
        let mut items_by_id: HashMap<NodeRef, (RecalledItem, Vec<usize>)> = HashMap::new();
        for (query_index, (query, embedding)) in queries.iter().zip(embeddings).enumerate() {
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
                        let (best_item, matched_query_indices) = entry.get_mut();
                        matched_query_indices.push(query_index);
                        if item.final_score > best_item.final_score {
                            *best_item = item;
                        }
                    }
                    std::collections::hash_map::Entry::Vacant(entry) => {
                        entry.insert((item, vec![query_index]));
                    }
                }
            }
        }

        let fused = fuse_rrf(&ranked_lists, self.config.fusion_rrf_k);
        Ok(fused
            .into_iter()
            .filter_map(|(id, query_rrf_score)| {
                items_by_id
                    .remove(&id)
                    .map(|(item, matched_query_indices)| {
                        let matched_query_count = matched_query_indices.len();
                        QueryFusedItem {
                            item,
                            query_rrf_score,
                            matched_query_count,
                            matched_query_indices,
                            rerank_score: None,
                        }
                    })
            })
            .take(recall_limit)
            .collect())
    }

    async fn rerank(
        &self,
        query: &str,
        candidates: &mut [QueryFusedItem],
    ) -> Result<Option<String>> {
        let Some(reranker) = &self.reranker else {
            return Ok(None);
        };
        if candidates.is_empty() {
            return Ok(None);
        }

        let candidate_count = reranker.candidate_count.min(candidates.len());
        let documents: Vec<RerankDocument> = candidates[..candidate_count]
            .iter()
            .map(|candidate| RerankDocument {
                content: candidate.item.memory.content.clone(),
                summary: candidate.item.memory.summary.clone(),
            })
            .collect();
        let scores = reranker
            .provider
            .rerank(query, &documents, candidate_count)
            .await?;
        validate_rerank_scores(
            reranker.provider.as_ref(),
            &scores,
            documents.len(),
            candidate_count,
        )?;

        for score in &scores {
            candidates[score.index].rerank_score = Some(score.score);
        }
        let mut ranked_scores = scores;
        ranked_scores.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.index.cmp(&b.index))
        });
        let mut ordered = Vec::with_capacity(candidates.len());
        let mut reranked = vec![false; candidates.len()];
        for score in ranked_scores {
            reranked[score.index] = true;
            ordered.push(candidates[score.index].clone());
        }
        ordered.extend(
            candidates
                .iter()
                .zip(reranked)
                .filter(|(_, reranked)| !reranked)
                .map(|(item, _)| item.clone()),
        );
        candidates.clone_from_slice(&ordered);
        Ok(Some(reranker.provider.model_id().to_owned()))
    }
}

fn validate_rerank_scores(
    provider: &dyn RerankProvider,
    scores: &[RerankScore],
    document_count: usize,
    requested_count: usize,
) -> Result<()> {
    let mut seen = std::collections::HashSet::new();
    if scores.is_empty()
        || scores.len() > requested_count
        || scores.iter().any(|score| {
            score.index >= document_count || !score.score.is_finite() || !seen.insert(score.index)
        })
    {
        return Err(UrielError::Provider {
            provider: provider.model_id().to_owned(),
            message: "reranker returned empty, duplicate, out-of-range, or non-finite scores"
                .into(),
        });
    }
    Ok(())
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
