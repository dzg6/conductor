// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Status component
//!
//! Tracks the lifecycle state of an entity.

/// Current status of an entity
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Not yet started
    Pending,

    /// Currently executing
    Running,

    /// Successfully completed
    Completed,

    /// Failed with an error message
    Failed(String),

    /// Cancelled by user or system
    Cancelled,
}

impl Status {
    /// Check if the entity is in a terminal state
    pub fn is_terminal(&self) -> bool {
        matches!(self, Status::Completed | Status::Failed(_) | Status::Cancelled)
    }

    /// Check if the entity is currently running
    pub fn is_running(&self) -> bool {
        matches!(self, Status::Running)
    }

    /// Check if the entity completed successfully
    pub fn is_success(&self) -> bool {
        matches!(self, Status::Completed)
    }

    /// Check if the entity failed
    pub fn is_failed(&self) -> bool {
        matches!(self, Status::Failed(_))
    }

    /// Get error message if failed
    pub fn error(&self) -> Option<&str> {
        match self {
            Status::Failed(msg) => Some(msg),
            _ => None,
        }
    }
}

impl Default for Status {
    fn default() -> Self {
        Status::Pending
    }
}