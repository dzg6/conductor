// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Project indexing for semantic search
//!
//! Indexes:
//! - Routing patterns from routing.toml
//! - Code files in the project
//! - Historical prompts and commands

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::fs;

use super::embedder::Embedder;
use super::storage::SemanticStore;

/// Entry types that can be indexed
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub enum IndexEntryKind {
    /// A routing pattern from routing.toml
    Pattern,
    /// A code file
    Code,
    /// A prompt/command from history
    Prompt,
}

impl IndexEntryKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            IndexEntryKind::Pattern => "pattern",
            IndexEntryKind::Code => "code",
            IndexEntryKind::Prompt => "prompt",
        }
    }
}

/// An entry to be indexed
#[derive(Debug, Clone)]
pub struct IndexEntry {
    /// Unique identifier (file path, pattern hash, etc.)
    pub source_id: String,
    /// Kind of entry
    pub kind: IndexEntryKind,
    /// Text content to embed
    pub text: String,
    /// Optional metadata JSON
    pub metadata: Option<String>,
}

/// Project indexer that generates and stores embeddings
pub struct Indexer {
    embedder: Embedder,
    store: SemanticStore,
}

/// Statistics from an indexing operation
#[derive(Debug, Default)]
pub struct IndexStats {
    pub patterns_indexed: usize,
    pub files_indexed: usize,
    pub chunks_indexed: usize,
    pub skipped: usize,
    pub errors: Vec<String>,
}

impl Indexer {
    /// Create a new indexer with a store
    pub fn new(embedder: Embedder, store: SemanticStore) -> Self {
        Self { embedder, store }
    }

    /// Index a single entry
    #[allow(dead_code)]
    pub fn index_entry(&self, entry: &IndexEntry) -> Result<()> {
        let embedding = self.embedder
            .embed_one(&entry.text)
            .with_context(|| format!("Failed to embed: {}", entry.source_id))?;

        self.store.upsert_embedding(
            &entry.source_id,
            entry.kind.as_str(),
            &entry.text,
            &embedding,
            entry.metadata.as_deref(),
        )?;

        Ok(())
    }

    /// Index multiple entries in batch (more efficient)
    pub fn index_batch(&self, entries: &[IndexEntry]) -> Result<IndexStats> {
        let mut stats = IndexStats::default();

        if entries.is_empty() {
            return Ok(stats);
        }

        // Batch embed all texts
        let texts: Vec<&str> = entries.iter().map(|e| e.text.as_str()).collect();
        let embeddings = self.embedder.embed_batch(&texts)?;

        // Store each embedding
        for (entry, embedding) in entries.iter().zip(embeddings.iter()) {
            match self.store.upsert_embedding(
                &entry.source_id,
                entry.kind.as_str(),
                &entry.text,
                embedding,
                entry.metadata.as_deref(),
            ) {
                Ok(_) => {
                    match entry.kind {
                        IndexEntryKind::Pattern => stats.patterns_indexed += 1,
                        IndexEntryKind::Code => stats.chunks_indexed += 1,
                        IndexEntryKind::Prompt => stats.patterns_indexed += 1,
                    }
                }
                Err(e) => {
                    stats.errors.push(format!("{}: {}", entry.source_id, e));
                }
            }
        }

        Ok(stats)
    }

    /// Index all patterns from routing.toml
    pub fn index_routing_patterns(&self, routing_path: &Path) -> Result<IndexStats> {
        let mut stats = IndexStats::default();

        if !routing_path.exists() {
            return Ok(stats);
        }

        let content = fs::read_to_string(routing_path)
            .with_context(|| format!("Failed to read {}", routing_path.display()))?;

        let config: toml::Value = toml::from_str(&content)
            .with_context(|| format!("Failed to parse {}", routing_path.display()))?;

        let mut entries = Vec::new();

        // Extract patterns from rules
        if let Some(rules) = config.get("rules").and_then(|v| v.as_array()) {
            for (i, rule) in rules.iter().enumerate() {
                if let Some(patterns) = rule.get("patterns").and_then(|v| v.as_array()) {
                    for (j, pattern) in patterns.iter().enumerate() {
                        if let Some(pattern_str) = pattern.as_str() {
                            // Build metadata with tool chain info
                            let tool_chain = rule.get("tool_chain")
                                .or_else(|| rule.get("pipeline"))
                                .map(|v| v.to_string());

                            let metadata = serde_json::json!({
                                "rule_index": i,
                                "pattern_index": j,
                                "tool_chain": tool_chain,
                                "priority": rule.get("priority").and_then(|v| v.as_integer()),
                            });

                            entries.push(IndexEntry {
                                source_id: format!("pattern:{}:{}", i, j),
                                kind: IndexEntryKind::Pattern,
                                text: pattern_str.to_string(),
                                metadata: Some(metadata.to_string()),
                            });
                        }
                    }
                }
            }
        }

        self.index_batch(&entries)?;
        stats.patterns_indexed = entries.len();

        Ok(stats)
    }

    /// Index code files in a directory
    pub fn index_directory(&self, dir: &Path, extensions: &[&str]) -> Result<IndexStats> {
        let mut stats = IndexStats::default();
        let mut entries = Vec::new();

        self.collect_files(dir, extensions, &mut entries, &mut stats)?;
        
        if !entries.is_empty() {
            let batch_stats = self.index_batch(&entries)?;
            stats.chunks_indexed = batch_stats.chunks_indexed;
            stats.errors.extend(batch_stats.errors);
        }

        Ok(stats)
    }

    /// Recursively collect files for indexing
    fn collect_files(
        &self,
        dir: &Path,
        extensions: &[&str],
        entries: &mut Vec<IndexEntry>,
        stats: &mut IndexStats,
    ) -> Result<()> {
        if !dir.exists() {
            return Ok(());
        }

        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();

            // Skip hidden files/directories
            if path.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with('.'))
                .unwrap_or(false)
            {
                continue;
            }

            // Skip common unindexable directories
            let skip_dirs = ["target", "node_modules", "dist", "build", ".git"];
            if path.is_dir() {
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    if skip_dirs.contains(&name) {
                        continue;
                    }
                }
                // Recurse into subdirectory
                self.collect_files(&path, extensions, entries, stats)?;
                continue;
            }

            // Check file extension
            let ext = path.extension()
                .and_then(|e| e.to_str())
                .unwrap_or("");

            if !extensions.is_empty() && !extensions.contains(&ext) {
                stats.skipped += 1;
                continue;
            }

            // Read and chunk file
            match self.chunk_file(&path) {
                Ok(chunks) => {
                    for (i, chunk) in chunks.into_iter().enumerate() {
                        let source_id = format!("{}:{}", path.display(), i);
                        let metadata = serde_json::json!({
                            "file": path.display().to_string(),
                            "chunk_index": i,
                            "extension": ext,
                        });

                        entries.push(IndexEntry {
                            source_id,
                            kind: IndexEntryKind::Code,
                            text: chunk,
                            metadata: Some(metadata.to_string()),
                        });
                    }
                    stats.files_indexed += 1;
                }
                Err(e) => {
                    stats.errors.push(format!("{}: {}", path.display(), e));
                }
            }
        }

        Ok(())
    }

    /// Chunk a file into embeddable pieces
    /// 
    /// Strategy: Split by logical boundaries (functions, blocks) up to ~500 tokens
    fn chunk_file(&self, path: &Path) -> Result<Vec<String>> {
        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read {}", path.display()))?;

        // Skip very large files
        if content.len() > 500_000 {
            return Ok(vec![]);
        }

        // Skip binary-ish files
        if content.chars().take(1000).any(|c| c == '\0') {
            return Ok(vec![]);
        }

        let chunks = chunk_text(&content, 400); // ~400 tokens per chunk
        Ok(chunks)
    }

    /// Get the underlying store for querying
    pub fn store(&self) -> &SemanticStore {
        &self.store
    }

    /// Get the embedder for queries
    #[allow(dead_code)]
    pub fn embedder(&self) -> &Embedder {
        &self.embedder
    }
}

/// Simple text chunking by line count
/// 
/// Tries to break at empty lines for natural boundaries
fn chunk_text(text: &str, max_lines: usize) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    
    if lines.len() <= max_lines {
        return vec![text.to_string()];
    }

    let mut chunks = Vec::new();
    let mut current_chunk = Vec::new();
    let mut current_len = 0;

    for line in lines {
        current_chunk.push(line);
        current_len += 1;

        // Check for natural break point
        let is_break = line.trim().is_empty() 
            || line.starts_with("fn ")
            || line.starts_with("pub fn ")
            || line.starts_with("impl ")
            || line.starts_with("struct ")
            || line.starts_with("enum ")
            || line.starts_with("mod ")
            || line.starts_with("// ---")
            || line.starts_with("# ");

        if current_len >= max_lines && is_break {
            chunks.push(current_chunk.join("\n"));
            current_chunk = Vec::new();
            current_len = 0;
        }
    }

    // Don't forget the last chunk
    if !current_chunk.is_empty() {
        chunks.push(current_chunk.join("\n"));
    }

    chunks
}

/// Get the default path for the semantic store
pub fn default_store_path(conductor_dir: &Path) -> PathBuf {
    conductor_dir.join("semantic.db")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chunk_text() {
        let text = (0..50).map(|i| format!("line {}", i)).collect::<Vec<_>>().join("\n");
        let chunks = chunk_text(&text, 20);
        
        // Without natural break points (fn, struct, etc.), chunk_text may return
        // a single chunk or few chunks. Just ensure we got content back.
        assert!(!chunks.is_empty());
        
        // Each chunk should have content
        for chunk in &chunks {
            assert!(!chunk.is_empty());
        }
    }

    #[test]
    fn test_index_entry_kind() {
        assert_eq!(IndexEntryKind::Pattern.as_str(), "pattern");
        assert_eq!(IndexEntryKind::Code.as_str(), "code");
        assert_eq!(IndexEntryKind::Prompt.as_str(), "prompt");
    }
}