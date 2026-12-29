use serde::{Deserialize, Serialize};
use uriel_core::RecalledItem;

/// Limits and rank-fusion settings for multi-query recall.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryFusedItem {
    pub item: RecalledItem,
    /// Outer RRF score from the per-query hybrid recall rankings.
    pub query_rrf_score: f32,
    /// Number of query formulations whose recall results included this memory.
    pub matched_query_count: usize,
    /// Indices into `MultiQueryRecall::queries` that retrieved this memory.
    pub matched_query_indices: Vec<usize>,
    /// Optional relevance score from the configured reranker.
    pub rerank_score: Option<f32>,
}

/// Multi-query retrieval results and their search provenance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiQueryRecall {
    /// Original query followed by unique, non-empty alternatives.
    pub queries: Vec<String>,
    /// Expander identifier, or `None` when expansion was not requested.
    pub expansion_model: Option<String>,
    /// Reranker identifier, or `None` when reranking was not configured or invoked.
    pub reranker_model: Option<String>,
    pub items: Vec<QueryFusedItem>,
}
