// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Routing component
//!
//! Stores the routing decision for a task - which rules matched and what tool chain to use.

/// Routing information for a task
#[derive(Debug, Clone)]
pub struct Routing {
    /// The tool chain to execute
    pub tool_chain: Vec<String>,

    /// The pattern that matched (if any)
    pub matched_pattern: Option<String>,

    /// Whether this is using the default chain (no rule matched)
    pub is_default: bool,

    /// Priority of the matched rule
    pub priority: i32,

    /// Whether this is a pipeline (context flows between tools)
    pub is_pipeline: bool,

    /// Indices of tools that contribute to context (for pipelines)
    pub context_tool_indices: Vec<usize>,

    /// Description of the matched rule
    pub description: Option<String>,

    /// Prompt templates for each step (from pipeline definition)
    /// None or empty entries use the original user prompt
    pub prompt_templates: Vec<Option<String>>,
}

impl Routing {
    /// Create routing from a match result
    pub fn from_match(
        tool_chain: Vec<String>,
        matched_pattern: Option<String>,
        is_default: bool,
    ) -> Self {
        Self {
            tool_chain,
            matched_pattern,
            is_default,
            priority: 0,
            is_pipeline: false,
            context_tool_indices: vec![],
            description: None,
            prompt_templates: vec![],
        }
    }

    /// Create routing with pipeline info
    pub fn with_pipeline(
        mut self,
        is_pipeline: bool,
        context_tool_indices: Vec<usize>,
    ) -> Self {
        self.is_pipeline = is_pipeline;
        self.context_tool_indices = context_tool_indices;
        self
    }

    /// Create routing with description
    pub fn with_description(mut self, description: Option<String>) -> Self {
        self.description = description;
        self
    }

    /// Create routing with priority
    pub fn with_priority(mut self, priority: i32) -> Self {
        self.priority = priority;
        self
    }

    /// Create routing with prompt templates
    pub fn with_prompt_templates(mut self, templates: Vec<Option<String>>) -> Self {
        self.prompt_templates = templates;
        self
    }

    /// Get prompt template for a specific step index
    pub fn get_prompt_template(&self, idx: usize) -> Option<&str> {
        self.prompt_templates.get(idx).and_then(|t| t.as_deref())
    }

    /// Check if any tools are in the chain
    pub fn has_tools(&self) -> bool {
        !self.tool_chain.is_empty()
    }

    /// Check if a tool index should contribute to context
    pub fn is_context_tool(&self, idx: usize) -> bool {
        self.context_tool_indices.contains(&idx)
    }
}

impl Default for Routing {
    fn default() -> Self {
        Self {
            tool_chain: Vec::new(),
            matched_pattern: None,
            is_default: true,
            priority: 0,
            is_pipeline: false,
            context_tool_indices: vec![],
            description: None,
            prompt_templates: vec![],
        }
    }
}