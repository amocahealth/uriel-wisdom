//! Tests for LangGraph-inspired state graph execution.

use std::sync::Arc;

use async_trait::async_trait;
use serde_json::{Value, json};
use uriel_core::Result;
use uriel_engine::{
    CheckpointStore, GraphBuilder, GraphNode, GraphRoute, GraphRouter, InMemoryCheckpointStore,
};

struct SetValue;

#[async_trait]
impl GraphNode for SetValue {
    async fn invoke(&self, state: &Value) -> Result<Value> {
        Ok(json!({
            "value": state["value"].as_i64().unwrap_or(0) + 1
        }))
    }
}

struct ReviewRoute;

#[async_trait]
impl GraphRouter for ReviewRoute {
    async fn route(&self, state: &Value) -> Result<GraphRoute> {
        if state["value"].as_i64().unwrap_or(0) < 3 {
            Ok(GraphRoute::Node("increment".into()))
        } else {
            Ok(GraphRoute::Node("finish".into()))
        }
    }
}

struct Finish;

#[async_trait]
impl GraphNode for Finish {
    async fn invoke(&self, state: &Value) -> Result<Value> {
        Ok(json!({ "finished": true, "value": state["value"] }))
    }
}

#[tokio::test]
async fn executes_cycles_conditionally_and_reports_path() {
    let mut builder = GraphBuilder::new();
    builder
        .add_node("increment", SetValue)
        .add_node("finish", Finish)
        .add_conditional_edges("increment", ReviewRoute)
        .set_entry_point("increment");

    let graph = builder.compile().unwrap();
    let run = graph.invoke(json!({ "value": 0 })).await.unwrap();

    assert_eq!(run.state["value"], 3);
    assert_eq!(run.state["finished"], true);
    assert_eq!(run.path.len(), 4);
}

#[tokio::test]
async fn saves_and_resumes_checkpoints() {
    let mut builder = GraphBuilder::new();
    builder
        .add_node("increment", SetValue)
        .add_node("finish", Finish)
        .add_conditional_edges("increment", ReviewRoute)
        .set_entry_point("increment");

    let store = Arc::new(InMemoryCheckpointStore::default());
    let graph = builder
        .compile()
        .unwrap()
        .with_checkpointer(store.clone())
        .with_max_steps(2);

    let interrupted = graph.invoke(json!({ "value": 0 })).await.unwrap();
    assert!(!interrupted.checkpoints.is_empty());
    assert!(interrupted.interrupted);
    assert_eq!(
        store.load(&interrupted.run_id).unwrap().unwrap().run_id,
        interrupted.run_id
    );

    let resumed = graph.resume(&interrupted.run_id).await.unwrap();
    assert!(resumed.state["value"].as_i64().unwrap() >= 2);
}
