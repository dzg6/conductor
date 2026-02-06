// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Context-related components
//!
//! These components configure how context is gathered for tasks.
//! Developers can tune these via `.conductor/context.toml`.

mod file_filters;
mod relevance_weights;
mod search_strategy;
mod token_budget;

pub use file_filters::FileFilters;
pub use relevance_weights::RelevanceWeights;
pub use search_strategy::SearchStrategy;
pub use token_budget::TokenBudget;

use anyhow::Result;
use std::path::Path;

/// Load context components from a TOML file
///
/// Returns default components if file doesn't exist or can't be parsed.
pub fn load_from_file(path: &Path) -> Result<ContextComponents> {
    if !path.exists() {
        return Ok(ContextComponents::default());
    }

    let content = std::fs::read_to_string(path)?;
    let config: ContextComponentsConfig = toml::from_str(&content)?;

    Ok(ContextComponents {
        relevance_weights: config.relevance.map(Into::into).unwrap_or_default(),
        file_filters: config.filters.map(Into::into).unwrap_or_default(),
        token_budget: config.budget.map(Into::into).unwrap_or_default(),
        search_strategy: config.search.map(Into::into).unwrap_or_default(),
    })
}

/// All context components bundled together
#[derive(Debug, Clone, Default)]
pub struct ContextComponents {
    pub relevance_weights: RelevanceWeights,
    pub file_filters: FileFilters,
    pub token_budget: TokenBudget,
    pub search_strategy: SearchStrategy,
}

/// TOML config structure for context components
#[derive(Debug, serde::Deserialize)]
struct ContextComponentsConfig {
    relevance: Option<RelevanceWeightsConfig>,
    filters: Option<FileFiltersConfig>,
    budget: Option<TokenBudgetConfig>,
    search: Option<SearchStrategyConfig>,
}

/// TOML config for relevance weights
#[derive(Debug, serde::Deserialize)]
struct RelevanceWeightsConfig {
    keyword: Option<f64>,
    purpose: Option<f64>,
    recency: Option<f64>,
    dependency: Option<f64>,
}

impl From<RelevanceWeightsConfig> for RelevanceWeights {
    fn from(cfg: RelevanceWeightsConfig) -> Self {
        let default = RelevanceWeights::default();
        RelevanceWeights {
            keyword: cfg.keyword.unwrap_or(default.keyword),
            purpose: cfg.purpose.unwrap_or(default.purpose),
            recency: cfg.recency.unwrap_or(default.recency),
            dependency: cfg.dependency.unwrap_or(default.dependency),
        }
    }
}

/// TOML config for file filters
#[derive(Debug, serde::Deserialize)]
struct FileFiltersConfig {
    include: Option<Vec<String>>,
    exclude: Option<Vec<String>>,
    max_file_size_kb: Option<usize>,
}

impl From<FileFiltersConfig> for FileFilters {
    fn from(cfg: FileFiltersConfig) -> Self {
        let default = FileFilters::default();
        FileFilters {
            include_patterns: cfg.include.unwrap_or(default.include_patterns),
            exclude_patterns: cfg.exclude.unwrap_or(default.exclude_patterns),
            max_file_size_kb: cfg.max_file_size_kb.unwrap_or(default.max_file_size_kb),
        }
    }
}

/// TOML config for token budget
#[derive(Debug, serde::Deserialize)]
struct TokenBudgetConfig {
    max_total: Option<usize>,
    max_per_file: Option<usize>,
    max_primary_files: Option<usize>,
    max_related_files: Option<usize>,
}

impl From<TokenBudgetConfig> for TokenBudget {
    fn from(cfg: TokenBudgetConfig) -> Self {
        let default = TokenBudget::default();
        TokenBudget {
            max_total_tokens: cfg.max_total.unwrap_or(default.max_total_tokens),
            max_per_file_tokens: cfg.max_per_file.unwrap_or(default.max_per_file_tokens),
            max_primary_files: cfg.max_primary_files.unwrap_or(default.max_primary_files),
            max_related_files: cfg.max_related_files.unwrap_or(default.max_related_files),
        }
    }
}

/// TOML config for search strategy
#[derive(Debug, serde::Deserialize)]
struct SearchStrategyConfig {
    semantic_search: Option<bool>,
    keyword_search: Option<bool>,
    dependency_traversal: Option<bool>,
    min_relevance: Option<f64>,
    recency_boost: Option<bool>,
}

impl From<SearchStrategyConfig> for SearchStrategy {
    fn from(cfg: SearchStrategyConfig) -> Self {
        let default = SearchStrategy::default();
        SearchStrategy {
            semantic_search: cfg.semantic_search.unwrap_or(default.semantic_search),
            keyword_search: cfg.keyword_search.unwrap_or(default.keyword_search),
            dependency_traversal: cfg.dependency_traversal.unwrap_or(default.dependency_traversal),
            min_relevance: cfg.min_relevance.unwrap_or(default.min_relevance),
            recency_boost: cfg.recency_boost.unwrap_or(default.recency_boost),
        }
    }
}