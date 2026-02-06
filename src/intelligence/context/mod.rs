// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Smart context assembly for agent consumption
//!
//! This module provides intelligent context building by:
//! - Processing ContextRequest entities with configurable components
//! - Scoring relevance using TF-IDF and recency
//! - Assembling optimal context within token budgets
//!
//! ## Configuration
//!
//! Context gathering is configured via components attached to ContextRequest:
//! - `RelevanceWeights` - How to weight different relevance factors
//! - `FileFilters` - Which files to include/exclude
//! - `TokenBudget` - Token limits and constraints
//! - `SearchStrategy` - Which search methods to use
//!
//! Developers can set project defaults in `.conductor/context.toml`.

mod builder;
mod scoring;
mod types;

pub use builder::SmartContextBuilder;
pub use scoring::RelevanceScorer;
#[allow(unused_imports)]
pub use types::{AssembledContext, FileContext, PatternTemplate};