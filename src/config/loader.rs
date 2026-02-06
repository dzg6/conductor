// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Configuration loader
//!
//! Loads all project configuration from `.conductor/`

#![allow(dead_code)]

use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use tracing::{debug, info};

/// Root conductor configuration
#[derive(Debug, Deserialize, Default)]
pub struct ConductorConfig {
    /// Context window settings
    #[serde(default)]
    pub context: ContextConfig,

    /// Logging settings
    #[serde(default)]
    pub logging: LoggingConfig,

    /// Execution settings
    #[serde(default)]
    pub execution: ExecutionConfig,
}

/// Context window configuration
#[derive(Debug, Deserialize)]
pub struct ContextConfig {
    /// Maximum tokens for context window
    #[serde(default = "default_max_tokens")]
    pub max_tokens: usize,

    /// Default priority for user prompts
    #[serde(default = "default_prompt_priority")]
    pub prompt_priority: i32,

    /// Default priority for file content
    #[serde(default = "default_file_priority")]
    pub file_priority: i32,
}

fn default_max_tokens() -> usize {
    128_000
}
fn default_prompt_priority() -> i32 {
    100
}
fn default_file_priority() -> i32 {
    50
}

impl Default for ContextConfig {
    fn default() -> Self {
        Self {
            max_tokens: default_max_tokens(),
            prompt_priority: default_prompt_priority(),
            file_priority: default_file_priority(),
        }
    }
}

/// Logging configuration
#[derive(Debug, Deserialize)]
pub struct LoggingConfig {
    /// Default log level
    #[serde(default = "default_log_level")]
    pub level: String,

    /// Log to file
    #[serde(default)]
    pub log_file: Option<String>,
}

fn default_log_level() -> String {
    "warn".to_string()
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: default_log_level(),
            log_file: None,
        }
    }
}

/// Execution configuration
#[derive(Debug, Deserialize)]
pub struct ExecutionConfig {
    /// Timeout for tool execution (seconds)
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,

    /// Maximum concurrent tasks
    #[serde(default = "default_max_concurrent")]
    pub max_concurrent: usize,

    /// Continue on tool failure
    #[serde(default)]
    pub continue_on_error: bool,
}

fn default_timeout() -> u64 {
    300
}
fn default_max_concurrent() -> usize {
    1
}

impl Default for ExecutionConfig {
    fn default() -> Self {
        Self {
            timeout_secs: default_timeout(),
            max_concurrent: default_max_concurrent(),
            continue_on_error: false,
        }
    }
}

impl ConductorConfig {
    /// Load from a TOML file
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path = path.as_ref();
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read config: {}", path.display()))?;

        toml::from_str(&content)
            .with_context(|| format!("Failed to parse config: {}", path.display()))
    }

    /// Load from .conductor/config.toml or use defaults
    pub fn load_from_conductor_dir() -> Result<Self> {
        let cwd = std::env::current_dir()?;
        let config_path = cwd.join(".conductor").join("config.toml");

        if config_path.exists() {
            debug!(path = %config_path.display(), "Loading conductor config");
            Self::load(&config_path)
        } else {
            debug!("No config.toml found, using defaults");
            Ok(Self::default())
        }
    }
}

/// Complete project configuration (all loaded configs)
#[derive(Debug)]
pub struct ProjectConfig {
    /// Path to .conductor directory
    pub conductor_dir: PathBuf,

    /// Core config
    pub config: ConductorConfig,

    /// Available pipelines (loaded from pipelines/)
    pub pipelines: Vec<super::Pipeline>,
}

impl ProjectConfig {
    /// Load all project configuration from .conductor/
    pub fn load() -> Result<Option<Self>> {
        let cwd = std::env::current_dir()?;
        let conductor_dir = cwd.join(".conductor");

        if !conductor_dir.exists() {
            return Ok(None);
        }

        info!(path = %conductor_dir.display(), "Loading project configuration");

        // Load core config
        let config = ConductorConfig::load_from_conductor_dir()?;

        // Load pipelines
        let pipelines = super::Pipeline::load_all(&conductor_dir.join("pipelines"))?;
        debug!(count = pipelines.len(), "Loaded pipelines");

        Ok(Some(Self {
            conductor_dir,
            config,
            pipelines,
        }))
    }

    /// Get a pipeline by name
    pub fn get_pipeline(&self, name: &str) -> Option<&super::Pipeline> {
        self.pipelines.iter().find(|p| p.name == name)
    }
}