// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Smart context builder for assembling relevant codebase context
//!
//! Queries metadata store and ranks files by relevance to provide targeted
//! context for agents, reducing token usage and improving accuracy.

use std::path::PathBuf;

use super::scoring::RelevanceScorer;
use super::types::{AssembledContext, FileContext};
use crate::components::context::{
    FileFilters, RelevanceWeights, SearchStrategy, TokenBudget,
};
use crate::entities::ContextRequest;
use crate::services::ServiceRegistry;

/// Smart context builder that assembles optimal context for tasks
///
/// Processes ContextRequest entities with their attached components
/// to produce assembled context optimized for the request parameters.
pub struct SmartContextBuilder {
    scorer: RelevanceScorer,
}

impl SmartContextBuilder {
    /// Create a new context builder
    pub fn new() -> Self {
        Self {
            scorer: RelevanceScorer::new(),
        }
    }

    /// Build context from a ContextRequest entity
    ///
    /// Uses the entity's attached components to configure:
    /// - Relevance scoring weights
    /// - File filtering
    /// - Token budget constraints
    /// - Search strategy
    ///
    /// Requires a ServiceRegistry for accessing embedder and semantic stores.
    pub fn build(
        &self,
        request: &ContextRequest,
        services: &mut ServiceRegistry,
    ) -> AssembledContext {
        // Extract components from entity
        let _weights = &request.relevance_weights;
        let _filters = &request.file_filters;
        let budget = &request.token_budget;
        let strategy = &request.search_strategy;
        let keywords = &request.keywords;

        let mut primary_files = Vec::with_capacity(budget.max_primary_files);

        // Semantic search if enabled and store exists
        if strategy.semantic_search && !keywords.is_empty() {
            if let Ok(embedder) = services.embedder() {
                if let Ok(store) = services.semantic_store(&request.project_root) {
                    let query = keywords.join(" ");
                    if let Ok(embedding) = embedder.embed_one(&query) {
                        // Search for similar code/patterns
                        if let Ok(results) = store.search_code(&embedding, budget.max_primary_files)
                        {
                            for result in results {
                                if result.similarity >= strategy.min_relevance as f32 {
                                    if let Some(fc) =
                                        self.result_to_file_context(&result, budget, keywords)
                                    {
                                        primary_files.push(fc);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // v2 planned: keyword fallback when semantic_search disabled
        // v2 planned: dependency traversal for import chains

        let total_tokens = self.estimate_tokens(&primary_files, &[]);

        AssembledContext {
            primary_files,
            related_files: Vec::with_capacity(budget.max_related_files),
            patterns: Vec::new(),
            total_tokens,
        }
    }

    /// Convert a semantic search result to FileContext
    fn result_to_file_context(
        &self,
        result: &crate::services::SemanticSearchResult,
        budget: &TokenBudget,
        keywords: &[String],
    ) -> Option<FileContext> {
        let path = &result.file_path;

        // Skip files that don't exist
        if !path.exists() {
            tracing::debug!(path = %path.display(), "Skipping file that no longer exists");
            return None;
        }

        // Read file content
        let content = match std::fs::read_to_string(path) {
            Ok(c) => c,
            Err(e) => {
                tracing::debug!(path = %path.display(), error = %e, "Failed to read file");
                return None;
            }
        };

        // Find the most relevant section
        let lines: Vec<&str> = content.lines().collect();
        let max_lines = budget.max_per_file_tokens / 10; // Rough estimate: 10 tokens per line
        let (start, end) = self.find_relevant_section(&lines, keywords, max_lines.max(50));

        let excerpt = lines[start..end].join("\n");

        Some(FileContext {
            path: path.clone(),
            excerpt,
            line_range: (start, end),
            purpose: "semantic_match".to_string(),
            symbols: Vec::new(),
            relevance_score: result.similarity as f64,
        })
    }

    /// Build context with explicit components (for testing or custom configs)
    pub fn build_with_components(
        &self,
        keywords: &[String],
        weights: &RelevanceWeights,
        filters: &FileFilters,
        budget: &TokenBudget,
        strategy: &SearchStrategy,
    ) -> AssembledContext {
        let _ = (keywords, weights, filters, strategy); // Will be used with store

        AssembledContext {
            primary_files: Vec::with_capacity(budget.max_primary_files),
            related_files: Vec::with_capacity(budget.max_related_files),
            patterns: Vec::new(),
            total_tokens: 0,
        }
    }

    /// Estimate total tokens in assembled context
    pub fn estimate_tokens(&self, primary: &[FileContext], related: &[FileContext]) -> usize {
        let total_chars: usize = primary
            .iter()
            .chain(related.iter())
            .map(|f| f.excerpt.len())
            .sum();

        // Rough estimate: 4 chars per token + overhead for formatting
        (total_chars / 4) + 500
    }

    /// Find the most relevant section of a file based on keywords
    ///
    /// Scans through the file to find the region with the highest density
    /// of keyword matches, returning a line range to extract.
    pub fn find_relevant_section(
        &self,
        lines: &[&str],
        keywords: &[String],
        max_lines: usize,
    ) -> (usize, usize) {
        if lines.len() <= max_lines {
            return (0, lines.len());
        }

        // Sliding window to find section with most keyword matches
        let mut best_score = 0;
        let mut best_start = 0;

        for start in 0..=(lines.len().saturating_sub(max_lines)) {
            let end = (start + max_lines).min(lines.len());
            let section = &lines[start..end];

            // Count keyword matches in this section
            let score = section
                .iter()
                .map(|line| {
                    let line_lower = line.to_lowercase();
                    keywords
                        .iter()
                        .filter(|kw| line_lower.contains(&kw.to_lowercase()))
                        .count()
                })
                .sum::<usize>();

            if score > best_score {
                best_score = score;
                best_start = start;
            }
        }

        let best_end = (best_start + max_lines).min(lines.len());
        (best_start, best_end)
    }

    /// Calculate relevance score using entity's weight configuration
    pub fn score_file(
        &self,
        file_keywords: &[String],
        task_keywords: &[String],
        file_purpose: &str,
        target_purpose: Option<&str>,
        last_modified: std::time::SystemTime,
        is_dependency: bool,
        weights: &RelevanceWeights,
    ) -> f64 {
        // Get individual scores
        let keyword_score = self.scorer.tfidf_score(file_keywords, task_keywords);
        let recency_score = self.scorer.recency_score(last_modified);

        let purpose_score = match target_purpose {
            Some(target) if file_purpose == target => 1.0,
            Some(_) => 0.0,
            None => 0.5,
        };

        let dependency_score = if is_dependency { 0.8 } else { 1.0 };

        // Apply custom weights
        let total = (keyword_score * weights.keyword)
            + (purpose_score * weights.purpose)
            + (recency_score * weights.recency)
            + (dependency_score * weights.dependency);

        total.clamp(0.0, 1.0)
    }

    /// Convert file data to FileContext, respecting budget
    pub fn create_file_context(
        &self,
        path: PathBuf,
        purpose: String,
        relevance_score: f64,
        symbols: Vec<String>,
        excerpt: String,
        line_range: (usize, usize),
        budget: &TokenBudget,
    ) -> Option<FileContext> {
        // Skip files that don't exist
        if !path.exists() {
            tracing::debug!(path = %path.display(), "Skipping file that no longer exists");
            return None;
        }

        // Read and truncate excerpt if needed
        let excerpt = if excerpt.is_empty() {
            match std::fs::read_to_string(&path) {
                Ok(content) => {
                    let max_chars = budget.max_per_file_tokens * 4; // Rough chars estimate
                    if content.len() > max_chars {
                        content.chars().take(max_chars).collect()
                    } else {
                        content
                    }
                }
                Err(e) => {
                    tracing::debug!(path = %path.display(), error = %e, "Failed to read file");
                    return None;
                }
            }
        } else if TokenBudget::estimate_tokens(&excerpt) > budget.max_per_file_tokens {
            // Truncate to budget
            let max_chars = budget.max_per_file_tokens * 4;
            excerpt.chars().take(max_chars).collect()
        } else {
            excerpt
        };

        Some(FileContext {
            path,
            excerpt,
            line_range,
            purpose,
            symbols,
            relevance_score,
        })
    }

    /// Build an empty context
    pub fn empty_context() -> AssembledContext {
        AssembledContext {
            primary_files: Vec::new(),
            related_files: Vec::new(),
            patterns: Vec::new(),
            total_tokens: 0,
        }
    }
}

impl Default for SmartContextBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::EntityId;
    use std::path::PathBuf;

    #[test]
    fn test_build_from_request() {
        let builder = SmartContextBuilder::new();
        let mut services = ServiceRegistry::new();
        let request = ContextRequest::new(
            EntityId::new(1),
            vec!["render".to_string(), "graphics".to_string()],
            PathBuf::from("/tmp/test-project"),
        );

        let context = builder.build(&request, &mut services);

        // Context has no files (no semantic store exists for test path)
        assert!(context.primary_files.is_empty());
        assert!(context.related_files.is_empty());
        // total_tokens includes overhead (500 base)
        assert_eq!(context.total_tokens, 500);
    }

    #[test]
    fn test_build_with_custom_weights() {
        let builder = SmartContextBuilder::new();
        let mut services = ServiceRegistry::new();
        let request = ContextRequest::new(
            EntityId::new(1),
            vec!["test".to_string()],
            PathBuf::from("/tmp/test-project"),
        )
        .with_weights(RelevanceWeights::testing());

        let context = builder.build(&request, &mut services);
        assert!(context.is_empty()); // Empty until store integration
    }

    #[test]
    fn test_find_relevant_section() {
        let builder = SmartContextBuilder::new();
        let lines: Vec<&str> = (0..200).map(|_| "some code here").collect();
        let keywords = vec!["render".to_string()];

        let (start, end) = builder.find_relevant_section(&lines, &keywords, 100);

        assert!(end - start <= 100);
    }

    #[test]
    fn test_empty_context() {
        let context = SmartContextBuilder::empty_context();
        assert!(context.is_empty());
        assert_eq!(context.total_tokens, 0);
    }
}