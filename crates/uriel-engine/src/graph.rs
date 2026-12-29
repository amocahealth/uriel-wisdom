//! LangGraph-inspired typed workflow execution for Uriel.
//!
//! Nodes receive and return JSON state, edges may fan out, and execution can be
//! resumed through serializable checkpoints.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};

use async_trait::async_trait;
use futures::future::join_all;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use uriel_core::{Result, UrielError};

const END: &str = "__end__";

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

/// Result of a completed or interrupted workflow.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphRun {
    pub run_id: String,
    pub state: Value,
    pub path: Vec<String>,
    pub checkpoints: Vec<GraphCheckpoint>,
    pub interrupted: bool,
}

/// Storage boundary for resumable graph execution.
pub trait CheckpointStore: Send + Sync {
    fn save(&self, checkpoint: GraphCheckpoint) -> Result<()>;
    fn load(&self, run_id: &str) -> Result<Option<GraphCheckpoint>>;
}

/// Thread-safe in-memory checkpoint store.
#[derive(Debug, Default)]
pub struct InMemoryCheckpointStore {
    checkpoints: RwLock<HashMap<String, GraphCheckpoint>>,
}

impl CheckpointStore for InMemoryCheckpointStore {
    fn save(&self, checkpoint: GraphCheckpoint) -> Result<()> {
        self.checkpoints
            .write()
            .map_err(|_| UrielError::Conflict("checkpoint lock poisoned".into()))?
            .insert(checkpoint.run_id.clone(), checkpoint);
        Ok(())
    }

    fn load(&self, run_id: &str) -> Result<Option<GraphCheckpoint>> {
        Ok(self
            .checkpoints
            .read()
            .map_err(|_| UrielError::Conflict("checkpoint lock poisoned".into()))?
            .get(run_id)
            .cloned())
    }
}

/// Fluent builder for a state graph.
pub struct GraphBuilder {
    nodes: HashMap<String, Arc<dyn GraphNode>>,
    fixed_edges: HashMap<String, Vec<String>>,
    conditional_edges: HashMap<String, Arc<dyn GraphRouter>>,
    entry: Option<String>,
}

impl GraphBuilder {
    #[must_use]
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            fixed_edges: HashMap::new(),
            conditional_edges: HashMap::new(),
            entry: None,
        }
    }

    pub fn add_node<N>(&mut self, name: impl Into<String>, node: N) -> &mut Self
    where
        N: GraphNode + 'static,
    {
        self.nodes.insert(name.into(), Arc::new(node));
        self
    }

    pub fn add_edge(&mut self, from: impl Into<String>, to: impl Into<String>) -> &mut Self {
        self.fixed_edges
            .entry(from.into())
            .or_default()
            .push(to.into());
        self
    }

    pub fn add_conditional_edges<R>(&mut self, from: impl Into<String>, router: R) -> &mut Self
    where
        R: GraphRouter + 'static,
    {
        self.conditional_edges.insert(from.into(), Arc::new(router));
        self
    }

    pub fn set_entry_point(&mut self, name: impl Into<String>) -> &mut Self {
        self.entry = Some(name.into());
        self
    }

    pub fn compile(&self) -> Result<StateGraph> {
        let entry = self
            .entry
            .clone()
            .ok_or_else(|| UrielError::Validation("graph entry point has not been set".into()))?;
        if !self.nodes.contains_key(&entry) {
            return Err(UrielError::Validation(format!(
                "entry node '{entry}' is not registered"
            )));
        }

        for (from, targets) in &self.fixed_edges {
            if !self.nodes.contains_key(from) {
                return Err(UrielError::Validation(format!(
                    "edge source '{from}' is not registered"
                )));
            }
            for target in targets {
                if target != END && !self.nodes.contains_key(target) {
                    return Err(UrielError::Validation(format!(
                        "edge target '{target}' is not registered"
                    )));
                }
            }
        }
        for from in self.conditional_edges.keys() {
            if !self.nodes.contains_key(from) {
                return Err(UrielError::Validation(format!(
                    "conditional edge source '{from}' is not registered"
                )));
            }
        }

        Ok(StateGraph {
            nodes: self.nodes.clone(),
            fixed_edges: self.fixed_edges.clone(),
            conditional_edges: self.conditional_edges.clone(),
            entry,
            max_steps: 64,
            checkpointer: None,
        })
    }
}

impl Default for GraphBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Compiled executable state graph.
pub struct StateGraph {
    nodes: HashMap<String, Arc<dyn GraphNode>>,
    fixed_edges: HashMap<String, Vec<String>>,
    conditional_edges: HashMap<String, Arc<dyn GraphRouter>>,
    entry: String,
    max_steps: usize,
    checkpointer: Option<Arc<dyn CheckpointStore>>,
}

impl StateGraph {
    #[must_use]
    pub fn with_max_steps(mut self, max_steps: usize) -> Self {
        self.max_steps = max_steps.max(1);
        self
    }

    #[must_use]
    pub fn with_checkpointer(mut self, checkpointer: Arc<dyn CheckpointStore>) -> Self {
        self.checkpointer = Some(checkpointer);
        self
    }

    pub async fn invoke(&self, state: Value) -> Result<GraphRun> {
        let run_id = Uuid::now_v7().to_string();
        self.run(run_id, state, vec![self.entry.clone()], Vec::new(), 0)
            .await
    }

    pub async fn resume(&self, run_id: &str) -> Result<GraphRun> {
        let store = self.checkpointer.as_ref().ok_or_else(|| {
            UrielError::Validation("graph checkpointer has not been configured".into())
        })?;
        let checkpoint = store.load(run_id)?.ok_or_else(|| UrielError::NotFound {
            entity: "graph checkpoint",
            id: run_id.to_owned(),
        })?;
        self.run(
            run_id.to_owned(),
            checkpoint.state,
            checkpoint.pending,
            checkpoint.path,
            checkpoint.step,
        )
        .await
    }

    async fn run(
        &self,
        run_id: String,
        mut state: Value,
        mut pending: Vec<String>,
        mut path: Vec<String>,
        mut step: usize,
    ) -> Result<GraphRun> {
        let mut checkpoints = Vec::new();
        let mut seen_steps = HashMap::<String, usize>::new();

        loop {
            if pending.is_empty() {
                break;
            }
            if step >= self.max_steps {
                let checkpoint = GraphCheckpoint {
                    run_id: run_id.clone(),
                    step,
                    state: state.clone(),
                    pending,
                    path: path.clone(),
                };
                if let Some(store) = &self.checkpointer {
                    store.save(checkpoint.clone())?;
                }
                checkpoints.push(checkpoint.clone());
                return Ok(GraphRun {
                    run_id,
                    state,
                    path,
                    checkpoints,
                    interrupted: true,
                });
            }

            let mut next_pending = HashSet::new();
            let mut layer_outputs = Vec::new();

            let tasks = pending.iter().map(|name| {
                let node = self.nodes.get(name).cloned();
                let state = state.clone();
                let name = name.clone();
                async move {
                    match node {
                        Some(node) => node.invoke(&state).await.map(|out| (name, out)),
                        None => Err(UrielError::Validation(format!(
                            "graph node '{name}' is not registered"
                        ))),
                    }
                }
            });
            for (name, output) in join_all(tasks)
                .await
                .into_iter()
                .collect::<Result<Vec<_>>>()?
            {
                let count = seen_steps.entry(name.clone()).or_insert(0);
                *count += 1;
                if *count > self.max_steps {
                    return Err(UrielError::Conflict(format!(
                        "graph cycle exceeded max_steps at node '{name}'"
                    )));
                }
                path.push(name.clone());
                layer_outputs.push(output);
            }

            for output in layer_outputs {
                state = merge_state(state, output);
            }

            let routed_state = state.clone();
            let layer = pending;
            for name in &layer {
                if let Some(targets) = self.fixed_edges.get(name) {
                    for target in targets {
                        if target != END {
                            next_pending.insert(target.clone());
                        }
                    }
                }
                if let Some(router) = self.conditional_edges.get(name) {
                    match router.route(&routed_state).await? {
                        GraphRoute::End => {}
                        GraphRoute::Node(target) => {
                            if target != END {
                                if !self.nodes.contains_key(&target) {
                                    return Err(UrielError::Validation(format!(
                                        "conditional route '{target}' is not registered"
                                    )));
                                }
                                next_pending.insert(target);
                            }
                        }
                        GraphRoute::Nodes(targets) => {
                            for target in targets {
                                if target != END {
                                    if !self.nodes.contains_key(&target) {
                                        return Err(UrielError::Validation(format!(
                                            "conditional route '{target}' is not registered"
                                        )));
                                    }
                                    next_pending.insert(target);
                                }
                            }
                        }
                    }
                }
            }

            step += 1;
            pending = next_pending.into_iter().collect();
            let checkpoint = GraphCheckpoint {
                run_id: run_id.clone(),
                step,
                state: state.clone(),
                pending: pending.clone(),
                path: path.clone(),
            };
            checkpoints.push(checkpoint.clone());
            if let Some(store) = &self.checkpointer {
                store.save(checkpoint)?;
            }
        }

        Ok(GraphRun {
            run_id,
            state,
            path,
            checkpoints,
            interrupted: false,
        })
    }
}

fn merge_state(mut base: Value, output: Value) -> Value {
    match (&mut base, output) {
        (Value::Object(base_map), Value::Object(output_map)) => {
            for (key, value) in output_map {
                base_map.insert(key, value);
            }
            Value::Object(base_map.clone())
        }
        (_, output) => output,
    }
}
