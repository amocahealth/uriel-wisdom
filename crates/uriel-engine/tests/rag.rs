use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serde_json::json;
use uriel_core::{
    AgentContext, EmbeddingProvider, MemoryKind, MemoryStore, NewMemory, RecallFilters,
    ScoringConfig, Visibility,
};
use uriel_engine::{MultiQueryRetriever, QueryExpander, RagConfig};
use uriel_providers::DeterministicEmbedder;
use uriel_surreal::{ConnectConfig, SurrealStore};

struct TestExpander {
    alternatives: Vec<String>,
    requested_alternatives: Mutex<Vec<usize>>,
}

#[async_trait]
impl QueryExpander for TestExpander {
    fn model_id(&self) -> &str {
        "test/query-expander"
    }

    async fn expand(
        &self,
        _query: &str,
        max_alternatives: usize,
    ) -> uriel_core::Result<Vec<String>> {
        self.requested_alternatives
            .lock()
            .unwrap()
            .push(max_alternatives);
        Ok(self.alternatives.clone())
    }
}

#[tokio::test]
async fn multi_query_retrieval_deduplicates_alternatives_and_tracks_query_coverage() {
    let embedder = Arc::new(DeterministicEmbedder::new(128));
    let store = Arc::new(
        SurrealStore::connect(ConnectConfig::memory(
            embedder.model_id(),
            embedder.dimension(),
        ))
        .await
        .unwrap(),
    );
    let content = "Quasar telescope detects stellar spectra and distant galaxies.";
    let embedding = embedder
        .embed(&[content.to_owned()])
        .await
        .unwrap()
        .remove(0);
    let memory = store
        .upsert_memory(NewMemory {
            kind: MemoryKind::Semantic,
            scope: Visibility::Shared,
            owner: None,
            room: None,
            content: content.into(),
            summary: None,
            importance: 0.8,
            confidence: 0.9,
            valid_until: None,
            tags: vec!["astronomy".into()],
            metadata: json!({}),
            embedding: Some(embedding),
        })
        .await
        .unwrap();
    let expander = Arc::new(TestExpander {
        alternatives: vec![
            "  ".into(),
            "quasar telescope".into(),
            "stellar spectra galaxies".into(),
            "extra ignored query".into(),
        ],
        requested_alternatives: Mutex::new(Vec::new()),
    });
    let retriever = MultiQueryRetriever::new(
        store,
        embedder,
        expander.clone(),
        RagConfig {
            max_queries: 2,
            max_results: 5,
            fusion_rrf_k: 60.0,
        },
    )
    .unwrap();

    let result = retriever
        .retrieve(
            AgentContext::new(uriel_core::AgentId::new()),
            "quasar telescope",
            5,
            RecallFilters::default(),
            ScoringConfig::default(),
        )
        .await
        .unwrap();

    assert_eq!(
        result.queries,
        ["quasar telescope", "stellar spectra galaxies"]
    );
    assert_eq!(*expander.requested_alternatives.lock().unwrap(), [1]);
    assert_eq!(
        result.expansion_model.as_deref(),
        Some("test/query-expander")
    );
    assert_eq!(result.items.len(), 1);
    assert_eq!(result.items[0].item.memory.id, memory.id);
    assert_eq!(result.items[0].matched_query_count, result.queries.len());
    assert!(result.items[0].query_rrf_score > 0.0);
}

#[tokio::test]
async fn multi_query_retriever_can_disable_expansion_and_reject_invalid_inputs() {
    let embedder = Arc::new(DeterministicEmbedder::new(128));
    let store = Arc::new(
        SurrealStore::connect(ConnectConfig::memory(
            embedder.model_id(),
            embedder.dimension(),
        ))
        .await
        .unwrap(),
    );
    let expander = Arc::new(TestExpander {
        alternatives: vec!["should not be called".into()],
        requested_alternatives: Mutex::new(Vec::new()),
    });
    let retriever = MultiQueryRetriever::new(
        store,
        embedder,
        expander.clone(),
        RagConfig {
            max_queries: 1,
            ..RagConfig::default()
        },
    )
    .unwrap();

    assert!(
        retriever
            .retrieve(
                AgentContext::new(uriel_core::AgentId::new()),
                "   ",
                1,
                RecallFilters::default(),
                ScoringConfig::default(),
            )
            .await
            .is_err()
    );
    assert!(
        retriever
            .retrieve(
                AgentContext::new(uriel_core::AgentId::new()),
                "valid query",
                0,
                RecallFilters::default(),
                ScoringConfig::default(),
            )
            .await
            .is_err()
    );
    assert!(expander.requested_alternatives.lock().unwrap().is_empty());
}
