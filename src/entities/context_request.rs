// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! ContextRequest entity
//!
//! A ContextRequest represents a request for relevant codebase context
//! to be assembled for a task. It carries configuration components that
//! control how context is gathered and scored.

use super::EntityId;
use crate::components::context::{
    FileFilters, RelevanceWeights, SearchStrategy, TokenBudget,
};
use std::path::PathBuf;
use std::time::Instant;

/// A context request entity
///
/// Created when a task needs codebase context. The attached components
/// control how files are discovered, scored, and assembled.
#[derive(Debug, Clone)]
pub struct ContextRequest {
    /// Unique identifier
    pub id: EntityId,

    /// Associated task ID (if any)
    pub task_id: Option<EntityId>,

    /// Keywords to search for (extracted from prompt)
    pub keywords: Vec<String>,

    /// Project root path for semantic search
    pub project_root: PathBuf,

    /// When the request was created
    pub created_at: Instant,

    // Components
    /// How to weight different relevance factors
    pub relevance_weights: RelevanceWeights,

    /// File filtering rules
    pub file_filters: FileFilters,

    /// Token budget constraints
    pub token_budget: TokenBudget,

    /// Search strategy configuration
    pub search_strategy: SearchStrategy,
}

impl ContextRequest {
    /// Create a new context request with default components
    pub fn new(id: EntityId, keywords: Vec<String>, project_root: PathBuf) -> Self {
        Self {
            id,
            task_id: None,
            keywords,
            project_root,
            created_at: Instant::now(),
            relevance_weights: RelevanceWeights::default(),
            file_filters: FileFilters::default(),
            token_budget: TokenBudget::default(),
            search_strategy: SearchStrategy::default(),
        }
    }

    /// Create a context request for a specific task
    pub fn for_task(id: EntityId, task_id: EntityId, keywords: Vec<String>, project_root: PathBuf) -> Self {
        let mut request = Self::new(id, keywords, project_root);
        request.task_id = Some(task_id);
        request
    }

    /// Builder method to set project root
    pub fn with_project_root(mut self, project_root: PathBuf) -> Self {
        self.project_root = project_root;
        self
    }

    /// Set relevance weights
    pub fn with_weights(mut self, weights: RelevanceWeights) -> Self {
        self.relevance_weights = weights;
        self
    }

    /// Set file filters
    pub fn with_filters(mut self, filters: FileFilters) -> Self {
        self.file_filters = filters;
        self
    }

    /// Set token budget
    pub fn with_budget(mut self, budget: TokenBudget) -> Self {
        self.token_budget = budget;
        self
    }

    /// Set search strategy
    pub fn with_strategy(mut self, strategy: SearchStrategy) -> Self {
        self.search_strategy = strategy;
        self
    }

    /// Add a keyword to search for
    pub fn add_keyword(&mut self, keyword: impl Into<String>) {
        self.keywords.push(keyword.into());
    }

    /// Check if this request is for a specific task
    pub fn is_task_context(&self) -> bool {
        self.task_id.is_some()
    }
}