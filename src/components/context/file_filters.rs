// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! File filtering component
//!
//! Controls which files are included/excluded from context gathering.

/// File filtering rules
///
/// Patterns use glob syntax (e.g., "*.rs", "tests/**", "!vendor/*").
#[derive(Debug, Clone)]
pub struct FileFilters {
    /// Glob patterns for files to include
    /// Empty = include all files
    pub include_patterns: Vec<String>,

    /// Glob patterns for files to exclude
    /// Applied after include patterns
    pub exclude_patterns: Vec<String>,

    /// Maximum file size in KB to include
    /// Files larger than this are skipped
    pub max_file_size_kb: usize,
}

impl Default for FileFilters {
    fn default() -> Self {
        Self {
            include_patterns: vec![
                "*.rs".to_string(),
                "*.ts".to_string(),
                "*.tsx".to_string(),
                "*.js".to_string(),
                "*.py".to_string(),
                "*.go".to_string(),
                "*.toml".to_string(),
                "*.md".to_string(),
            ],
            exclude_patterns: vec![
                "target/**".to_string(),
                "node_modules/**".to_string(),
                "dist/**".to_string(),
                ".git/**".to_string(),
                "*.lock".to_string(),
                "*.min.js".to_string(),
            ],
            max_file_size_kb: 500, // Skip files > 500KB
        }
    }
}

impl FileFilters {
    /// Create filters for Rust projects
    pub fn rust() -> Self {
        Self {
            include_patterns: vec![
                "*.rs".to_string(),
                "Cargo.toml".to_string(),
            ],
            exclude_patterns: vec![
                "target/**".to_string(),
            ],
            max_file_size_kb: 500,
        }
    }

    /// Create filters for TypeScript/JavaScript projects
    pub fn typescript() -> Self {
        Self {
            include_patterns: vec![
                "*.ts".to_string(),
                "*.tsx".to_string(),
                "*.js".to_string(),
                "*.jsx".to_string(),
                "package.json".to_string(),
            ],
            exclude_patterns: vec![
                "node_modules/**".to_string(),
                "dist/**".to_string(),
                "*.min.js".to_string(),
            ],
            max_file_size_kb: 500,
        }
    }

    /// Create filters for Python projects
    pub fn python() -> Self {
        Self {
            include_patterns: vec![
                "*.py".to_string(),
                "requirements.txt".to_string(),
                "pyproject.toml".to_string(),
            ],
            exclude_patterns: vec![
                "__pycache__/**".to_string(),
                ".venv/**".to_string(),
                "venv/**".to_string(),
            ],
            max_file_size_kb: 500,
        }
    }

    /// Include only test files
    pub fn tests_only() -> Self {
        Self {
            include_patterns: vec![
                "**/test_*.rs".to_string(),
                "**/tests/**".to_string(),
                "**/*_test.rs".to_string(),
                "**/*.test.ts".to_string(),
                "**/test_*.py".to_string(),
            ],
            exclude_patterns: vec![],
            max_file_size_kb: 500,
        }
    }

    /// Add an include pattern
    pub fn include(mut self, pattern: impl Into<String>) -> Self {
        self.include_patterns.push(pattern.into());
        self
    }

    /// Add an exclude pattern
    pub fn exclude(mut self, pattern: impl Into<String>) -> Self {
        self.exclude_patterns.push(pattern.into());
        self
    }
}