use std::collections::HashMap;
use std::sync::RwLock;

use uriel_core::{Result, UrielError};

use super::GraphCheckpoint;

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
