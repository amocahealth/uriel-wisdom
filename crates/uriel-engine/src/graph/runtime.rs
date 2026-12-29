use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use futures::future::join_all;
use serde_json::Value;
use uuid::Uuid;

use uriel_core::{Result, UrielError};

use super::{
    CheckpointStore, GraphCheckpoint, GraphNode, GraphRoute, GraphRouter, GraphRun, GraphStatus,
};

const END: &str = "__end__";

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
    pub(super) fn new(
        nodes: HashMap<String, Arc<dyn GraphNode>>,
        fixed_edges: HashMap<String, Vec<String>>,
        conditional_edges: HashMap<String, Arc<dyn GraphRouter>>,
        entry: String,
    ) -> Self {
        Self {
            nodes,
            fixed_edges,
            conditional_edges,
            entry,
            max_steps: 64,
            checkpointer: None,
        }
    }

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
        self.run(
            run_id,
            state,
            vec![self.entry.clone()],
            Vec::new(),
            0,
            self.max_steps,
        )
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
        let max_steps = checkpoint.step.saturating_add(self.max_steps);
        self.run(
            run_id.to_owned(),
            checkpoint.state,
            checkpoint.pending,
            checkpoint.path,
            checkpoint.step,
            max_steps,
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
        max_steps: usize,
    ) -> Result<GraphRun> {
        let mut checkpoints = Vec::new();
        let mut seen_steps = HashMap::<String, usize>::new();

        loop {
            if pending.is_empty() {
                return completed_run(run_id, state, path, checkpoints);
            }
            if step >= max_steps {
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
                checkpoints.push(checkpoint);
                return Ok(GraphRun {
                    run_id,
                    state,
                    path,
                    checkpoints,
                    status: GraphStatus::Interrupted,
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
                if *count > max_steps {
                    return Err(UrielError::Conflict(format!(
                        "graph cycle exceeded max_steps at node '{name}'"
                    )));
                }
                path.push(name);
                layer_outputs.push(output);
            }

            for output in layer_outputs {
                state = merge_state(state, output);
            }

            let routed_state = state.clone();
            for name in &pending {
                if let Some(targets) = self.fixed_edges.get(name) {
                    for target in targets {
                        if target != END {
                            validate_target(&self.nodes, target)?;
                            next_pending.insert(target.clone());
                        }
                    }
                }
                if let Some(router) = self.conditional_edges.get(name) {
                    route_next(
                        &mut next_pending,
                        &self.nodes,
                        router.route(&routed_state).await?,
                    )?;
                }
            }

            step += 1;
            pending = next_pending.into_iter().collect();
            pending.sort();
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
    }
}

fn validate_target(nodes: &HashMap<String, Arc<dyn GraphNode>>, target: &str) -> Result<()> {
    if nodes.contains_key(target) {
        Ok(())
    } else {
        Err(UrielError::Validation(format!(
            "graph route '{target}' is not registered"
        )))
    }
}

fn route_next(
    pending: &mut HashSet<String>,
    nodes: &HashMap<String, Arc<dyn GraphNode>>,
    route: GraphRoute,
) -> Result<()> {
    match route {
        GraphRoute::End => Ok(()),
        GraphRoute::Node(target) => {
            if target != END {
                validate_target(nodes, &target)?;
                pending.insert(target);
            }
            Ok(())
        }
        GraphRoute::Nodes(targets) => {
            for target in targets {
                if target != END {
                    validate_target(nodes, &target)?;
                    pending.insert(target);
                }
            }
            Ok(())
        }
    }
}

fn merge_state(mut base: Value, output: Value) -> Value {
    match (&mut base, output) {
        (Value::Object(base_map), Value::Object(output_map)) => {
            for (key, value) in output_map {
                base_map.insert(key, value);
            }
            base
        }
        (_, output) => output,
    }
}

fn completed_run(
    run_id: String,
    state: Value,
    path: Vec<String>,
    checkpoints: Vec<GraphCheckpoint>,
) -> Result<GraphRun> {
    Ok(GraphRun {
        run_id,
        state,
        path,
        checkpoints,
        status: GraphStatus::Completed,
    })
}
