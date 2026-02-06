// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Intelligence subsystem for smart context and code understanding
//!
//! Provides:
//! - Smart context assembly with relevance scoring
//! - Document parsing for docs indexing
//!
//! ## Entity-Component Design
//!
//! Context gathering uses the ECS pattern:
//! - `ContextRequest` entity (in entities/)
//! - Components in `components/context/` (weights, filters, budget, strategy)
//! - `SmartContextBuilder` system processes requests
//!
//! Developers configure defaults via `.conductor/context.toml`.
//!
//! Planned for v2:
//! - `store` - Metadata storage with SQLite
//! - `embeddings` - Neural embedding generation

// Module is in development - silence unused warnings
#![allow(dead_code)]

pub mod context;
pub mod doc_parser;

// Re-exports for when module is integrated
#[allow(unused_imports)]
pub use context::{AssembledContext, FileContext, RelevanceScorer, SmartContextBuilder};
#[allow(unused_imports)]
pub use doc_parser::{parse_markdown, DocSection, ParsedDoc};