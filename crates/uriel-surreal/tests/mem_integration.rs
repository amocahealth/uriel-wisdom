//! Integration tests against real embedded SurrealDB 4.x (`mem://`).

use serde_json::json;
use uriel_core::{
    AgentContext, ConsensusPolicy, DecisionOutcome, DecisionStatus, EmbeddingProvider, MemoryKind,
    MemoryStore, MessageKind, NewAgent, NewDecision, NewMemory, NewMessage, NewRelation, NewRoom,
    NewThought, NewVote, NodeRef, ParticipantRole, RecallFilters, RecallRequest, RelationKind,
    RoomPhase, ScoringConfig, ThoughtKind, TurnPolicy, UrielError, Visibility, VoteStance,
};
use uriel_providers::DeterministicEmbedder;
use uriel_surreal::{ConnectConfig, SurrealStore};

async fn open_mem() -> (SurrealStore, DeterministicEmbedder) {
    let emb = DeterministicEmbedder::default();
    let cfg = ConnectConfig::memory(emb.model_id(), emb.dimension());
    let store = SurrealStore::connect(cfg).await.expect("connect mem://");
    (store, emb)
}

#[tokio::test]
async fn end_to_end_thinking_discussion_recall_and_isolation() {
    let (store, emb) = open_mem().await;

    // Register two agents
    let planner = store
        .register_agent(NewAgent {
            id: None,
            name: "planner".into(),
            role: "architect".into(),
            capabilities: vec!["planning".into()],
            model_meta: json!({ "provider": "local" }),
        })
        .await
        .unwrap();
    let critic = store
        .register_agent(NewAgent {
            id: None,
            name: "critic".into(),
            role: "reviewer".into(),
            capabilities: vec!["critique".into()],
            model_meta: json!({ "provider": "local" }),
        })
        .await
        .unwrap();

    // Create room and join critic
    let room = store
        .create_room(NewRoom {
            title: "Vector Index Selection".into(),
            goal: "Choose SurrealDB 4.x index configuration".into(),
            visibility: Visibility::Room,
            turn_policy: TurnPolicy::PhaseGated,
            consensus_policy: ConsensusPolicy::default(),
            moderator: Some(planner.id.clone()),
            created_by: planner.id.clone(),
        })
        .await
        .unwrap();
    store
        .join_room(&room.id, &critic.id, ParticipantRole::Critic)
        .await
        .unwrap();

    // Private thought + promotion
    let thought_text = "Use HNSW cosine index with 1024 dimensions for mxbai-embed-large-v1.";
    let thought_vec = emb
        .embed(&[thought_text.to_owned()])
        .await
        .unwrap()
        .pop()
        .unwrap();
    let thought = store
        .record_thought(NewThought {
            author: planner.id.clone(),
            room: Some(room.id.clone()),
            kind: ThoughtKind::Hypothesis,
            visibility: Visibility::Private,
            content: thought_text.into(),
            parent: None,
            confidence: 0.8,
            tags: vec!["hnsw".into()],
            embedding: Some(thought_vec),
        })
        .await
        .unwrap();

    let promoted = store
        .promote_thought(&thought.id, &room.id, MessageKind::Proposal)
        .await
        .unwrap();
    assert_eq!(promoted.seq, 1);

    let rebuttal = store
        .post_message(NewMessage {
            room: room.id.clone(),
            author: critic.id.clone(),
            round: 0,
            kind: MessageKind::Rebuttal,
            content: "Check CPU latency on Ryzen 5 7530U with EF=128.".into(),
            thread_root: Some(promoted.id.clone()),
            confidence: 0.75,
            tags: vec!["benchmark".into()],
            embedding: None,
            idempotency_key: None,
        })
        .await
        .unwrap();
    assert_eq!(rebuttal.seq, 2);

    // Epistemic edge
    store
        .add_relation(NewRelation {
            relation: RelationKind::Refines,
            from: NodeRef::Message(rebuttal.id.clone()),
            to: NodeRef::Message(promoted.id.clone()),
            author: Some(critic.id.clone()),
            weight: None,
            severity: None,
            rationale: Some("Need latency budget verification".into()),
            transform: None,
        })
        .await
        .unwrap();

    // Phase transitions + optimistic conflict
    let room = store
        .transition_phase(&room.id, RoomPhase::Open, RoomPhase::Divergent)
        .await
        .unwrap();
    assert_eq!(room.phase, RoomPhase::Divergent);
    let conflict = store
        .transition_phase(&room.id, RoomPhase::Open, RoomPhase::Divergent)
        .await;
    assert!(matches!(conflict, Err(UrielError::Conflict(_))));

    // Decision + vote + resolve
    let decision = store
        .propose_decision(NewDecision {
            room: room.id.clone(),
            title: "Adopt HNSW 1024-dim cosine".into(),
            summary: "Use mxbai-embed-large-v1 locally at 1024-dim with HNSW cosine.".into(),
            rationale: "Fits comfortably in 38 GiB RAM on Ryzen 5 7530U.".into(),
            confidence: 0.85,
            proposed_by: planner.id.clone(),
        })
        .await
        .unwrap();
    store
        .cast_vote(NewVote {
            agent: critic.id.clone(),
            target: NodeRef::Decision(decision.id.clone()),
            stance: VoteStance::Support,
            weight: 1.0,
            rationale: Some("Validated trade-offs".into()),
        })
        .await
        .unwrap();
    let resolved = store
        .resolve_decision(&decision.id, DecisionOutcome::Accepted)
        .await
        .unwrap();
    assert_eq!(resolved.status, DecisionStatus::Accepted);

    // Memories: shared, private, contradicting, and superseded
    let texts = vec![
        "SurrealDB 4.x uses HNSW vector indexes and SurrealKV for persistent storage.".to_owned(),
        "Planner private API note: rotate local benchmark seeds weekly.".to_owned(),
        "SurrealDB 4.x does not support RocksDB engine directly.".to_owned(),
    ];
    let vecs = emb.embed(&texts).await.unwrap();

    let m_shared = store
        .upsert_memory(NewMemory {
            kind: MemoryKind::Semantic,
            scope: Visibility::Shared,
            owner: None,
            room: Some(room.id.clone()),
            content: texts[0].clone(),
            summary: None,
            importance: 0.9,
            confidence: 0.9,
            valid_until: None,
            tags: vec!["surrealdb".into()],
            metadata: json!({}),
            embedding: Some(vecs[0].clone()),
        })
        .await
        .unwrap();

    // Deduplication returns same memory ID
    let m_dup = store
        .upsert_memory(NewMemory {
            kind: MemoryKind::Semantic,
            scope: Visibility::Shared,
            owner: None,
            room: Some(room.id.clone()),
            content:
                "SurrealDB 4.x  uses HNSW vector indexes and SurrealKV for persistent storage."
                    .into(),
            summary: None,
            importance: 0.95,
            confidence: 0.95,
            valid_until: None,
            tags: vec!["surrealdb".into()],
            metadata: json!({}),
            embedding: Some(vecs[0].clone()),
        })
        .await
        .unwrap();
    assert_eq!(m_shared.id, m_dup.id);
    assert_eq!(m_dup.access_count, 1);

    let m_private = store
        .upsert_memory(NewMemory {
            kind: MemoryKind::Procedural,
            scope: Visibility::Private,
            owner: Some(planner.id.clone()),
            room: None,
            content: texts[1].clone(),
            summary: None,
            importance: 0.7,
            confidence: 0.8,
            valid_until: None,
            tags: vec!["private".into()],
            metadata: json!({}),
            embedding: Some(vecs[1].clone()),
        })
        .await
        .unwrap();

    let m_contra = store
        .upsert_memory(NewMemory {
            kind: MemoryKind::Semantic,
            scope: Visibility::Shared,
            owner: None,
            room: Some(room.id.clone()),
            content: texts[2].clone(),
            summary: None,
            importance: 0.8,
            confidence: 0.85,
            valid_until: None,
            tags: vec!["surrealdb".into()],
            metadata: json!({}),
            embedding: Some(vecs[2].clone()),
        })
        .await
        .unwrap();

    store
        .add_relation(NewRelation {
            relation: RelationKind::Contradicts,
            from: NodeRef::Memory(m_contra.id.clone()),
            to: NodeRef::Memory(m_shared.id.clone()),
            author: Some(critic.id.clone()),
            weight: None,
            severity: Some(0.6),
            rationale: Some("Clarify RocksDB removal".into()),
            transform: None,
        })
        .await
        .unwrap();

    // Hybrid recall for critic should see shared memories, NOT planner's private memory
    let q = "SurrealDB HNSW SurrealKV".to_owned();
    let q_vec = emb
        .embed(std::slice::from_ref(&q))
        .await
        .unwrap()
        .pop()
        .unwrap();
    let critic_ctx = AgentContext::new(critic.id.clone()).with_rooms([room.id.clone()]);
    let recalled = store
        .recall(RecallRequest {
            ctx: critic_ctx.clone(),
            query_text: q,
            query_embedding: Some(q_vec),
            limit: 10,
            filters: RecallFilters::default(),
            scoring: ScoringConfig::default(),
        })
        .await
        .unwrap();
    assert!(!recalled.is_empty());
    assert!(recalled.iter().any(|r| r.memory.id == m_shared.id));
    assert!(!recalled.iter().any(|r| r.memory.id == m_private.id));

    // Contradiction surfacing
    let contras = store
        .list_contradictions(&critic_ctx, &[NodeRef::Memory(m_shared.id.clone())])
        .await
        .unwrap();
    assert_eq!(contras.len(), 1);

    // Graph expansion
    let subgraph = store
        .expand_graph(&[NodeRef::Message(promoted.id.clone())], 1)
        .await
        .unwrap();
    assert!(subgraph.nodes.len() >= 2);
    assert!(!subgraph.edges.is_empty());

    // Supersede hides old record from default recall
    let new_text =
        "SurrealDB 4.x uses HNSW cosine and SurrealKV with schema_meta guard.".to_owned();
    let new_vec = emb
        .embed(std::slice::from_ref(&new_text))
        .await
        .unwrap()
        .pop()
        .unwrap();
    let m_new = store
        .supersede_memory(
            &m_shared.id,
            NewMemory {
                kind: MemoryKind::Semantic,
                scope: Visibility::Shared,
                owner: None,
                room: Some(room.id.clone()),
                content: new_text,
                summary: None,
                importance: 0.95,
                confidence: 0.95,
                valid_until: None,
                tags: vec!["surrealdb".into()],
                metadata: json!({}),
                embedding: Some(new_vec.clone()),
            },
            "Added schema_meta guard detail",
        )
        .await
        .unwrap();

    let after = store
        .recall(RecallRequest {
            ctx: critic_ctx,
            query_text: "SurrealDB HNSW SurrealKV".into(),
            query_embedding: Some(new_vec),
            limit: 10,
            filters: RecallFilters::default(),
            scoring: ScoringConfig::default(),
        })
        .await
        .unwrap();
    assert!(after.iter().any(|r| r.memory.id == m_new.id));
    assert!(!after.iter().any(|r| r.memory.id == m_shared.id));
}

#[tokio::test]
async fn schema_rejects_empty_required_text_and_limits_embedding_metadata() {
    let (store, _emb) = open_mem().await;

    let agent = store
        .register_agent(NewAgent {
            id: None,
            name: "".into(),
            role: "architect".into(),
            capabilities: vec!["planning".into()],
            model_meta: json!({ "provider": "local" }),
        })
        .await;
    assert!(agent.is_err());

    let bad_config = ConnectConfig::memory("local/test", 0);
    let bad_store = SurrealStore::connect(bad_config).await;
    assert!(matches!(bad_store, Err(UrielError::Validation(_))));
}

#[tokio::test]
async fn schema_version_one_upgrades_to_the_consolidated_schema() {
    let (store, emb) = open_mem().await;
    store
        .db()
        .query("UPDATE $id SET version = 1")
        .bind((
            "id",
            surrealdb::types::RecordId::new("schema_meta", "current"),
        ))
        .await
        .unwrap()
        .check()
        .unwrap();

    let schema = uriel_surreal::migrate::ensure_schema(store.db(), emb.model_id(), emb.dimension())
        .await
        .unwrap();

    assert_eq!(schema.version, uriel_surreal::SCHEMA_VERSION);
}

#[cfg(feature = "kv-surrealkv")]
#[tokio::test]
async fn surrealkv_persists_and_enforces_embedding_space_guard() {
    let dir = tempfile::tempdir().unwrap();
    let uri = format!("surrealkv://{}/uriel.db", dir.path().display());

    {
        let cfg = ConnectConfig {
            uri: uri.clone(),
            namespace: "uriel".into(),
            database: "persist".into(),
            auth: None,
            embed_model: "mixedbread-ai/mxbai-embed-large-v1".into(),
            embed_dim: 1024,
        };
        let store = SurrealStore::connect(cfg).await.unwrap();
        assert_eq!(store.schema_meta().embed_dim, 1024);
        store.shutdown().await.unwrap();
    }

    // Reopen with mismatched model (same dim!) must fail fast
    let bad_model = ConnectConfig {
        uri: uri.clone(),
        namespace: "uriel".into(),
        database: "persist".into(),
        auth: None,
        embed_model: "Qwen/Qwen3-Embedding-0.6B".into(),
        embed_dim: 1024,
    };
    let err = SurrealStore::connect(bad_model).await;
    assert!(
        matches!(err, Err(UrielError::EmbeddingMismatch { .. })),
        "expected EmbeddingMismatch, got: {:?}",
        err.err()
    );

    // Wait briefly for failed open handle drop if needed, then reopen with exact match
    let good = ConnectConfig {
        uri,
        namespace: "uriel".into(),
        database: "persist".into(),
        auth: None,
        embed_model: "mixedbread-ai/mxbai-embed-large-v1".into(),
        embed_dim: 1024,
    };
    let reopened = SurrealStore::connect(good).await.unwrap();
    assert_eq!(
        reopened.schema_meta().embed_model,
        "mixedbread-ai/mxbai-embed-large-v1"
    );
    reopened.shutdown().await.unwrap();
}
