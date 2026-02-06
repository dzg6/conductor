// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Task entity
//!
//! A Task represents a unit of work created from a user prompt.
//! Tasks can be broken down into subtasks and have components attached.

use super::EntityId;
use crate::components::{Context, ExecutionPlan, Routing, Status};
use std::time::Instant;

/// A task entity created from a user prompt
#[derive(Debug)]
pub struct Task {
    /// Unique identifier
    pub id: EntityId,

    /// The original prompt that created this task
    pub prompt: String,

    /// When the task was created
    pub created_at: Instant,

    // Components
    /// Current status of the task
    pub status: Status,

    /// Execution context (pwd, project, etc.)
    pub context: Context,

    /// Routing information (matched rules, tool chain)
    pub routing: Option<Routing>,

    /// Execution plan (ordered tool invocations)
    pub execution_plan: Option<ExecutionPlan>,

    /// Parent task ID (if this is a subtask)
    pub parent_id: Option<EntityId>,

    /// Child task IDs (subtasks)
    pub subtask_ids: Vec<EntityId>,
}

impl Task {
    /// Create a new task from a prompt
    pub fn new(id: EntityId, prompt: impl Into<String>, context: Context) -> Self {
        Self {
            id,
            prompt: prompt.into(),
            created_at: Instant::now(),
            status: Status::Pending,
            context,
            routing: None,
            execution_plan: None,
            parent_id: None,
            subtask_ids: Vec::new(),
        }
    }

    /// Create a subtask under this task
    pub fn create_subtask(&mut self, id: EntityId, prompt: impl Into<String>) -> Task {
        self.subtask_ids.push(id);

        let mut subtask = Task::new(id, prompt, self.context.clone());
        subtask.parent_id = Some(self.id);
        subtask
    }

    /// Check if this task has subtasks
    pub fn has_subtasks(&self) -> bool {
        !self.subtask_ids.is_empty()
    }

    /// Check if this is a subtask
    pub fn is_subtask(&self) -> bool {
        self.parent_id.is_some()
    }

    /// Mark task as running
    pub fn start(&mut self) {
        self.status = Status::Running;
    }

    /// Mark task as completed
    pub fn complete(&mut self) {
        self.status = Status::Completed;
    }

    /// Mark task as failed
    pub fn fail(&mut self, error: impl Into<String>) {
        self.status = Status::Failed(error.into());
    }
}