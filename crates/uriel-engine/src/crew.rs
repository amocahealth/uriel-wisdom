//! Role- and capability-based task handoffs for host-owned agent runtimes.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use uriel_core::{AgentId, EventBus, ParticipantRole, Result, RoomId, UrielError, UrielEvent};
use uuid::Uuid;

/// A room participant and the capability labels its host is willing to route.
///
/// Capability labels are exact, case-sensitive routing metadata, not tool grants
/// or authorization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrewMember {
    pub agent: AgentId,
    pub name: String,
    pub role: ParticipantRole,
    pub capabilities: Vec<String>,
}

/// A bounded unit of work to hand to a role- and capability-matched agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrewTask {
    id: String,
    pub description: String,
    pub required_role: ParticipantRole,
    pub required_capabilities: Vec<String>,
}

impl CrewTask {
    pub fn new(
        description: impl Into<String>,
        required_role: ParticipantRole,
        required_capabilities: Vec<String>,
    ) -> Result<Self> {
        let task = Self {
            id: Uuid::now_v7().to_string(),
            description: description.into(),
            required_role,
            required_capabilities,
        };
        task.validate()?;
        Ok(task)
    }

    fn validate(&self) -> Result<()> {
        if self.id.trim().is_empty() {
            return Err(UrielError::Validation(
                "crew task id cannot be empty".into(),
            ));
        }
        if self.description.trim().is_empty() {
            return Err(UrielError::Validation(
                "crew task description cannot be empty".into(),
            ));
        }
        if self
            .required_capabilities
            .iter()
            .any(|capability| capability.trim().is_empty())
        {
            return Err(UrielError::Validation(
                "crew task capabilities cannot be empty".into(),
            ));
        }
        Ok(())
    }

    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }
}

/// Current assignment and provenance for a crew task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskAssignment {
    pub task: CrewTask,
    pub assignee: CrewMember,
    pub requested_by: AgentId,
    pub assigned_by: AgentId,
    pub previous_assignee: Option<AgentId>,
}

/// Current lifecycle state for a task held by a [`Crew`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CrewTaskStatus {
    Assigned,
    Completed { result: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrewTaskRecord {
    pub assignment: TaskAssignment,
    pub status: CrewTaskStatus,
}

/// Assigns tasks to compatible room participants and emits room-scoped handoff events.
///
/// The crew does not execute tools or agent loops. The caller owns task state
/// persistence and must authenticate callers and enforce room membership.
pub struct Crew {
    room: RoomId,
    members: Vec<CrewMember>,
    next_member_by_role: HashMap<ParticipantRole, usize>,
    tasks: HashMap<String, CrewTaskRecord>,
    events: Arc<dyn EventBus>,
}

impl Crew {
    pub fn new(room: RoomId, members: Vec<CrewMember>, events: Arc<dyn EventBus>) -> Result<Self> {
        if members.is_empty() {
            return Err(UrielError::Validation(
                "crew requires at least one member".into(),
            ));
        }

        let mut member_ids = HashSet::with_capacity(members.len());
        for member in &members {
            if member.agent.as_str().trim().is_empty() || member.name.trim().is_empty() {
                return Err(UrielError::Validation(
                    "crew member id and name cannot be empty".into(),
                ));
            }
            if !member_ids.insert(member.agent.clone()) {
                return Err(UrielError::Validation(format!(
                    "duplicate crew member '{}'",
                    member.agent
                )));
            }
            if member
                .capabilities
                .iter()
                .any(|capability| capability.trim().is_empty())
            {
                return Err(UrielError::Validation(
                    "crew member capabilities cannot be empty".into(),
                ));
            }
        }

        Ok(Self {
            room,
            members,
            next_member_by_role: HashMap::new(),
            tasks: HashMap::new(),
            events,
        })
    }

    /// Assign a new task to the next compatible member in deterministic round-robin order.
    pub async fn assign_task(
        &mut self,
        task: CrewTask,
        requested_by: AgentId,
    ) -> Result<TaskAssignment> {
        if self.tasks.contains_key(task.id()) {
            return Err(UrielError::Conflict(format!(
                "crew task '{}' already exists",
                task.id()
            )));
        }
        task.validate()?;

        let start = self
            .next_member_by_role
            .get(&task.required_role)
            .copied()
            .unwrap_or(0)
            % self.members.len();
        let member_index = (start..self.members.len())
            .chain(0..start)
            .find(|index| member_matches(&self.members[*index], &task))
            .ok_or_else(|| {
                UrielError::Validation(format!(
                    "no crew member matches role {:?} and required capabilities",
                    task.required_role
                ))
            })?;
        let member = self.members[member_index].clone();
        let assignment = TaskAssignment {
            task,
            assignee: member,
            requested_by: requested_by.clone(),
            assigned_by: requested_by,
            previous_assignee: None,
        };
        self.publish_assignment(&assignment).await?;
        self.next_member_by_role.insert(
            assignment.task.required_role,
            (member_index + 1) % self.members.len(),
        );
        self.tasks.insert(
            assignment.task.id.clone(),
            CrewTaskRecord {
                assignment: assignment.clone(),
                status: CrewTaskStatus::Assigned,
            },
        );
        Ok(assignment)
    }

    /// Reassign an active task from its current owner to another compatible member.
    pub async fn delegate_task(
        &mut self,
        task_id: &str,
        delegating_agent: &AgentId,
        new_assignee: &AgentId,
    ) -> Result<TaskAssignment> {
        let record = self.task_record(task_id)?.clone();
        if record.status != CrewTaskStatus::Assigned {
            return Err(UrielError::Conflict(format!(
                "crew task '{task_id}' is not active"
            )));
        }
        if &record.assignment.assignee.agent != delegating_agent {
            return Err(UrielError::PermissionDenied(
                "only the current assignee can delegate this task".into(),
            ));
        }

        let member = self
            .members
            .iter()
            .find(|member| &member.agent == new_assignee)
            .filter(|member| member_matches(member, &record.assignment.task))
            .cloned()
            .ok_or_else(|| {
                UrielError::Validation("delegated assignee is not a compatible crew member".into())
            })?;
        if new_assignee == delegating_agent {
            return Err(UrielError::Validation(
                "task cannot be delegated to its current assignee".into(),
            ));
        }

        let assignment = TaskAssignment {
            task: record.assignment.task,
            assignee: member,
            requested_by: record.assignment.requested_by,
            assigned_by: delegating_agent.clone(),
            previous_assignee: Some(delegating_agent.clone()),
        };
        self.publish_assignment(&assignment).await?;
        self.tasks.insert(
            task_id.to_owned(),
            CrewTaskRecord {
                assignment: assignment.clone(),
                status: CrewTaskStatus::Assigned,
            },
        );
        Ok(assignment)
    }

    /// Record a result from the current assignee and publish it to room subscribers.
    pub async fn complete_task(
        &mut self,
        task_id: &str,
        completed_by: &AgentId,
        result: impl Into<String>,
    ) -> Result<CrewTaskRecord> {
        let record = self.task_record(task_id)?.clone();
        if record.status != CrewTaskStatus::Assigned {
            return Err(UrielError::Conflict(format!(
                "crew task '{task_id}' is not active"
            )));
        }
        if &record.assignment.assignee.agent != completed_by {
            return Err(UrielError::PermissionDenied(
                "only the current assignee can complete this task".into(),
            ));
        }

        let result = result.into();
        if result.trim().is_empty() {
            return Err(UrielError::Validation(
                "crew task result cannot be empty".into(),
            ));
        }
        self.events
            .publish(UrielEvent::TaskCompleted {
                room: self.room.clone(),
                task_id: task_id.to_owned(),
                completed_by: completed_by.clone(),
                result: result.clone(),
                at: Utc::now(),
            })
            .await?;
        let completed = CrewTaskRecord {
            assignment: record.assignment,
            status: CrewTaskStatus::Completed { result },
        };
        self.tasks.insert(task_id.to_owned(), completed.clone());
        Ok(completed)
    }

    #[must_use]
    pub fn task(&self, task_id: &str) -> Option<&CrewTaskRecord> {
        self.tasks.get(task_id)
    }

    async fn publish_assignment(&self, assignment: &TaskAssignment) -> Result<()> {
        self.events
            .publish(UrielEvent::TaskAssigned {
                room: self.room.clone(),
                task_id: assignment.task.id.clone(),
                description: assignment.task.description.clone(),
                required_role: assignment.task.required_role,
                required_capabilities: assignment.task.required_capabilities.clone(),
                assigned_by: assignment.assigned_by.clone(),
                assigned_to: assignment.assignee.agent.clone(),
                previous_assignee: assignment.previous_assignee.clone(),
                at: Utc::now(),
            })
            .await
    }

    fn task_record(&self, task_id: &str) -> Result<&CrewTaskRecord> {
        self.tasks.get(task_id).ok_or_else(|| UrielError::NotFound {
            entity: "crew task",
            id: task_id.to_owned(),
        })
    }
}

fn member_matches(member: &CrewMember, task: &CrewTask) -> bool {
    member.role == task.required_role
        && task
            .required_capabilities
            .iter()
            .all(|required| member.capabilities.contains(required))
}
