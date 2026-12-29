use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serde_json::json;
use uriel_core::{
    CompletionRequest, CompletionResponse, ConsensusPolicy, EmbeddingProvider, LlmProvider,
    MemoryCandidate, MemoryStore, NewAgent, NewRoom, ParticipantRole, Result, TurnPolicy,
    UrielEvent, Visibility,
};
use uriel_engine::{
    ConversationConfig, ConversationalAgent, ConversationalSession, DiscussionRoom,
};
use uriel_providers::DeterministicEmbedder;
use uriel_surreal::{BroadcastEventBus, ConnectConfig, SurrealStore};

struct TestProvider {
    model: &'static str,
    output: &'static str,
    requests: Arc<Mutex<Vec<CompletionRequest>>>,
}

#[async_trait]
impl LlmProvider for TestProvider {
    fn model_id(&self) -> &str {
        self.model
    }

    async fn complete(&self, request: CompletionRequest) -> Result<CompletionResponse> {
        self.requests.lock().unwrap().push(request);
        Ok(CompletionResponse {
            text: self.output.to_owned(),
            model: self.model.to_owned(),
        })
    }

    async fn extract_memories(
        &self,
        _transcript: &[uriel_core::MessageRecord],
    ) -> Result<Vec<MemoryCandidate>> {
        Ok(Vec::new())
    }
}

#[tokio::test]
async fn conversational_session_persists_human_and_bounded_agent_turns() {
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

    let human = store
        .register_agent(NewAgent {
            id: None,
            name: "human".into(),
            role: "human".into(),
            capabilities: Vec::new(),
            model_meta: json!({}),
        })
        .await
        .unwrap();
    let alice = store
        .register_agent(NewAgent {
            id: None,
            name: "alice".into(),
            role: "researcher".into(),
            capabilities: Vec::new(),
            model_meta: json!({}),
        })
        .await
        .unwrap();
    let bob = store
        .register_agent(NewAgent {
            id: None,
            name: "bob".into(),
            role: "critic".into(),
            capabilities: Vec::new(),
            model_meta: json!({}),
        })
        .await
        .unwrap();
    let room_record = store
        .create_room(NewRoom {
            title: "Conversation test".into(),
            goal: "Discuss a proposed change".into(),
            visibility: Visibility::Room,
            turn_policy: TurnPolicy::FreeForm,
            consensus_policy: ConsensusPolicy::default(),
            moderator: None,
            created_by: human.id.clone(),
        })
        .await
        .unwrap();
    let room = DiscussionRoom::new(
        room_record.id.clone(),
        store.clone(),
        embedder.clone(),
        bus.clone(),
    );
    for participant in [&human.id, &alice.id, &bob.id] {
        room.join(participant, ParticipantRole::Contributor)
            .await
            .unwrap();
    }

    let mut events = bus.subscribe_raw();
    let alice_requests = Arc::new(Mutex::new(Vec::new()));
    let bob_requests = Arc::new(Mutex::new(Vec::new()));
    let mut session = ConversationalSession::new(
        room,
        vec![
            ConversationalAgent::new(
                alice.id.clone(),
                "Alice",
                Some("Investigate the proposal.".into()),
                Arc::new(TestProvider {
                    model: "test/alice",
                    output: "The change improves recovery.",
                    requests: alice_requests.clone(),
                }),
            ),
            ConversationalAgent::new(
                bob.id.clone(),
                "Bob",
                Some("Look for risks.".into()),
                Arc::new(TestProvider {
                    model: "test/bob",
                    output: "Check migration compatibility.",
                    requests: bob_requests.clone(),
                }),
            ),
        ],
        Vec::new(),
        ConversationConfig {
            max_agent_turns: 3,
            max_history_messages: 2,
            max_output_tokens: 96,
        },
    )
    .unwrap();

    session
        .submit_human_message(human.id.clone(), "Review the recovery behavior.")
        .await
        .unwrap();
    let alice_reply = session
        .respond_next_agent()
        .await
        .unwrap()
        .expect("first configured agent responds");
    let bob_reply = session
        .respond_next_agent()
        .await
        .unwrap()
        .expect("second configured agent responds");
    session
        .respond_next_agent()
        .await
        .unwrap()
        .expect("configured agents take turns in order");

    assert_eq!(alice_reply.author, alice.id);
    assert_eq!(bob_reply.author, bob.id);
    assert_eq!(session.agent_turns(), 3);
    assert_eq!(session.history().len(), 4);
    assert!(
        alice_requests.lock().unwrap()[0]
            .prompt
            .contains("Review the recovery behavior.")
    );
    assert_eq!(
        alice_requests.lock().unwrap()[0].max_output_tokens,
        Some(96)
    );
    assert!(
        bob_requests.lock().unwrap()[0]
            .prompt
            .contains("The change improves recovery.")
    );
    let alice_second_prompt = alice_requests.lock().unwrap()[1].prompt.clone();
    assert!(alice_second_prompt.contains("Check migration compatibility."));
    assert!(!alice_second_prompt.contains("Review the recovery behavior."));
    assert!(session.respond_next_agent().await.unwrap().is_none());
    assert!(
        session
            .submit_human_message(human.id, "One more question")
            .await
            .is_err()
    );

    let posted_messages = std::iter::from_fn(|| events.try_recv().ok())
        .filter(|event| matches!(event, UrielEvent::MessagePosted { .. }))
        .count();
    assert_eq!(posted_messages, 4);
}
