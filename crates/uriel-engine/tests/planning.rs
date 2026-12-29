use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serde_json::json;
use uriel_core::{
    CompletionRequest, CompletionResponse, LlmProvider, MemoryCandidate, MessageRecord, Result,
    WorldModelForecast, WorldModelOutcome, WorldModelProvider, WorldModelRequest,
};
use uriel_engine::{ModelBasedPlanningConfig, ModelBasedPlanningGraph, WorldModelSession};

struct ScriptedReasoner {
    responses: Mutex<VecDeque<&'static str>>,
    requests: Mutex<Vec<CompletionRequest>>,
}

impl ScriptedReasoner {
    fn new(responses: impl IntoIterator<Item = &'static str>) -> Self {
        Self {
            responses: Mutex::new(responses.into_iter().collect()),
            requests: Mutex::new(Vec::new()),
        }
    }
}

#[async_trait]
impl LlmProvider for ScriptedReasoner {
    fn model_id(&self) -> &str {
        "test/reasoner"
    }

    async fn complete(&self, request: CompletionRequest) -> Result<CompletionResponse> {
        self.requests.lock().unwrap().push(request);
        let text = self
            .responses
            .lock()
            .unwrap()
            .pop_front()
            .expect("test response is scripted");
        Ok(CompletionResponse {
            text: text.into(),
            model: self.model_id().into(),
        })
    }

    async fn extract_memories(
        &self,
        _transcript: &[MessageRecord],
    ) -> Result<Vec<MemoryCandidate>> {
        Ok(Vec::new())
    }
}

struct RecordingWorldModel {
    requests: Mutex<Vec<WorldModelRequest>>,
}

#[async_trait]
impl WorldModelProvider for RecordingWorldModel {
    fn model_id(&self) -> &str {
        "test/world-model"
    }

    async fn simulate(&self, request: WorldModelRequest) -> Result<WorldModelForecast> {
        let action = request.action.clone();
        self.requests.lock().unwrap().push(request);
        Ok(WorldModelForecast {
            predicted_state: json!({"candidate": action}),
            outcomes: vec![WorldModelOutcome {
                description: format!("{action} changes the candidate state."),
                likelihood: None,
            }],
            assumptions: vec!["The supplied state is accurate.".into()],
            uncertainties: vec!["External conditions are not modeled.".into()],
        })
    }
}

fn planning_config(max_replans: usize) -> ModelBasedPlanningConfig {
    ModelBasedPlanningConfig {
        max_replans,
        horizon_steps: 2,
        max_output_tokens: 96,
        policy_prompt: "Use only the supplied scenario and preserve human approval.".into(),
    }
}

fn planning_graph(
    reasoner: Arc<ScriptedReasoner>,
    world_model: Arc<RecordingWorldModel>,
    max_replans: usize,
) -> ModelBasedPlanningGraph {
    let simulation = WorldModelSession::new(world_model, 2).unwrap();
    ModelBasedPlanningGraph::new(reasoner, simulation, planning_config(max_replans)).unwrap()
}

#[tokio::test]
async fn plans_simulates_evaluates_and_replans_within_budget() {
    let reasoner = Arc::new(ScriptedReasoner::new([
        r#"{"action":"candidate one"}"#,
        r#"{"decision":"replan","rationale":"The first outcome does not address the goal."}"#,
        r#"{"action":"candidate two"}"#,
        r#"{"decision":"accept","rationale":"The second forecast addresses the goal."}"#,
    ]));
    let world_model = Arc::new(RecordingWorldModel {
        requests: Mutex::new(Vec::new()),
    });
    let graph = planning_graph(reasoner.clone(), world_model.clone(), 1);

    let run = graph
        .invoke(json!({"environment": "fictional"}), "reach the sample goal")
        .await
        .unwrap();

    assert!(run.is_complete());
    assert_eq!(run.state["planning_status"], "selected_for_review");
    assert_eq!(run.state["host_review_required"], true);
    assert_eq!(run.state["replan_count"], 1);
    assert_eq!(run.state["final_action"], "candidate two");
    assert_eq!(
        run.state["final_forecast"]["predicted_state"]["candidate"],
        "candidate two"
    );
    assert_eq!(
        run.path,
        vec![
            "plan", "simulate", "evaluate", "plan", "simulate", "evaluate"
        ]
    );
    assert_eq!(
        world_model
            .requests
            .lock()
            .unwrap()
            .iter()
            .map(|request| request.action.as_str())
            .collect::<Vec<_>>(),
        ["candidate one", "candidate two"]
    );

    let requests = reasoner.requests.lock().unwrap();
    assert_eq!(requests.len(), 4);
    assert!(requests.iter().all(|request| request.json_schema.is_some()));
    assert!(
        requests
            .iter()
            .all(|request| request.max_output_tokens == Some(96))
    );
    assert!(
        requests[2]
            .prompt
            .contains("first outcome does not address the goal")
    );
}

#[tokio::test]
async fn stops_at_replan_limit_without_claiming_acceptance() {
    let reasoner = Arc::new(ScriptedReasoner::new([
        r#"{"action":"candidate one"}"#,
        r#"{"decision":"replan","rationale":"Need another candidate."}"#,
        r#"{"action":"candidate two"}"#,
        r#"{"decision":"replan","rationale":"Still not sufficient."}"#,
    ]));
    let world_model = Arc::new(RecordingWorldModel {
        requests: Mutex::new(Vec::new()),
    });
    let graph = planning_graph(reasoner, world_model.clone(), 1);

    let run = graph
        .invoke(json!({"environment": "fictional"}), "reach the sample goal")
        .await
        .unwrap();

    assert!(run.is_complete());
    assert_eq!(run.state["planning_status"], "replan_limit");
    assert_eq!(run.state["replan_count"], 1);
    assert!(run.state.get("final_action").is_none());
    assert_eq!(world_model.requests.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn rejects_invalid_reasoning_output_and_invalid_workflow_inputs() {
    let reasoner = Arc::new(ScriptedReasoner::new(["not JSON"]));
    let world_model = Arc::new(RecordingWorldModel {
        requests: Mutex::new(Vec::new()),
    });
    let graph = planning_graph(reasoner, world_model.clone(), 0);

    assert!(graph.invoke(json!({}), "   ").await.is_err());
    assert!(graph.invoke(json!({}), "valid goal").await.is_err());
    assert!(world_model.requests.lock().unwrap().is_empty());
}
