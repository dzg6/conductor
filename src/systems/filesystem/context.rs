// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Filesystem context - tracks pwd and provides path resolution

#![allow(dead_code)] // Methods available for future tool use

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

/// Filesystem context that captures where the CLI was invoked
#[derive(Debug, Clone)]
pub struct FsContext {
    /// The working directory where conductor was invoked
    pwd: PathBuf,

    /// Path to the conductor binary itself
    binary_path: PathBuf,

    /// Path to the conductor config directory (.conductor)
    conductor_dir: Option<PathBuf>,
}

impl FsContext {
    /// Create a new FsContext capturing the current environment
    pub fn capture() -> Result<Self> {
        let pwd = std::env::current_dir()
            .context("Failed to get current working directory")?;

        let binary_path = std::env::current_exe()
            .context("Failed to get conductor binary path")?;

        // Look for .conductor directory starting from pwd, walking up
        let conductor_dir = Self::find_conductor_dir(&pwd);

        Ok(Self {
            pwd,
            binary_path,
            conductor_dir,
        })
    }

    /// The directory where the CLI was invoked (pwd)
    pub fn pwd(&self) -> &Path {
        &self.pwd
    }

    /// The path to the conductor binary
    pub fn binary_path(&self) -> &Path {
        &self.binary_path
    }

    /// The directory containing the conductor binary
    pub fn binary_dir(&self) -> Option<&Path> {
        self.binary_path.parent()
    }

    /// The .conductor config directory (if found)
    pub fn conductor_dir(&self) -> Option<&Path> {
        self.conductor_dir.as_deref()
    }

    /// Whether we're in a conductor-initialized project
    pub fn is_initialized(&self) -> bool {
        self.conductor_dir.is_some()
    }

    /// Resolve a path relative to pwd
    pub fn resolve(&self, path: impl AsRef<Path>) -> PathBuf {
        let path = path.as_ref();
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.pwd.join(path)
        }
    }

    /// Resolve a path relative to the .conductor directory
    pub fn resolve_conductor(&self, path: impl AsRef<Path>) -> Option<PathBuf> {
        self.conductor_dir.as_ref().map(|dir| dir.join(path.as_ref()))
    }

    /// Get relative path from pwd to the given absolute path
    pub fn relative_to_pwd(&self, path: impl AsRef<Path>) -> PathBuf {
        let path = path.as_ref();
        if let Ok(rel) = path.strip_prefix(&self.pwd) {
            rel.to_path_buf()
        } else {
            path.to_path_buf()
        }
    }

    /// Find .conductor directory by walking up from start_dir
    fn find_conductor_dir(start_dir: &Path) -> Option<PathBuf> {
        let mut current = start_dir.to_path_buf();

        loop {
            let conductor_path = current.join(".conductor");
            if conductor_path.is_dir() {
                return Some(conductor_path);
            }

            if !current.pop() {
                break;
            }
        }

        None
    }

    /// Get project root (parent of .conductor directory)
    pub fn project_root(&self) -> Option<PathBuf> {
        self.conductor_dir.as_ref()?.parent().map(|p| p.to_path_buf())
    }
}

impl Default for FsContext {
    fn default() -> Self {
        Self::capture().unwrap_or_else(|_| Self {
            pwd: PathBuf::from("."),
            binary_path: PathBuf::from("conductor"),
            conductor_dir: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_capture() {
        let ctx = FsContext::capture().unwrap();
        assert!(ctx.pwd().is_absolute());
        assert!(ctx.binary_path().is_absolute());
    }

    #[test]
    fn test_resolve() {
        let ctx = FsContext::capture().unwrap();
        let resolved = ctx.resolve("foo/bar.txt");
        assert!(resolved.is_absolute());
        assert!(resolved.ends_with("foo/bar.txt"));
    }
}