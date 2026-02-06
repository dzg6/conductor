// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Token budget component
//!
//! Controls how much context can be gathered to fit within LLM limits.

/// Token budget constraints
///
/// These limits ensure context fits within LLM context windows
/// while providing the most relevant information.
#[derive(Debug, Clone)]
pub struct TokenBudget {
    /// Maximum total tokens for all context
    pub max_total_tokens: usize,

    /// Maximum tokens per individual file
    pub max_per_file_tokens: usize,

    /// Maximum number of primary (most relevant) files
    pub max_primary_files: usize,

    /// Maximum number of related (dependency) files
    pub max_related_files: usize,
}

impl Default for TokenBudget {
    fn default() -> Self {
        Self {
            max_total_tokens: 50_000,
            max_per_file_tokens: 2_000,
            max_primary_files: 5,
            max_related_files: 3,
        }
    }
}

impl TokenBudget {
    /// Create a minimal budget (for quick operations)
    pub fn minimal() -> Self {
        Self {
            max_total_tokens: 10_000,
            max_per_file_tokens: 500,
            max_primary_files: 2,
            max_related_files: 1,
        }
    }

    /// Create a generous budget (for complex tasks)
    pub fn generous() -> Self {
        Self {
            max_total_tokens: 100_000,
            max_per_file_tokens: 5_000,
            max_primary_files: 10,
            max_related_files: 5,
        }
    }

    /// Create a budget sized for a specific context window
    pub fn for_context_window(window_size: usize) -> Self {
        // Reserve 20% for prompt and response
        let available = (window_size as f64 * 0.8) as usize;

        Self {
            max_total_tokens: available,
            max_per_file_tokens: available / 10,
            max_primary_files: 8,
            max_related_files: 4,
        }
    }

    /// Estimate tokens from character count (rough: 4 chars = 1 token)
    pub fn estimate_tokens(text: &str) -> usize {
        text.len() / 4
    }

    /// Check if adding more content would exceed budget
    pub fn can_add(&self, current_tokens: usize, additional_tokens: usize) -> bool {
        current_tokens + additional_tokens <= self.max_total_tokens
    }

    /// Calculate remaining token budget
    pub fn remaining(&self, current_tokens: usize) -> usize {
        self.max_total_tokens.saturating_sub(current_tokens)
    }
}