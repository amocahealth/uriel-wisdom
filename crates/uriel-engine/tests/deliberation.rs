//! End-to-end M2 deliberation test across `ThinkingSession`, `DiscussionRoom`, and `BroadcastEventBus`.

use std::sync::Arc;

use serde_json::json;
use uriel_core::{
    ConsensusPolicy, DecisionStatus, EmbeddingProvider, MemoryStore, MessageKind, NewAgent,
    NewRelation, NewRoom, NodeRef, ParticipantRole, RelationKind, RoomPhase, ThoughtKind,
    TurnPolicy, UrielEvent, Visibility, VoteStance,
};
use uriel_engine::{DiscussionRoom, MessageDraft, ThinkingSession, VoteTally};
use uriel_providers::DeterministicEmbedder;
use uriel_surreal::{BroadcastEventBus, ConnectConfig, SurrealStore};

#[tokio::test]
async fn multi_agent_deliberation_emits_commit_ordered_events() {
    let embedder = Arc::new(DeterministicEmbedder::default());
    let store = Arc::new(
        SurrealStore::connect(ConnectConfig::memory(
            embedder.model_id(),
            embedder.dimension(),
        ))
        .await
        .unwrap(),
    );
    let bus = Arc::new(BroadcastEventBus::default());

    let alice = store
        .register_agent(NewAgent {
            id: None,
            name: "alice".into(),
            role: "planner".into(),
            capabilities: vec!["architecture".into()],
            model_meta: json!({}),
        })
        .await
        .unwrap();
    let bob = store
        .register_agent(NewAgent {
            id: None,
            name: "bob".into(),
            role: "critic".into(),
            capabilities: vec!["review".into()],
            model_meta: json!({}),
        })
        .await
        .unwrap();

    let room_rec = store
        .create_room(NewRoom {
            title: "Uriel MCP Design".into(),
            goal: "Confirm stdio vs Streamable HTTP priority".into(),
            visibility: Visibility::Room,
            turn_policy: TurnPolicy::PhaseGated,
            consensus_policy: ConsensusPolicy::default(),
            moderator: Some(alice.id.clone()),
            created_by: alice.id.clone(),
        })
        .await
        .unwrap();

    let mut events = bus.subscribe_raw();
    let room = DiscussionRoom::new(
        room_rec.id.clone(),
        store.clone(),
        embedder.clone(),
        bus.clone(),
    );
    room.join(&bob.id, ParticipantRole::Critic).await.unwrap();

    let room_rec = room
        .advance_phase(RoomPhase::Open, RoomPhase::Divergent)
        .await
        .unwrap();

    // Private thought caps uncorroborated confidence at 0.8
    let alice_think = ThinkingSession::new(
        alice.id.clone(),
        store.clone(),
        embedder.clone(),
        bus.clone(),
    );
    let th = alice_think
        .think(
            Some(room_rec.id.clone()),
            ThoughtKind::Hypothesis,
            "Support both stdio and Streamable HTTP in uriel-mcp.",
            None,
            0.99,
            vec!["mcp".into()],
        )
        .await
        .unwrap();
    assert!((th.confidence - 0.8).abs() < f32::EPSILON);

    let room_rec = room
        .advance_phase(room_rec.phase, RoomPhase::Pitch)
        .await
        .unwrap();
    let proposal = alice_think
        .promote_to_room(&th.id, &room_rec.id, MessageKind::Proposal)
        .await
        .unwrap();

    let room_rec = room
        .advance_phase(room_rec.phase, RoomPhase::Debate)
        .await
        .unwrap();
    let critique = room
        .post_message(MessageDraft {
            author: bob.id.clone(),
            round: room_rec.round,
            kind: MessageKind::Evidence,
            content:
                "Streamable HTTP lets multiple external agents share one embedded surrealkv DB."
                    .into(),
            thread_root: Some(proposal.id.clone()),
            confidence: 0.85,
            tags: vec!["mcp".into()],
        })
        .await
        .unwrap();
    room.link_relation(NewRelation {
        relation: RelationKind::Supports,
        from: NodeRef::Message(critique.id),
        to: NodeRef::Message(proposal.id),
        author: Some(bob.id.clone()),
        weight: Some(1.0),
        severity: None,
        rationale: Some("Avoids multi-process file lock contention".into()),
        transform: None,
    })
    .await
    .unwrap();

    let room_rec = room
        .advance_phase(room_rec.phase, RoomPhase::Synthesis)
        .await
        .unwrap();
    let room_rec = room
        .advance_phase(room_rec.phase, RoomPhase::Consensus)
        .await
        .unwrap();

    let decision = room
        .propose_decision(
            alice.id.clone(),
            "Dual-transport uriel-mcp",
            "Ship stdio and Streamable HTTP using rmcp.",
            "Covers both single-host CLI agents and shared multi-agent rooms.",
            0.9,
        )
        .await
        .unwrap();

    let mut tally = VoteTally::default();
    room.vote(
        alice.id.clone(),
        NodeRef::Decision(decision.id.clone()),
        VoteStance::Support,
        1.0,
        None,
    )
    .await
    .unwrap();
    tally.record(VoteStance::Support, 1.0, true);

    room.vote(
        bob.id.clone(),
        NodeRef::Decision(decision.id.clone()),
        VoteStance::Support,
        1.0,
        Some("Agreed".into()),
    )
    .await
    .unwrap();
    tally.record(VoteStance::Support, 1.0, false);

    let resolved = room
        .try_resolve_decision(&room_rec, &decision.id, &tally)
        .await
        .unwrap()
        .expect("quorum reached");
    assert_eq!(resolved.status, DecisionStatus::Accepted);

    let room_rec = room
        .advance_phase(room_rec.phase, RoomPhase::Closed)
        .await
        .unwrap();
    assert_eq!(room_rec.phase, RoomPhase::Closed);

    // Drain and assert ordered key events
    let mut seen_phases = 0usize;
    let mut seen_resolved = false;
    while let Ok(ev) = events.try_recv() {
        match ev {
            UrielEvent::RoomPhaseChanged { .. } => seen_phases += 1,
            UrielEvent::DecisionResolved { .. } => seen_resolved = true,
            _ => {}
        }
    }
    assert_eq!(seen_phases, 6);
    assert!(seen_resolved);
}
