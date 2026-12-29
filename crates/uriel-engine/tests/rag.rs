use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serde_json::json;
use uriel_core::{
    AgentContext, EmbeddingProvider, MemoryKind, MemoryStore, NewMemory, RecallFilters, Result,
    ScoringConfig, UrielError, Visibility,
};
use uriel_engine::{
    MultiQueryRetriever, QueryExpander, RagConfig, RerankDocument, RerankProvider, RerankScore,
};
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

struct PriorityReranker;

#[async_trait]
impl RerankProvider for PriorityReranker {
    fn model_id(&self) -> &str {
        "test/cross-encoder"
    }

    async fn rerank(
        &self,
        _query: &str,
        documents: &[RerankDocument],
        limit: usize,
    ) -> Result<Vec<RerankScore>> {
        Ok(documents
            .iter()
            .enumerate()
            .take(limit)
            .map(|(index, document)| RerankScore {
                index,
                score: if document.content.contains("priority") {
                    0.99
                } else {
                    0.1
                },
            })
            .collect())
    }
}

struct InvalidReranker;

#[async_trait]
impl RerankProvider for InvalidReranker {
    fn model_id(&self) -> &str {
        "test/invalid-reranker"
    }

    async fn rerank(
        &self,
        _query: &str,
        documents: &[RerankDocument],
        _limit: usize,
    ) -> Result<Vec<RerankScore>> {
        Ok(vec![RerankScore {
            index: documents.len(),
            score: f32::NAN,
        }])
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
        RagConfig {
            max_queries: 2,
            max_results: 5,
            fusion_rrf_k: 60.0,
        },
    )
    .unwrap();
    let retriever = retriever.with_query_expander(expander.clone());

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
    assert_eq!(result.items[0].matched_query_indices, [0, 1]);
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
        store.clone(),
        embedder.clone(),
        RagConfig {
            max_queries: 1,
            ..RagConfig::default()
        },
    )
    .unwrap()
    .with_query_expander(expander.clone());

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
    let unexpanded = MultiQueryRetriever::new(store, embedder, RagConfig::default()).unwrap();
    let result = unexpanded
        .retrieve(
            AgentContext::new(uriel_core::AgentId::new()),
            "valid query",
            1,
            RecallFilters::default(),
            ScoringConfig::default(),
        )
        .await
        .unwrap();
    assert_eq!(result.queries, ["valid query"]);
    assert_eq!(result.expansion_model, None);
    assert!(expander.requested_alternatives.lock().unwrap().is_empty());
}

#[tokio::test]
async fn reranker_selects_from_a_larger_fused_candidate_pool() {
    let embedder = Arc::new(DeterministicEmbedder::new(128));
    let store = Arc::new(
        SurrealStore::connect(ConnectConfig::memory(
            embedder.model_id(),
            embedder.dimension(),
        ))
        .await
        .unwrap(),
    );

    let mut priority_id = None;
    for (content, importance) in [
        ("Quasar report: ordinary spectra summary.", 0.9),
        ("Quasar report: priority spectra analysis.", 0.1),
    ] {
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
                importance,
                confidence: 0.9,
                valid_until: None,
                tags: Vec::new(),
                metadata: json!({}),
                embedding: Some(embedding),
            })
            .await
            .unwrap();
        if content.contains("priority") {
            priority_id = Some(memory.id);
        }
    }
    let retriever = MultiQueryRetriever::new(
        store,
        embedder,
        RagConfig {
            max_queries: 1,
            max_results: 2,
            fusion_rrf_k: 60.0,
        },
    )
    .unwrap()
    .with_reranker(Arc::new(PriorityReranker), 2)
    .unwrap();

    let result = retriever
        .retrieve(
            AgentContext::new(uriel_core::AgentId::new()),
            "quasar report",
            1,
            RecallFilters::default(),
            ScoringConfig::default(),
        )
        .await
        .unwrap();

    assert_eq!(result.reranker_model.as_deref(), Some("test/cross-encoder"));
    assert_eq!(result.items.len(), 1);
    assert_eq!(
        result.items[0].item.memory.id,
        priority_id.expect("priority memory was inserted")
    );
    assert_eq!(result.items[0].rerank_score, Some(0.99));
}

#[tokio::test]
async fn reranker_output_is_validated_and_candidate_limit_is_bounded() {
    let embedder = Arc::new(DeterministicEmbedder::new(128));
    let store = Arc::new(
        SurrealStore::connect(ConnectConfig::memory(
            embedder.model_id(),
            embedder.dimension(),
        ))
        .await
        .unwrap(),
    );
    let content = "A sample query has a recorded result.";
    let embedding = embedder
        .embed(&[content.to_owned()])
        .await
        .unwrap()
        .remove(0);
    store
        .upsert_memory(NewMemory {
            kind: MemoryKind::Semantic,
            scope: Visibility::Shared,
            owner: None,
            room: None,
            content: content.into(),
            summary: None,
            importance: 0.5,
            confidence: 0.5,
            valid_until: None,
            tags: Vec::new(),
            metadata: json!({}),
            embedding: Some(embedding),
        })
        .await
        .unwrap();
    let config = RagConfig {
        max_queries: 1,
        max_results: 2,
        fusion_rrf_k: 60.0,
    };

    assert!(
        MultiQueryRetriever::new(store.clone(), embedder.clone(), config.clone(),)
            .unwrap()
            .with_reranker(Arc::new(InvalidReranker), 3)
            .is_err()
    );
    let retriever = MultiQueryRetriever::new(store, embedder, config)
        .unwrap()
        .with_reranker(Arc::new(InvalidReranker), 1)
        .unwrap();
    assert!(matches!(
        retriever
            .retrieve(
                AgentContext::new(uriel_core::AgentId::new()),
                "query",
                1,
                RecallFilters::default(),
                ScoringConfig::default(),
            )
            .await,
        Err(UrielError::Provider { provider, .. }) if provider == "test/invalid-reranker"
    ));
}
