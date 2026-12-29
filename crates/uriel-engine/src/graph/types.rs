use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use uriel_core::Result;

/// A workflow node that transforms shared JSON state.
#[async_trait]
pub trait GraphNode: Send + Sync {
    async fn invoke(&self, state: &Value) -> Result<Value>;
}

/// A conditional router that chooses one or more next nodes.
#[async_trait]
pub trait GraphRouter: Send + Sync {
    async fn route(&self, state: &Value) -> Result<GraphRoute>;
}

/// Result of a conditional route.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GraphRoute {
    End,
    Node(String),
    Nodes(Vec<String>),
}

/// Serializable point in workflow execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphCheckpoint {
    pub run_id: String,
    pub step: usize,
    pub state: Value,
    pub pending: Vec<String>,
    pub path: Vec<String>,
}

/// Terminal state of a graph invocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphStatus {
    Completed,
    Interrupted,
}

/// Result of a graph invocation or resume.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphRun {
    pub run_id: String,
    pub state: Value,
    pub path: Vec<String>,
    pub checkpoints: Vec<GraphCheckpoint>,
    pub status: GraphStatus,
}

impl GraphRun {
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.status == GraphStatus::Completed
    }
}
