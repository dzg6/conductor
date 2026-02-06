// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Context component
//!
//! Captures the execution context for a task - where it's running, project info, etc.

use crate::systems::FsContext;
use std::path::PathBuf;

/// Execution context for a task
#[derive(Debug, Clone)]
pub struct Context {
    /// The original prompt
    pub prompt: String,

    /// Working directory where the task was invoked
    pub pwd: PathBuf,

    /// Project root (directory containing .conductor)
    pub project_root: Option<PathBuf>,

    /// Path to .conductor directory
    pub conductor_dir: Option<PathBuf>,

    /// Additional metadata
    pub metadata: std::collections::HashMap<String, String>,
}

impl Context {
    /// Create a new context from prompt and filesystem context
    pub fn from_fs_context(prompt: impl Into<String>, fs_ctx: &FsContext) -> Self {
        Self {
            prompt: prompt.into(),
            pwd: fs_ctx.pwd().to_path_buf(),
            project_root: fs_ctx.project_root(),
            conductor_dir: fs_ctx.conductor_dir().map(|p| p.to_path_buf()),
            metadata: std::collections::HashMap::new(),
        }
    }

    /// Add metadata to the context
    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }

    /// Check if we're in a conductor-initialized project
    pub fn is_initialized(&self) -> bool {
        self.conductor_dir.is_some()
    }
}