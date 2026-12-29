use std::collections::HashMap;
use std::sync::Arc;

use uriel_core::{Result, UrielError};

use super::{GraphNode, GraphRouter, StateGraph};

const END: &str = "__end__";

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

        Ok(StateGraph::new(
            self.nodes.clone(),
            self.fixed_edges.clone(),
            self.conditional_edges.clone(),
            entry,
        ))
    }
}

impl Default for GraphBuilder {
    fn default() -> Self {
        Self::new()
    }
}
