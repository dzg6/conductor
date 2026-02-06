// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Search strategy component
//!
//! Controls how files are discovered and matched for context.

/// Search strategy configuration
///
/// Controls which search methods are used and their parameters.
#[derive(Debug, Clone)]
pub struct SearchStrategy {
    /// Use semantic (embedding-based) search
    pub semantic_search: bool,

    /// Use keyword/TF-IDF search
    pub keyword_search: bool,

    /// Traverse dependencies of matched files
    pub dependency_traversal: bool,

    /// Minimum relevance score threshold (0.0-1.0)
    pub min_relevance: f64,

    /// Boost score for recently modified files
    pub recency_boost: bool,
}

impl Default for SearchStrategy {
    fn default() -> Self {
        Self {
            semantic_search: true,
            keyword_search: true,
            dependency_traversal: true,
            min_relevance: 0.1,
            recency_boost: true,
        }
    }
}

impl SearchStrategy {
    /// Create a fast keyword-only strategy
    pub fn keyword_only() -> Self {
        Self {
            semantic_search: false,
            keyword_search: true,
            dependency_traversal: false,
            min_relevance: 0.2,
            recency_boost: false,
        }
    }

    /// Create a thorough strategy (all methods)
    pub fn thorough() -> Self {
        Self {
            semantic_search: true,
            keyword_search: true,
            dependency_traversal: true,
            min_relevance: 0.05, // Lower threshold to capture more
            recency_boost: true,
        }
    }

    /// Create a semantic-focused strategy
    pub fn semantic_focused() -> Self {
        Self {
            semantic_search: true,
            keyword_search: false,
            dependency_traversal: true,
            min_relevance: 0.15,
            recency_boost: false,
        }
    }

    /// Check if any search method is enabled
    pub fn has_any_search(&self) -> bool {
        self.semantic_search || self.keyword_search
    }
}