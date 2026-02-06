// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Filesystem operations - pwd-aware file I/O

#![allow(dead_code)] // API available for future tool use

use super::FsContext;
use anyhow::{Context, Result};
use std::path::Path;

/// Filesystem operations bound to an FsContext
pub struct FsOps {
    ctx: FsContext,
}

impl FsOps {
    pub fn new(ctx: FsContext) -> Self {
        Self { ctx }
    }

    /// Get the underlying context
    pub fn context(&self) -> &FsContext {
        &self.ctx
    }

    /// Read a file (path relative to pwd)
    pub fn read(&self, path: impl AsRef<Path>) -> Result<String> {
        let abs_path = self.ctx.resolve(&path);
        std::fs::read_to_string(&abs_path)
            .with_context(|| format!("Failed to read file: {}", abs_path.display()))
    }

    /// Read file as bytes (path relative to pwd)
    pub fn read_bytes(&self, path: impl AsRef<Path>) -> Result<Vec<u8>> {
        let abs_path = self.ctx.resolve(&path);
        std::fs::read(&abs_path)
            .with_context(|| format!("Failed to read file: {}", abs_path.display()))
    }

    /// Write a file (path relative to pwd)
    pub fn write(&self, path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> Result<()> {
        let abs_path = self.ctx.resolve(&path);

        // Create parent directories if needed
        if let Some(parent) = abs_path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create directories: {}", parent.display()))?;
        }

        std::fs::write(&abs_path, contents)
            .with_context(|| format!("Failed to write file: {}", abs_path.display()))
    }

    /// Check if path exists (relative to pwd)
    pub fn exists(&self, path: impl AsRef<Path>) -> bool {
        self.ctx.resolve(&path).exists()
    }

    /// Check if path is a file (relative to pwd)
    pub fn is_file(&self, path: impl AsRef<Path>) -> bool {
        self.ctx.resolve(&path).is_file()
    }

    /// Check if path is a directory (relative to pwd)
    pub fn is_dir(&self, path: impl AsRef<Path>) -> bool {
        self.ctx.resolve(&path).is_dir()
    }

    /// List directory contents (relative to pwd)
    pub fn list_dir(&self, path: impl AsRef<Path>) -> Result<Vec<String>> {
        let abs_path = self.ctx.resolve(&path);
        let entries = std::fs::read_dir(&abs_path)
            .with_context(|| format!("Failed to list directory: {}", abs_path.display()))?;

        let mut names = Vec::new();
        for entry in entries {
            let entry = entry?;
            if let Some(name) = entry.file_name().to_str() {
                names.push(name.to_string());
            }
        }

        names.sort();
        Ok(names)
    }

    /// Create directory (relative to pwd)
    pub fn mkdir(&self, path: impl AsRef<Path>) -> Result<()> {
        let abs_path = self.ctx.resolve(&path);
        std::fs::create_dir_all(&abs_path)
            .with_context(|| format!("Failed to create directory: {}", abs_path.display()))
    }

    /// Delete file (relative to pwd)
    pub fn remove_file(&self, path: impl AsRef<Path>) -> Result<()> {
        let abs_path = self.ctx.resolve(&path);
        std::fs::remove_file(&abs_path)
            .with_context(|| format!("Failed to remove file: {}", abs_path.display()))
    }

    /// Delete directory recursively (relative to pwd)
    pub fn remove_dir(&self, path: impl AsRef<Path>) -> Result<()> {
        let abs_path = self.ctx.resolve(&path);
        std::fs::remove_dir_all(&abs_path)
            .with_context(|| format!("Failed to remove directory: {}", abs_path.display()))
    }

    /// Copy file (paths relative to pwd)
    pub fn copy(&self, from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<()> {
        let from_abs = self.ctx.resolve(&from);
        let to_abs = self.ctx.resolve(&to);

        // Create parent directories if needed
        if let Some(parent) = to_abs.parent() {
            std::fs::create_dir_all(parent)?;
        }

        std::fs::copy(&from_abs, &to_abs)
            .with_context(|| {
                format!(
                    "Failed to copy {} to {}",
                    from_abs.display(),
                    to_abs.display()
                )
            })?;

        Ok(())
    }

    /// Get absolute path (resolves relative to pwd)
    pub fn absolute(&self, path: impl AsRef<Path>) -> std::path::PathBuf {
        self.ctx.resolve(path)
    }

    /// Get relative path from pwd
    pub fn relative(&self, path: impl AsRef<Path>) -> std::path::PathBuf {
        self.ctx.relative_to_pwd(path)
    }
}

impl Default for FsOps {
    fn default() -> Self {
        Self::new(FsContext::default())
    }
}