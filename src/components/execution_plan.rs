// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Execution plan component
//!
//! Defines the ordered sequence of tool invocations for a task.

use crate::components::Status;

/// An ordered plan of execution steps
#[derive(Debug, Clone)]
pub struct ExecutionPlan {
    /// Ordered list of steps to execute
    pub steps: Vec<ExecutionStep>,

    /// Index of the current step being executed
    pub current_step: usize,
}

impl ExecutionPlan {
    /// Create a new execution plan from a list of tool names
    pub fn from_tool_chain(tool_chain: &[String]) -> Self {
        let steps = tool_chain
            .iter()
            .enumerate()
            .map(|(idx, tool)| ExecutionStep::new(idx, tool.clone()))
            .collect();

        Self {
            steps,
            current_step: 0,
        }
    }

    /// Get the current step (if any)
    pub fn current(&self) -> Option<&ExecutionStep> {
        self.steps.get(self.current_step)
    }

    /// Get the current step mutably
    pub fn current_mut(&mut self) -> Option<&mut ExecutionStep> {
        self.steps.get_mut(self.current_step)
    }

    /// Advance to the next step
    pub fn advance(&mut self) -> bool {
        if self.current_step < self.steps.len() {
            self.current_step += 1;
            true
        } else {
            false
        }
    }

    /// Check if all steps are complete
    pub fn is_complete(&self) -> bool {
        self.current_step >= self.steps.len()
    }

    /// Get total number of steps
    pub fn total_steps(&self) -> usize {
        self.steps.len()
    }

    /// Get number of completed steps
    pub fn completed_steps(&self) -> usize {
        self.steps.iter().filter(|s| s.status.is_terminal()).count()
    }

    // =========================================================================
    // Dynamic chaining - modify plan during execution
    // =========================================================================

    /// Chain a tool to the end of the plan
    ///
    /// Use when a tool's output requires additional processing.
    pub fn chain(&mut self, tool_name: impl Into<String>) {
        let index = self.steps.len();
        self.steps.push(ExecutionStep::new(index, tool_name.into()));
    }

    /// Chain multiple tools to the end of the plan
    pub fn chain_many(&mut self, tool_names: &[String]) {
        for name in tool_names {
            self.chain(name.clone());
        }
    }

    /// Insert a step immediately after the current step
    ///
    /// Use when the current step needs to hand off to another tool
    /// before continuing with the original plan.
    pub fn insert_next(&mut self, tool_name: impl Into<String>) {
        let insert_pos = self.current_step + 1;
        let step = ExecutionStep::new(insert_pos, tool_name.into());
        self.steps.insert(insert_pos, step);
        // Re-index subsequent steps
        self.reindex_from(insert_pos + 1);
    }

    /// Replace all remaining steps with a new chain
    ///
    /// Use when an agent decides to take a different approach.
    pub fn replace_remaining(&mut self, tool_names: &[String]) {
        // Keep completed steps
        self.steps.truncate(self.current_step);
        // Add new steps
        self.chain_many(tool_names);
    }

    /// Clear remaining steps (abort rest of plan)
    pub fn clear_remaining(&mut self) {
        self.steps.truncate(self.current_step);
    }

    /// Get remaining step count (including current)
    pub fn remaining_steps(&self) -> usize {
        self.steps.len().saturating_sub(self.current_step)
    }

    /// Re-index steps from a given position
    fn reindex_from(&mut self, start: usize) {
        for (offset, step) in self.steps[start..].iter_mut().enumerate() {
            step.index = start + offset;
        }
    }
}

/// A single step in an execution plan
#[derive(Debug, Clone)]
pub struct ExecutionStep {
    /// Step index in the plan
    pub index: usize,

    /// Name of the tool to execute
    pub tool_name: String,

    /// Current status of this step
    pub status: Status,

    /// Result of execution (if complete)
    pub result: Option<StepResult>,
}

impl ExecutionStep {
    /// Create a new execution step
    pub fn new(index: usize, tool_name: String) -> Self {
        Self {
            index,
            tool_name,
            status: Status::Pending,
            result: None,
        }
    }

    /// Mark step as running
    pub fn start(&mut self) {
        self.status = Status::Running;
    }

    /// Mark step as completed with result
    pub fn complete(&mut self, output: String, success: bool) {
        self.status = if success {
            Status::Completed
        } else {
            Status::Failed("Tool reported failure".to_string())
        };
        self.result = Some(StepResult { output, success });
    }

    /// Mark step as failed with error
    pub fn fail(&mut self, error: String) {
        self.status = Status::Failed(error.clone());
        self.result = Some(StepResult {
            output: error,
            success: false,
        });
    }
}

/// Result of executing a step
#[derive(Debug, Clone)]
pub struct StepResult {
    /// Output from the tool
    pub output: String,

    /// Whether the tool reported success
    pub success: bool,
}