// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Semantic search system with tiered matching
//!
//! # Tiered Matching Architecture
//!
//! - **Tier 1**: Pattern match (routing.toml rules, substring/regex)
//! - **Tier 1.5**: History match (recent prompts/commands)
//! - **Tier 2**: Semantic search (vector embeddings)
//! - **Tier 3**: LLM fallback (when confidence is low)
//!
//! Each conductor maintains its own SQLite index for project-scoped searching.
//!
//! # Migration Note
//!
//! The `Embedder` and `SemanticStore` types are being migrated to the `services` module.
//! For new code, prefer using `ServiceRegistry` from `crate::services`:
//!
//! ```ignore
//! use crate::services::ServiceRegistry;
//!
//! let mut services = ServiceRegistry::new();
//! let embedder = services.embedder()?;
//! let store = services.semantic_store(&project_root)?;
//! ```
//!
//! This provides caching and lifecycle management for expensive resources.

mod embedder;
mod indexer;
mod storage;
mod tiered_matcher;

// Core types - still needed for Indexer and TieredMatcher
pub use embedder::Embedder;
pub use indexer::{default_store_path, Indexer};
pub use storage::SemanticStore;
pub use tiered_matcher::TieredMatcher;

// Re-export supporting types
#[allow(unused_imports)]
pub use indexer::{IndexEntry, IndexEntryKind};
#[allow(unused_imports)]
pub use storage::{EmbeddingRecord, HistoryEntry};
#[allow(unused_imports)]
pub use tiered_matcher::{MatchTier, TieredMatchResult};