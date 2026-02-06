// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Tool system - minimal core
//!
//! Conductor provides only the Tool trait and external tool execution.
//! All actual tools are defined externally via `.conductor/tools.toml`.

mod registry;

#[allow(unused_imports)]
pub use registry::{ExternalToolConfig, ToolInfo, ToolManifest, ToolRegistry};

use anyhow::Result;

/// Context passed to tools during execution
#[derive(Clone)]
pub struct ToolContext {
    /// The original user prompt
    pub prompt: String,

    /// Accumulated context from previous tools in a pipeline
    pub pipeline_context: Option<String>,
}

impl ToolContext {
    /// Create a new context with just a prompt
    pub fn new(prompt: impl Into<String>) -> Self {
        Self {
            prompt: prompt.into(),
            pipeline_context: None,
        }
    }

    /// Add pipeline context from a previous tool's output
    pub fn with_pipeline_context(mut self, context: impl Into<String>) -> Self {
        self.pipeline_context = Some(context.into());
        self
    }

    /// Get the full context (prompt + pipeline context) for an agent
    pub fn full_context(&self) -> String {
        match &self.pipeline_context {
            Some(ctx) => format!(
                "Context from previous steps:\n{}\n\n---\n\nUser request: {}",
                ctx, self.prompt
            ),
            None => self.prompt.clone(),
        }
    }
}

/// Result returned by tool execution
pub struct ToolResult {
    pub output: String,
    pub success: bool,
}

/// Trait that all tools must implement
///
/// Implement this trait to create custom tools that can be registered
/// with the Conductor runtime.
pub trait Tool: Send + Sync {
    /// Unique identifier for this tool
    fn name(&self) -> &str;

    /// Human-readable description
    fn description(&self) -> &str;

    /// Execute the tool with the given context
    fn execute(&self, ctx: &ToolContext) -> Result<ToolResult>;
}