use std::sync::Arc;

use futures::StreamExt;
use serde_json::json;
use uriel_core::{AgentId, EventBus, ParticipantRole, RoomId, UrielEvent};
use uriel_engine::{Crew, CrewMember, CrewTask, CrewTaskStatus};
use uriel_surreal::BroadcastEventBus;

#[tokio::test]
async fn crew_routes_delegates_and_completes_role_matched_tasks() {
    let room = RoomId::new();
    let bus = Arc::new(BroadcastEventBus::default());
    let mut room_events = bus.subscribe_room(&room).await.unwrap();
    let alice = AgentId::new();
    let bob = AgentId::new();
    let coordinator = AgentId::new();
    let mut crew = Crew::new(
        room,
        vec![
            CrewMember {
                agent: alice.clone(),
                name: "Alice".into(),
                role: ParticipantRole::Contributor,
                capabilities: vec!["research".into()],
            },
            CrewMember {
                agent: bob.clone(),
                name: "Bob".into(),
                role: ParticipantRole::Contributor,
                capabilities: vec!["research".into(), "write".into()],
            },
            CrewMember {
                agent: AgentId::new(),
                name: "Critic".into(),
                role: ParticipantRole::Critic,
                capabilities: vec!["review".into()],
            },
        ],
        bus,
    )
    .unwrap();

    let malformed: CrewTask = serde_json::from_value(json!({
        "id": "",
        "description": "Malformed task",
        "required_role": "contributor",
        "required_capabilities": []
    }))
    .unwrap();
    assert!(
        crew.assign_task(malformed, coordinator.clone())
            .await
            .is_err()
    );
    assert!(
        crew.assign_task(
            CrewTask::new(
                "Find a reviewer",
                ParticipantRole::Critic,
                vec!["research".into()],
            )
            .unwrap(),
            coordinator.clone(),
        )
        .await
        .is_err()
    );

    let first_task = CrewTask::new(
        "Research the change",
        ParticipantRole::Contributor,
        vec!["research".into()],
    )
    .unwrap();
    let first_id = first_task.id().to_owned();
    let first = crew
        .assign_task(first_task, coordinator.clone())
        .await
        .unwrap();
    assert_eq!(first.assignee.agent, alice);

    let second = crew
        .assign_task(
            CrewTask::new(
                "Draft a summary",
                ParticipantRole::Contributor,
                vec!["research".into()],
            )
            .unwrap(),
            coordinator,
        )
        .await
        .unwrap();
    assert_eq!(second.assignee.agent, bob);

    let delegated = crew.delegate_task(&first_id, &alice, &bob).await.unwrap();
    assert_eq!(delegated.assignee.agent, bob);
    assert_eq!(delegated.previous_assignee, Some(alice.clone()));
    assert!(crew.delegate_task(&first_id, &alice, &alice).await.is_err());

    let completed = crew
        .complete_task(&first_id, &bob, "The change preserves existing state.")
        .await
        .unwrap();
    assert_eq!(
        completed.status,
        CrewTaskStatus::Completed {
            result: "The change preserves existing state.".into()
        }
    );
    assert!(crew.task(&first_id).is_some());

    let mut events = Vec::new();
    for _ in 0..4 {
        events.push(room_events.next().await.unwrap().unwrap());
    }
    assert!(matches!(
        &events[0],
        UrielEvent::TaskAssigned {
            task_id,
            assigned_to,
            description,
            ..
        } if task_id == &first_id
            && assigned_to == &alice
            && description == "Research the change"
    ));
    assert!(matches!(
        &events[2],
        UrielEvent::TaskAssigned {
            previous_assignee: Some(previous),
            assigned_to,
            ..
        } if previous == &alice && assigned_to == &bob
    ));
    assert!(matches!(
        &events[3],
        UrielEvent::TaskCompleted { task_id, result, .. }
            if task_id == &first_id && result == "The change preserves existing state."
    ));
}
