// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Tool registry with external tool discovery
//!
//! Tools are loaded from `.conductor/tools.toml` - no built-in tools.
//! This keeps the Conductor core minimal and pluggable.

#![allow(dead_code)]

use super::{Tool, ToolContext, ToolResult};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use tracing::{debug, info, warn};

/// Tool manifest loaded from `.conductor/tools.toml`
#[derive(Debug, Deserialize, Default)]
pub struct ToolManifest {
    /// External tools (executables, scripts)
    #[serde(default)]
    pub tools: Vec<ExternalToolConfig>,
}

/// Configuration for an external tool
#[derive(Debug, Clone, Deserialize)]
pub struct ExternalToolConfig {
    /// Tool name (identifier used in routing)
    pub name: String,

    /// Description of what the tool does
    #[serde(default)]
    pub description: String,

    /// Path to executable (absolute or relative to .conductor)
    pub executable: String,

    /// Arguments to pass before the prompt
    #[serde(default)]
    pub args: Vec<String>,

    /// Whether to pass prompt as argument (default: true)
    #[serde(default = "default_true")]
    pub pass_prompt: bool,

    /// Whether to pass pipeline context via stdin
    #[serde(default)]
    pub stdin_context: bool,

    /// Environment variables to set
    #[serde(default)]
    pub env: HashMap<String, String>,
}

fn default_true() -> bool {
    true
}

impl ToolManifest {
    /// Load manifest from `.conductor/tools.toml`
    pub fn load_from_conductor_dir() -> Result<Self> {
        let cwd = std::env::current_dir()?;
        let manifest_path = cwd.join(".conductor").join("tools.toml");

        if manifest_path.exists() {
            Self::load(&manifest_path)
        } else {
            debug!("No tools.toml found, no tools available");
            Ok(Self::default())
        }
    }

    /// Load manifest from a specific path
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path = path.as_ref();
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read tool manifest: {}", path.display()))?;

        toml::from_str(&content)
            .with_context(|| format!("Failed to parse tool manifest: {}", path.display()))
    }
}

/// Registry of available tools
pub struct ToolRegistry {
    tools: HashMap<String, Box<dyn Tool>>,
}

impl ToolRegistry {
    /// Create an empty registry
    pub fn new() -> Self {
        Self {
            tools: HashMap::new(),
        }
    }

    /// Create registry from manifest
    pub fn from_manifest(manifest: &ToolManifest) -> Self {
        let mut registry = Self::new();

        for config in &manifest.tools {
            debug!(tool = %config.name, executable = %config.executable, "Registering tool");
            let tool = ExternalTool::new(config.clone());
            registry.tools.insert(config.name.clone(), Box::new(tool));
        }

        registry
    }

    /// Load registry from `.conductor/tools.toml`
    pub fn discover() -> Result<Self> {
        let manifest = ToolManifest::load_from_conductor_dir()?;
        info!(tool_count = manifest.tools.len(), "Tool discovery complete");
        Ok(Self::from_manifest(&manifest))
    }

    /// Register a tool manually (for plugins/extensions)
    pub fn register<T: Tool + 'static>(&mut self, tool: T) {
        self.tools.insert(tool.name().to_string(), Box::new(tool));
    }

    /// Get a tool by name
    pub fn get(&self, name: &str) -> Option<&dyn Tool> {
        self.tools.get(name).map(|t| t.as_ref())
    }

    /// Check if a tool exists
    pub fn has(&self, name: &str) -> bool {
        self.tools.contains_key(name)
    }

    /// List all registered tool names
    pub fn list(&self) -> Vec<&str> {
        self.tools.keys().map(|s| s.as_str()).collect()
    }

    /// Get detailed info about all tools
    pub fn list_detailed(&self) -> Vec<ToolInfo> {
        self.tools
            .iter()
            .map(|(name, tool)| ToolInfo {
                name: name.clone(),
                description: tool.description().to_string(),
            })
            .collect()
    }

    /// Number of registered tools
    pub fn len(&self) -> usize {
        self.tools.len()
    }

    /// Check if registry is empty
    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }
}

impl Default for ToolRegistry {
    fn default() -> Self {
        Self::discover().unwrap_or_else(|e| {
            warn!(error = %e, "Tool discovery failed");
            Self::new()
        })
    }
}

/// Information about a registered tool
#[derive(Debug)]
pub struct ToolInfo {
    pub name: String,
    pub description: String,
}

/// An external tool that runs an executable
pub struct ExternalTool {
    config: ExternalToolConfig,
}

impl ExternalTool {
    pub fn new(config: ExternalToolConfig) -> Self {
        Self { config }
    }

    fn resolve_executable(&self) -> PathBuf {
        let path = PathBuf::from(&self.config.executable);
        if path.is_absolute() {
            path
        } else {
            // Try relative to .conductor directory first
            let cwd = std::env::current_dir().unwrap_or_default();
            let conductor_path = cwd.join(".conductor").join(&self.config.executable);
            if conductor_path.exists() {
                conductor_path
            } else {
                // Try relative to pwd
                let pwd_path = cwd.join(&self.config.executable);
                if pwd_path.exists() {
                    pwd_path
                } else {
                    // Fall back to PATH lookup
                    path
                }
            }
        }
    }
}

impl Tool for ExternalTool {
    fn name(&self) -> &str {
        &self.config.name
    }

    fn description(&self) -> &str {
        &self.config.description
    }

    fn execute(&self, ctx: &ToolContext) -> Result<ToolResult> {
        let executable = self.resolve_executable();
        debug!(
            tool = self.name(),
            executable = %executable.display(),
            "Executing external tool"
        );

        let mut cmd = Command::new(&executable);

        // Add configured args
        for arg in &self.config.args {
            cmd.arg(arg);
        }

        // Add prompt as argument if configured
        if self.config.pass_prompt {
            cmd.arg(ctx.full_context());
        }

        // Set environment variables
        for (key, value) in &self.config.env {
            cmd.env(key, value);
        }

        // Execute
        let output = cmd
            .output()
            .with_context(|| format!("Failed to execute: {}", executable.display()))?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let success = output.status.success();

        let result_output = if success {
            stdout.to_string()
        } else {
            format!(
                "Exit code: {:?}\nstdout: {}\nstderr: {}",
                output.status.code(),
                stdout,
                stderr
            )
        };

        Ok(ToolResult {
            output: result_output,
            success,
        })
    }
}

// ExternalTool is Send + Sync because it only holds config data
unsafe impl Send for ExternalTool {}
unsafe impl Sync for ExternalTool {}