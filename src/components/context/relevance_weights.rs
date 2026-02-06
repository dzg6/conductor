// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Relevance scoring weights component
//!
//! Controls how different factors contribute to file relevance scoring.

/// Weights for relevance scoring factors
///
/// All weights should sum to 1.0 for normalized scoring.
/// Adjust these to tune what kinds of files get prioritized.
#[derive(Debug, Clone)]
pub struct RelevanceWeights {
    /// Weight for keyword matching (TF-IDF)
    /// Higher = prioritize files with matching keywords
    pub keyword: f64,

    /// Weight for file purpose matching
    /// Higher = prioritize files matching expected purpose (Source, Test, etc.)
    pub purpose: f64,

    /// Weight for recency
    /// Higher = prioritize recently modified files
    pub recency: f64,

    /// Weight for dependency relationships
    /// Higher = prioritize files that are dependencies of primary matches
    pub dependency: f64,
}

impl Default for RelevanceWeights {
    fn default() -> Self {
        Self {
            keyword: 0.4,
            purpose: 0.2,
            recency: 0.2,
            dependency: 0.2,
        }
    }
}

impl RelevanceWeights {
    /// Create weights optimized for code exploration
    pub fn exploration() -> Self {
        Self {
            keyword: 0.5,
            purpose: 0.1,
            recency: 0.1,
            dependency: 0.3,
        }
    }

    /// Create weights optimized for bug fixing (recent changes matter more)
    pub fn bug_fix() -> Self {
        Self {
            keyword: 0.3,
            purpose: 0.2,
            recency: 0.4,
            dependency: 0.1,
        }
    }

    /// Create weights optimized for test writing
    pub fn testing() -> Self {
        Self {
            keyword: 0.4,
            purpose: 0.4, // Strongly prefer test files
            recency: 0.1,
            dependency: 0.1,
        }
    }

    /// Validate weights sum to approximately 1.0
    pub fn is_normalized(&self) -> bool {
        let sum = self.keyword + self.purpose + self.recency + self.dependency;
        (sum - 1.0).abs() < 0.01
    }

    /// Normalize weights to sum to 1.0
    pub fn normalize(&mut self) {
        let sum = self.keyword + self.purpose + self.recency + self.dependency;
        if sum > 0.0 {
            self.keyword /= sum;
            self.purpose /= sum;
            self.recency /= sum;
            self.dependency /= sum;
        }
    }
}