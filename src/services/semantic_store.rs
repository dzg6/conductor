// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Semantic store service - SQLite storage for semantic search
//!
//! Schema:
//! - `embeddings`: vector embeddings for prompts/code
//! - `history`: recent prompt/command history
//! - `metadata`: index metadata (last indexed, version)

use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};

/// SQLite-backed service for semantic search data
///
/// Each project gets its own store at `{project_root}/.conductor/semantic.db`.
pub struct SemanticStoreService {
    conn: Connection,
    /// Path to the database file
    #[allow(dead_code)]
    pub db_path: PathBuf,
}

/// A stored embedding record
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct EmbeddingRecord {
    pub id: i64,
    /// Source identifier (file path, prompt hash, etc.)
    pub source_id: String,
    /// Kind: "prompt", "code", "pattern"
    pub kind: String,
    /// Original text that was embedded
    pub text: String,
    /// Serialized embedding vector
    pub embedding: Vec<f32>,
    /// Optional metadata JSON
    pub metadata: Option<String>,
    /// Timestamp of creation
    pub created_at: i64,
}

/// A history entry for tier 1.5 matching
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct HistoryEntry {
    pub id: i64,
    /// The prompt/command text
    pub text: String,
    /// What tool chain was matched
    pub tool_chain: String,
    /// The pattern that matched (if any)
    pub matched_pattern: Option<String>,
    /// How many times this was invoked
    pub invocation_count: i64,
    /// Last invocation timestamp
    pub last_used: i64,
    /// Success rate (0.0 - 1.0)
    pub success_rate: f64,
}

/// Search result from semantic query
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct SemanticSearchResult {
    /// Path to the file
    pub file_path: PathBuf,
    /// The matched text chunk
    pub text: String,
    /// Similarity score (0.0-1.0)
    pub similarity: f32,
    /// Optional metadata
    pub metadata: Option<String>,
}

impl SemanticStoreService {
    /// Open or create a semantic store for a project
    ///
    /// The store is created at `{project_root}/.conductor/semantic.db`.
    pub fn open(project_root: &Path) -> Result<Self> {
        let db_path = project_root.join(".conductor").join("semantic.db");

        // Ensure .conductor directory exists
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create directory: {}", parent.display()))?;
        }

        let conn = Connection::open(&db_path)
            .with_context(|| format!("Failed to open semantic store: {}", db_path.display()))?;

        let store = Self { conn, db_path };
        store.init_schema()?;
        Ok(store)
    }

    /// Open a store at a specific path (for compatibility)
    #[allow(dead_code)]
    pub fn open_at_path<P: AsRef<Path>>(path: P) -> Result<Self> {
        let db_path = path.as_ref().to_path_buf();

        // Ensure parent directory exists
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create directory: {}", parent.display()))?;
        }

        let conn = Connection::open(&db_path)
            .with_context(|| format!("Failed to open semantic store: {}", db_path.display()))?;

        let store = Self { conn, db_path };
        store.init_schema()?;
        Ok(store)
    }

    /// Create an in-memory store (useful for testing)
    #[allow(dead_code)]
    pub fn in_memory() -> Result<Self> {
        let conn =
            Connection::open_in_memory().context("Failed to create in-memory semantic store")?;

        let store = Self {
            conn,
            db_path: PathBuf::from(":memory:"),
        };
        store.init_schema()?;
        Ok(store)
    }

    /// Initialize database schema
    fn init_schema(&self) -> Result<()> {
        self.conn
            .execute_batch(
                r#"
            -- Embeddings table
            CREATE TABLE IF NOT EXISTS embeddings (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                source_id TEXT NOT NULL,
                kind TEXT NOT NULL,
                text TEXT NOT NULL,
                embedding BLOB NOT NULL,
                metadata TEXT,
                created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
                UNIQUE(source_id, kind)
            );

            -- Index for fast lookups by source
            CREATE INDEX IF NOT EXISTS idx_embeddings_source ON embeddings(source_id);
            CREATE INDEX IF NOT EXISTS idx_embeddings_kind ON embeddings(kind);

            -- History table for tier 1.5 matching
            CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                text TEXT NOT NULL UNIQUE,
                tool_chain TEXT NOT NULL,
                matched_pattern TEXT,
                invocation_count INTEGER NOT NULL DEFAULT 1,
                last_used INTEGER NOT NULL DEFAULT (strftime('%s', 'now')),
                success_count INTEGER NOT NULL DEFAULT 0,
                failure_count INTEGER NOT NULL DEFAULT 0
            );

            -- Index for fast text lookups
            CREATE INDEX IF NOT EXISTS idx_history_text ON history(text);
            CREATE INDEX IF NOT EXISTS idx_history_last_used ON history(last_used DESC);

            -- Metadata table
            CREATE TABLE IF NOT EXISTS metadata (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
        "#,
            )
            .context("Failed to initialize semantic store schema")?;

        Ok(())
    }

    // =========================================================================
    // Embedding operations
    // =========================================================================

    /// Insert or update an embedding
    #[allow(dead_code)]
    pub fn upsert_embedding(
        &self,
        source_id: &str,
        kind: &str,
        text: &str,
        embedding: &[f32],
        metadata: Option<&str>,
    ) -> Result<i64> {
        let embedding_bytes = embedding_to_bytes(embedding);

        self.conn
            .execute(
                r#"
            INSERT INTO embeddings (source_id, kind, text, embedding, metadata, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, strftime('%s', 'now'))
            ON CONFLICT(source_id, kind) DO UPDATE SET
                text = excluded.text,
                embedding = excluded.embedding,
                metadata = excluded.metadata,
                created_at = strftime('%s', 'now')
            "#,
                params![source_id, kind, text, embedding_bytes, metadata],
            )
            .context("Failed to upsert embedding")?;

        Ok(self.conn.last_insert_rowid())
    }

    /// Get an embedding by source_id and kind
    #[allow(dead_code)]
    pub fn get_embedding(&self, source_id: &str, kind: &str) -> Result<Option<EmbeddingRecord>> {
        let result = self
            .conn
            .query_row(
                "SELECT id, source_id, kind, text, embedding, metadata, created_at
             FROM embeddings WHERE source_id = ?1 AND kind = ?2",
                params![source_id, kind],
                |row| {
                    let embedding_bytes: Vec<u8> = row.get(4)?;
                    Ok(EmbeddingRecord {
                        id: row.get(0)?,
                        source_id: row.get(1)?,
                        kind: row.get(2)?,
                        text: row.get(3)?,
                        embedding: bytes_to_embedding(&embedding_bytes),
                        metadata: row.get(5)?,
                        created_at: row.get(6)?,
                    })
                },
            )
            .optional()?;

        Ok(result)
    }

    /// Get all embeddings of a given kind
    pub fn get_embeddings_by_kind(&self, kind: &str) -> Result<Vec<EmbeddingRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, source_id, kind, text, embedding, metadata, created_at
             FROM embeddings WHERE kind = ?1",
        )?;

        let records = stmt
            .query_map(params![kind], |row| {
                let embedding_bytes: Vec<u8> = row.get(4)?;
                Ok(EmbeddingRecord {
                    id: row.get(0)?,
                    source_id: row.get(1)?,
                    kind: row.get(2)?,
                    text: row.get(3)?,
                    embedding: bytes_to_embedding(&embedding_bytes),
                    metadata: row.get(5)?,
                    created_at: row.get(6)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        Ok(records)
    }

    /// Get all embeddings (for similarity search)
    #[allow(dead_code)]
    pub fn get_all_embeddings(&self) -> Result<Vec<EmbeddingRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, source_id, kind, text, embedding, metadata, created_at FROM embeddings",
        )?;

        let records = stmt
            .query_map([], |row| {
                let embedding_bytes: Vec<u8> = row.get(4)?;
                Ok(EmbeddingRecord {
                    id: row.get(0)?,
                    source_id: row.get(1)?,
                    kind: row.get(2)?,
                    text: row.get(3)?,
                    embedding: bytes_to_embedding(&embedding_bytes),
                    metadata: row.get(5)?,
                    created_at: row.get(6)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        Ok(records)
    }

    /// Search for similar code chunks
    ///
    /// Returns top-k most similar code embeddings to the query.
    pub fn search_code(
        &self,
        query_embedding: &[f32],
        top_k: usize,
    ) -> Result<Vec<SemanticSearchResult>> {
        use crate::services::EmbedderService;

        let code_embeddings = self.get_embeddings_by_kind("code")?;

        let candidates = code_embeddings
            .iter()
            .enumerate()
            .map(|(i, r)| (i, r.embedding.as_slice()));

        let top_matches = EmbedderService::find_similar(query_embedding, candidates, top_k);

        let results = top_matches
            .into_iter()
            .map(|(idx, similarity)| {
                let record = &code_embeddings[idx];
                SemanticSearchResult {
                    file_path: PathBuf::from(&record.source_id),
                    text: record.text.clone(),
                    similarity,
                    metadata: record.metadata.clone(),
                }
            })
            .collect();

        Ok(results)
    }

    /// Delete an embedding by source_id
    #[allow(dead_code)]
    pub fn delete_embedding(&self, source_id: &str, kind: &str) -> Result<bool> {
        let deleted = self.conn.execute(
            "DELETE FROM embeddings WHERE source_id = ?1 AND kind = ?2",
            params![source_id, kind],
        )?;
        Ok(deleted > 0)
    }

    /// Count embeddings
    pub fn embedding_count(&self) -> Result<i64> {
        let count: i64 =
            self.conn
                .query_row("SELECT COUNT(*) FROM embeddings", [], |row| row.get(0))?;
        Ok(count)
    }

    // =========================================================================
    // History operations (Tier 1.5)
    // =========================================================================

    /// Record a prompt in history (upsert)
    #[allow(dead_code)]
    pub fn record_history(
        &self,
        text: &str,
        tool_chain: &[String],
        matched_pattern: Option<&str>,
    ) -> Result<i64> {
        let tool_chain_json = serde_json::to_string(tool_chain)?;

        self.conn
            .execute(
                r#"
            INSERT INTO history (text, tool_chain, matched_pattern, invocation_count, last_used)
            VALUES (?1, ?2, ?3, 1, strftime('%s', 'now'))
            ON CONFLICT(text) DO UPDATE SET
                tool_chain = excluded.tool_chain,
                matched_pattern = excluded.matched_pattern,
                invocation_count = invocation_count + 1,
                last_used = strftime('%s', 'now')
            "#,
                params![text, tool_chain_json, matched_pattern],
            )
            .context("Failed to record history")?;

        Ok(self.conn.last_insert_rowid())
    }

    /// Record success/failure for a prompt
    #[allow(dead_code)]
    pub fn record_result(&self, text: &str, success: bool) -> Result<()> {
        let column = if success {
            "success_count"
        } else {
            "failure_count"
        };
        self.conn.execute(
            &format!(
                "UPDATE history SET {} = {} + 1 WHERE text = ?1",
                column, column
            ),
            params![text],
        )?;
        Ok(())
    }

    /// Find history entry by exact text match
    #[allow(dead_code)]
    pub fn find_history_exact(&self, text: &str) -> Result<Option<HistoryEntry>> {
        let result = self
            .conn
            .query_row(
                "SELECT id, text, tool_chain, matched_pattern, invocation_count, last_used,
                    CAST(success_count AS REAL) / NULLIF(success_count + failure_count, 0) as success_rate
             FROM history WHERE text = ?1",
                params![text],
                |row| {
                    Ok(HistoryEntry {
                        id: row.get(0)?,
                        text: row.get(1)?,
                        tool_chain: row.get(2)?,
                        matched_pattern: row.get(3)?,
                        invocation_count: row.get(4)?,
                        last_used: row.get(5)?,
                        success_rate: row.get::<_, Option<f64>>(6)?.unwrap_or(0.0),
                    })
                },
            )
            .optional()?;

        Ok(result)
    }

    /// Find history entries by fuzzy text match (substring)
    #[allow(dead_code)]
    pub fn find_history_fuzzy(&self, text: &str, limit: usize) -> Result<Vec<HistoryEntry>> {
        let pattern = format!("%{}%", text.to_lowercase());

        let mut stmt = self.conn.prepare(
            "SELECT id, text, tool_chain, matched_pattern, invocation_count, last_used,
                    CAST(success_count AS REAL) / NULLIF(success_count + failure_count, 0) as success_rate
             FROM history 
             WHERE LOWER(text) LIKE ?1
             ORDER BY invocation_count DESC, last_used DESC
             LIMIT ?2",
        )?;

        let entries = stmt
            .query_map(params![pattern, limit as i64], |row| {
                Ok(HistoryEntry {
                    id: row.get(0)?,
                    text: row.get(1)?,
                    tool_chain: row.get(2)?,
                    matched_pattern: row.get(3)?,
                    invocation_count: row.get(4)?,
                    last_used: row.get(5)?,
                    success_rate: row.get::<_, Option<f64>>(6)?.unwrap_or(0.0),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        Ok(entries)
    }

    /// Get recent history entries
    pub fn recent_history(&self, limit: usize) -> Result<Vec<HistoryEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, text, tool_chain, matched_pattern, invocation_count, last_used,
                    CAST(success_count AS REAL) / NULLIF(success_count + failure_count, 0) as success_rate
             FROM history 
             ORDER BY last_used DESC
             LIMIT ?1",
        )?;

        let entries = stmt
            .query_map(params![limit as i64], |row| {
                Ok(HistoryEntry {
                    id: row.get(0)?,
                    text: row.get(1)?,
                    tool_chain: row.get(2)?,
                    matched_pattern: row.get(3)?,
                    invocation_count: row.get(4)?,
                    last_used: row.get(5)?,
                    success_rate: row.get::<_, Option<f64>>(6)?.unwrap_or(0.0),
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        Ok(entries)
    }

    // =========================================================================
    // Metadata operations
    // =========================================================================

    /// Get a metadata value
    #[allow(dead_code)]
    pub fn get_metadata(&self, key: &str) -> Result<Option<String>> {
        let result = self
            .conn
            .query_row(
                "SELECT value FROM metadata WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?;
        Ok(result)
    }

    /// Set a metadata value
    #[allow(dead_code)]
    pub fn set_metadata(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO metadata (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
        Ok(())
    }
}

// =============================================================================
// Embedding serialization helpers
// =============================================================================

/// Convert embedding vector to bytes (little-endian f32)
#[allow(dead_code)]
fn embedding_to_bytes(embedding: &[f32]) -> Vec<u8> {
    embedding.iter().flat_map(|f| f.to_le_bytes()).collect()
}

/// Convert bytes back to embedding vector
fn bytes_to_embedding(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_embedding_roundtrip() {
        let original: Vec<f32> = vec![1.0, 2.5, -3.14, 0.0, 100.0];
        let bytes = embedding_to_bytes(&original);
        let restored = bytes_to_embedding(&bytes);
        assert_eq!(original, restored);
    }

    #[test]
    fn test_store_operations() -> Result<()> {
        let store = SemanticStoreService::in_memory()?;

        // Test embedding operations
        let embedding = vec![0.1, 0.2, 0.3];
        store.upsert_embedding("test-1", "prompt", "hello world", &embedding, None)?;

        let record = store.get_embedding("test-1", "prompt")?.unwrap();
        assert_eq!(record.text, "hello world");
        assert_eq!(record.embedding, embedding);

        // Test history operations
        store.record_history("fix the bug", &["cursor-cli".into()], Some("fix"))?;

        let history = store.find_history_exact("fix the bug")?.unwrap();
        assert_eq!(history.invocation_count, 1);

        // Record again - should increment count
        store.record_history("fix the bug", &["cursor-cli".into()], Some("fix"))?;
        let history = store.find_history_exact("fix the bug")?.unwrap();
        assert_eq!(history.invocation_count, 2);

        Ok(())
    }
}