use async_trait::async_trait;
use uriel_core::Result;

/// Generates alternate search formulations without changing the caller's original query.
#[async_trait]
pub trait QueryExpander: Send + Sync {
    fn model_id(&self) -> &str;

    /// Return at most `max_alternatives` query alternatives.
    async fn expand(&self, query: &str, max_alternatives: usize) -> Result<Vec<String>>;
}

/// Text passed to a reranker after scope-filtered retrieval and rank fusion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RerankDocument {
    pub content: String,
    pub summary: Option<String>,
}

/// Score assigned to one candidate by a reranker.
#[derive(Debug, Clone, PartialEq)]
pub struct RerankScore {
    /// Index into the document slice supplied to `RerankProvider::rerank`.
    pub index: usize,
    pub score: f32,
}

/// Optional relevance reranker, commonly backed by a cross-encoder.
#[async_trait]
pub trait RerankProvider: Send + Sync {
    fn model_id(&self) -> &str;

    /// Return scores for up to `limit` candidate documents.
    async fn rerank(
        &self,
        query: &str,
        documents: &[RerankDocument],
        limit: usize,
    ) -> Result<Vec<RerankScore>>;
}
