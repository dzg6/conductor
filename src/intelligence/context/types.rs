// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Data types for assembled context

use std::path::{Path, PathBuf};

/// Assembled context ready for agent consumption
#[derive(Debug, Clone)]
pub struct AssembledContext {
    /// Primary files most relevant to the task
    pub primary_files: Vec<FileContext>,

    /// Related files (dependencies, related modules)
    pub related_files: Vec<FileContext>,

    /// Relevant code patterns to follow
    pub patterns: Vec<PatternTemplate>,

    /// Estimated total tokens in context
    pub total_tokens: usize,
}

impl AssembledContext {
    /// Format context as a prompt string
    ///
    /// Creates a structured prompt with patterns, primary implementation,
    /// and related dependencies formatted for agent consumption.
    pub fn to_prompt(&self) -> String {
        let mut prompt = String::new();

        prompt.push_str("## Relevant Codebase Context\n\n");

        // Patterns first (if any)
        if !self.patterns.is_empty() {
            prompt.push_str("### Project Patterns\n\n");
            for pattern in &self.patterns {
                prompt.push_str(&format!(
                    "**{}**: {}\n```\n{}\n```\n\n",
                    pattern.name, pattern.description, pattern.code_example
                ));
            }
        }

        // Primary implementation files
        if !self.primary_files.is_empty() {
            prompt.push_str("### Main Implementation\n\n");
            for file in &self.primary_files {
                prompt.push_str(&format!(
                    "**{}** ({})\n```\n{}\n```\n\n",
                    file.path.display(),
                    file.purpose,
                    file.excerpt
                ));
            }
        }

        // Related dependencies
        if !self.related_files.is_empty() {
            prompt.push_str("### Related Dependencies\n\n");
            for file in &self.related_files {
                if file.symbols.is_empty() {
                    prompt.push_str(&format!(
                        "- **{}** ({})\n",
                        file.path.display(),
                        file.purpose
                    ));
                } else {
                    prompt.push_str(&format!(
                        "- **{}**: {}\n",
                        file.path.display(),
                        file.symbols.join(", ")
                    ));
                }
            }
            prompt.push('\n');
        }

        prompt
    }

    /// Get all file paths included in this context
    pub fn all_files(&self) -> Vec<&Path> {
        self.primary_files
            .iter()
            .chain(self.related_files.iter())
            .map(|f| f.path.as_path())
            .collect()
    }

    /// Check if context is empty
    pub fn is_empty(&self) -> bool {
        self.primary_files.is_empty() && self.related_files.is_empty()
    }
}

/// Context for a single file
#[derive(Debug, Clone)]
pub struct FileContext {
    /// File path
    pub path: PathBuf,

    /// Excerpt or full content
    pub excerpt: String,

    /// Line range of excerpt (start, end)
    pub line_range: (usize, usize),

    /// File purpose description
    pub purpose: String,

    /// Key symbols (functions, types) in this file
    pub symbols: Vec<String>,

    /// Relevance score for this file
    pub relevance_score: f64,
}

/// Code pattern template
#[derive(Debug, Clone)]
pub struct PatternTemplate {
    /// Pattern name
    pub name: String,

    /// Description of when to use this pattern
    pub description: String,

    /// Example code demonstrating the pattern
    pub code_example: String,

    /// When to use this pattern
    pub when_to_use: String,
}