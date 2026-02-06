// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Routing configuration types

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
#[derive(Debug, Deserialize)]
pub struct Rule {
    /// Patterns to match against the prompt
    pub patterns: Vec<String>,

    /// Tool chain to execute when matched
    pub tool_chain: Vec<String>,

    /// Optional priority (higher = checked first)
    #[serde(default)]
    pub priority: i32,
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