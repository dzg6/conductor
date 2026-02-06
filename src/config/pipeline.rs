// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Pipeline definitions
//!
//! Pipelines are named, reusable tool chains defined in TOML.
//! They live in `.conductor/pipelines/`

#![allow(dead_code)]

use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;
use tracing::debug;

/// A named pipeline (reusable tool chain)
#[derive(Debug, Clone, Deserialize)]
pub struct Pipeline {
    /// Pipeline name (derived from filename if not specified)
    #[serde(default)]
    pub name: String,

    /// Human-readable description
    #[serde(default)]
    pub description: String,

    /// Steps in the pipeline
    #[serde(default)]
    pub steps: Vec<PipelineStep>,

    /// Patterns that trigger this pipeline (optional - can also be referenced from routing)
    #[serde(default)]
    pub patterns: Vec<String>,

    /// Priority when matching patterns
    #[serde(default)]
    pub priority: i32,
}

/// A single step in a pipeline
#[derive(Debug, Clone, Deserialize)]
pub struct PipelineStep {
    /// Tool to execute
    pub tool: String,

    /// Whether this tool's output becomes context for subsequent steps
    #[serde(default)]
    pub as_context: bool,

    /// Optional prompt template (overrides user prompt)
    #[serde(default)]
    pub prompt_template: Option<String>,

    /// Additional arguments for the tool
    #[serde(default)]
    pub args: HashMap<String, String>,

    /// Condition for running this step (simple expression)
    #[serde(default)]
    pub condition: Option<String>,
}

impl Pipeline {
    /// Load a pipeline from a TOML file
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path = path.as_ref();
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read pipeline: {}", path.display()))?;

        let mut pipeline: Self = toml::from_str(&content)
            .with_context(|| format!("Failed to parse pipeline: {}", path.display()))?;

        // Use filename as name if not specified
        if pipeline.name.is_empty() {
            if let Some(stem) = path.file_stem() {
                pipeline.name = stem.to_string_lossy().to_string();
            }
        }

        Ok(pipeline)
    }

    /// Load all pipelines from a directory
    pub fn load_all<P: AsRef<Path>>(dir: P) -> Result<Vec<Self>> {
        let dir = dir.as_ref();

        if !dir.exists() {
            return Ok(vec![]);
        }

        let mut pipelines = Vec::new();

        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.extension().map(|e| e == "toml").unwrap_or(false) {
                debug!(path = %path.display(), "Loading pipeline");
                match Self::load(&path) {
                    Ok(pipeline) => pipelines.push(pipeline),
                    Err(e) => {
                        tracing::warn!(
                            path = %path.display(),
                            error = %e,
                            "Failed to load pipeline"
                        );
                    }
                }
            }
        }

        Ok(pipelines)
    }

    /// Get tool names for this pipeline
    pub fn tool_chain(&self) -> Vec<String> {
        self.steps.iter().map(|s| s.tool.clone()).collect()
    }

    /// Get indices of context-providing steps
    pub fn context_step_indices(&self) -> Vec<usize> {
        self.steps
            .iter()
            .enumerate()
            .filter(|(_, s)| s.as_context)
            .map(|(i, _)| i)
            .collect()
    }

    /// Check if this is a pipeline (has context steps)
    pub fn is_pipeline(&self) -> bool {
        self.steps.iter().any(|s| s.as_context)
    }
}