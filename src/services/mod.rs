// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Singleton services for expensive/shared resources
//!
//! Services are long-lived singletons that manage expensive resources
//! (like ML models) or shared state (like database connections).
//! The ServiceRegistry provides lazy initialization and caching.

mod embedder;
mod semantic_store;

pub use embedder::EmbedderService;
pub use semantic_store::{SemanticSearchResult, SemanticStoreService};

// Re-export types used by other modules
#[allow(unused_imports)]
pub use semantic_store::{EmbeddingRecord, HistoryEntry};

use anyhow::Result;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Registry for accessing singleton services
///
/// Provides lazy initialization and caching of expensive services.
/// Each service is created once and reused for the lifetime of the registry.
pub struct ServiceRegistry {
    embedder: Option<Arc<EmbedderService>>,
    stores: HashMap<PathBuf, Arc<SemanticStoreService>>,
}

impl ServiceRegistry {
    /// Create a new empty service registry
    pub fn new() -> Self {
        Self {
            embedder: None,
            stores: HashMap::new(),
        }
    }

    /// Get or create the embedder service (lazy initialization)
    ///
    /// The embedder loads an ML model which is expensive (~80MB download on first use).
    /// This method caches the embedder so the model is only loaded once per process.
    pub fn embedder(&mut self) -> Result<Arc<EmbedderService>> {
        if let Some(ref svc) = self.embedder {
            return Ok(Arc::clone(svc));
        }
        let svc = Arc::new(EmbedderService::new()?);
        self.embedder = Some(Arc::clone(&svc));
        Ok(svc)
    }

    /// Get or create semantic store for a project
    ///
    /// Each project gets its own SQLite store, cached by project root path.
    /// The store is created at `{project_root}/.conductor/semantic.db`.
    pub fn semantic_store(&mut self, project_root: &Path) -> Result<Arc<SemanticStoreService>> {
        let key = project_root.to_path_buf();
        if let Some(svc) = self.stores.get(&key) {
            return Ok(Arc::clone(svc));
        }
        let svc = Arc::new(SemanticStoreService::open(project_root)?);
        self.stores.insert(key, Arc::clone(&svc));
        Ok(svc)
    }

    /// Check if embedder is already initialized
    #[allow(dead_code)]
    pub fn has_embedder(&self) -> bool {
        self.embedder.is_some()
    }

    /// Check if a store is already initialized for a project
    #[allow(dead_code)]
    pub fn has_store(&self, project_root: &Path) -> bool {
        self.stores.contains_key(project_root)
    }
}

impl Default for ServiceRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_default() {
        let registry = ServiceRegistry::default();
        assert!(!registry.has_embedder());
    }
}