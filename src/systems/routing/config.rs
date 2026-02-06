// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Routing configuration types

#![allow(dead_code)]

use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::Path;

/// Root routing configuration loaded from TOML
#[derive(Debug, Deserialize)]
pub struct RoutingConfig {
    /// Default tool chain when no rules match
    #[serde(default)]
    pub default_chain: Vec<String>,

    /// Routing rules
    #[serde(default)]
    pub rules: Vec<Rule>,
}

/// A single routing rule
#[derive(Debug, Clone, Deserialize)]
pub struct Rule {
    /// Patterns to match against the prompt
    pub patterns: Vec<String>,

    /// Tool chain to execute when matched (simple mode)
    #[serde(default)]
    pub tool_chain: Vec<String>,

    /// Context tools to run first (their output becomes context for the agent)
    #[serde(default)]
    pub context_tools: Vec<String>,

    /// Agent tool to run with accumulated context
    #[serde(default)]
    pub agent: Option<String>,

    /// Reference a named pipeline (from pipelines/ folder)
    /// Can be either a boolean (true = use tool_chain as pipeline) or a string (pipeline name)
    #[serde(default)]
    pub pipeline: PipelineRef,

    /// Optional priority (higher = checked first)
    #[serde(default)]
    pub priority: i32,

    /// Description of what this rule does
    #[serde(default)]
    pub description: Option<String>,
}

/// Pipeline reference - either a boolean or a named reference
#[derive(Debug, Clone, Default)]
pub enum PipelineRef {
    /// No pipeline reference
    #[default]
    None,
    /// Use tool_chain as pipeline (context flows between tools)
    Enabled,
    /// Reference a named pipeline from pipelines/ folder
    Named(String),
}

impl<'de> Deserialize<'de> for PipelineRef {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        use serde::de::{self, Visitor};

        struct PipelineRefVisitor;

        impl<'de> Visitor<'de> for PipelineRefVisitor {
            type Value = PipelineRef;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a boolean or pipeline name string")
            }

            fn visit_bool<E: de::Error>(self, v: bool) -> std::result::Result<PipelineRef, E> {
                Ok(if v { PipelineRef::Enabled } else { PipelineRef::None })
            }

            fn visit_str<E: de::Error>(self, v: &str) -> std::result::Result<PipelineRef, E> {
                Ok(PipelineRef::Named(v.to_string()))
            }

            fn visit_string<E: de::Error>(self, v: String) -> std::result::Result<PipelineRef, E> {
                Ok(PipelineRef::Named(v))
            }
        }

        deserializer.deserialize_any(PipelineRefVisitor)
    }
}

impl Rule {
    /// Check if this rule uses pipeline mode
    pub fn is_pipeline(&self) -> bool {
        matches!(self.pipeline, PipelineRef::Enabled | PipelineRef::Named(_))
            || !self.context_tools.is_empty()
            || self.agent.is_some()
    }

    /// Get the pipeline name if this rule references a named pipeline
    pub fn pipeline_name(&self) -> Option<&str> {
        match &self.pipeline {
            PipelineRef::Named(name) => Some(name),
            _ => None,
        }
    }

    /// Get the effective tool chain (combines context_tools + agent for pipelines)
    /// Note: For named pipelines, caller should load the pipeline definition
    pub fn effective_tool_chain(&self) -> Vec<String> {
        if !self.context_tools.is_empty() || self.agent.is_some() {
            let mut chain = self.context_tools.clone();
            if let Some(ref agent) = self.agent {
                chain.push(agent.clone());
            }
            chain
        } else {
            self.tool_chain.clone()
        }
    }

    /// Get context tool indices (tools whose output should be accumulated)
    pub fn context_tool_indices(&self) -> Vec<usize> {
        if !self.context_tools.is_empty() {
            (0..self.context_tools.len()).collect()
        } else if matches!(self.pipeline, PipelineRef::Enabled) {
            // In pipeline mode, all tools except the last pass context
            let chain_len = self.tool_chain.len();
            if chain_len > 1 {
                (0..chain_len - 1).collect()
            } else {
                vec![]
            }
        } else {
            vec![]
        }
    }
}

impl RoutingConfig {
    /// Load routing config from a TOML file
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path = path.as_ref();
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read routing config: {}", path.display()))?;

        toml::from_str(&content)
            .with_context(|| format!("Failed to parse routing config: {}", path.display()))
    }

    /// Load from the .conductor directory in the current working directory
    pub fn load_from_conductor_dir() -> Result<Self> {
        let cwd = std::env::current_dir()?;
        let config_path = cwd.join(".conductor").join("routing.toml");

        if config_path.exists() {
            Self::load(&config_path)
        } else {
            // Return empty config if no routing file exists
            Ok(Self {
                default_chain: vec![],
                rules: vec![],
            })
        }
    }
}

impl Default for RoutingConfig {
    fn default() -> Self {
        Self {
            default_chain: vec![],
            rules: vec![],
        }
    }
}