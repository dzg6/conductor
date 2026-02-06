// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Metadata storage and query engine for codebase intelligence
//!
//! Provides SQLite-based persistent storage for scanned codebase metadata,
//! including files, symbols, dependencies, and patterns. Supports efficient
//! querying with relevance scoring for smart context assembly.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json;

use super::{FilePurpose, Language};

/// Metadata store for codebase intelligence
///
/// Stores and queries metadata about files, symbols, dependencies, and patterns
/// using SQLite for persistence and efficient querying.
pub struct MetadataStore {
    conn: Connection,
}

impl MetadataStore {
    /// Create or open a metadata store at the given path
    ///
    /// Creates the database schema if it doesn't exist.
    pub fn new(path: impl AsRef<Path>) -> Result<Self> {
        let conn = Connection::open(path.as_ref())
            .with_context(|| format!("Failed to open metadata store at {}", path.as_ref().display()))?;
        
        let store = Self { conn };
        store.create_schema()?;
        
        Ok(store)
    }
    
    /// Create an in-memory metadata store for testing
    pub fn in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()
            .context("Failed to create in-memory metadata store")?;
        
        let store = Self { conn };
        store.create_schema()?;
        
        Ok(store)
    }
    
    /// Create the database schema
    fn create_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            r#"
            -- Files table: Core metadata about each file
            CREATE TABLE IF NOT EXISTS files (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                path TEXT UNIQUE NOT NULL,
                language TEXT NOT NULL,
                purpose TEXT NOT NULL,
                
                -- Metrics
                loc INTEGER NOT NULL DEFAULT 0,
                complexity REAL NOT NULL DEFAULT 0.0,
                last_modified INTEGER NOT NULL,
                last_author TEXT,
                change_frequency REAL NOT NULL DEFAULT 0.0,
                bug_hotspot INTEGER NOT NULL DEFAULT 0,
                
                -- Searchable content (JSON arrays)
                keywords TEXT NOT NULL DEFAULT '[]',
                patterns TEXT NOT NULL DEFAULT '[]',
                
                -- Timestamps
                indexed_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );
            
            -- Symbols table: Functions, types, etc.
            CREATE TABLE IF NOT EXISTS symbols (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                kind TEXT NOT NULL,
                file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
                file_path TEXT NOT NULL,
                line_start INTEGER NOT NULL,
                line_end INTEGER NOT NULL,
                signature TEXT,
                docstring TEXT,
                
                -- Relationships (JSON arrays)
                calls TEXT NOT NULL DEFAULT '[]',
                called_by TEXT NOT NULL DEFAULT '[]',
                uses_types TEXT NOT NULL DEFAULT '[]',
                
                doc_comment TEXT,
                complexity INTEGER NOT NULL DEFAULT 0
            );
            
            -- Dependencies table: File-to-file relationships
            CREATE TABLE IF NOT EXISTS dependencies (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                from_file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
                to_file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
                import_type TEXT NOT NULL,
                weight REAL NOT NULL DEFAULT 1.0,
                
                UNIQUE(from_file_id, to_file_id)
            );
            
            -- Patterns table: Detected code patterns
            CREATE TABLE IF NOT EXISTS patterns (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                description TEXT NOT NULL,
                file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE,
                locations TEXT NOT NULL DEFAULT '[]'
            );
            
            -- Indexes for fast queries
            CREATE INDEX IF NOT EXISTS idx_files_path ON files(path);
            CREATE INDEX IF NOT EXISTS idx_files_language ON files(language);
            CREATE INDEX IF NOT EXISTS idx_files_purpose ON files(purpose);
            CREATE INDEX IF NOT EXISTS idx_files_updated ON files(updated_at);
            CREATE INDEX IF NOT EXISTS idx_symbols_name ON symbols(name);
            CREATE INDEX IF NOT EXISTS idx_symbols_file ON symbols(file_id);
            CREATE INDEX IF NOT EXISTS idx_symbols_file_path ON symbols(file_path);
            CREATE INDEX IF NOT EXISTS idx_dependencies_from ON dependencies(from_file_id);
            CREATE INDEX IF NOT EXISTS idx_dependencies_to ON dependencies(to_file_id);
            CREATE INDEX IF NOT EXISTS idx_patterns_name ON patterns(name);
            CREATE INDEX IF NOT EXISTS idx_patterns_file ON patterns(file_id);
            "#
        ).context("Failed to create database schema")?;
        
        // Create semantic search tables
        self.ensure_semantic_tables()?;
        
        Ok(())
    }
    
    /// Ensure semantic search tables exist (Phase 1-3)
    fn ensure_semantic_tables(&self) -> Result<()> {
        self.conn.execute_batch(r#"
            -- Symbol embeddings table (Phase 1)
            CREATE TABLE IF NOT EXISTS symbol_embeddings (
                symbol_id INTEGER PRIMARY KEY,
                embedding BLOB NOT NULL,
                embed_text TEXT,
                created_at INTEGER NOT NULL,
                FOREIGN KEY (symbol_id) REFERENCES symbols(id) ON DELETE CASCADE
            );
            
            -- File embeddings table (Phase 2)
            CREATE TABLE IF NOT EXISTS file_embeddings (
                file_id INTEGER PRIMARY KEY,
                embedding BLOB NOT NULL,
                embed_text TEXT,
                created_at INTEGER NOT NULL,
                FOREIGN KEY (file_id) REFERENCES files(id) ON DELETE CASCADE
            );
            
            -- Indexes for semantic search
            CREATE INDEX IF NOT EXISTS idx_symbol_embeddings_created ON symbol_embeddings(created_at);
            CREATE INDEX IF NOT EXISTS idx_file_embeddings_created ON file_embeddings(created_at);
        "#).context("Failed to create semantic search tables")?;
        
        Ok(())
    }
    
    /// Store file metadata
    pub fn store_file(&self, metadata: &FileMetadata) -> Result<i64> {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        
        let last_modified = metadata.last_modified
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        
        let keywords_json = serde_json::to_string(&metadata.keywords)
            .context("Failed to serialize keywords")?;
        let patterns_json = serde_json::to_string(&metadata.patterns)
            .context("Failed to serialize patterns")?;
        
        self.conn.execute(
            r#"
            INSERT INTO files 
                (path, language, purpose, loc, complexity, last_modified, last_author,
                 change_frequency, bug_hotspot, keywords, patterns, indexed_at, updated_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
            ON CONFLICT(path) DO UPDATE SET
                language = excluded.language,
                purpose = excluded.purpose,
                loc = excluded.loc,
                complexity = excluded.complexity,
                last_modified = excluded.last_modified,
                last_author = excluded.last_author,
                change_frequency = excluded.change_frequency,
                bug_hotspot = excluded.bug_hotspot,
                keywords = excluded.keywords,
                patterns = excluded.patterns,
                updated_at = excluded.updated_at
            "#,
            params![
                metadata.path.to_string_lossy().as_ref(),
                format!("{:?}", metadata.language),
                format!("{:?}", metadata.purpose),
                metadata.loc,
                metadata.complexity,
                last_modified,
                metadata.last_author.as_deref(),
                metadata.change_frequency,
                metadata.bug_hotspot as i32,
                keywords_json,
                patterns_json,
                now,
                now,
            ],
        ).with_context(|| format!("Failed to store file metadata for {}", metadata.path.display()))?;
        
        Ok(self.conn.last_insert_rowid())
    }
    
    /// Get file metadata by path
    pub fn get_file(&self, path: &Path) -> Result<Option<FileMetadata>> {
        let path_str = path.to_string_lossy();
        
        let result: Option<(String, String, String, usize, f64, i64, Option<String>, f64, i32, String, String)> = 
            self.conn.query_row(
                r#"
                SELECT path, language, purpose, loc, complexity, last_modified, last_author,
                       change_frequency, bug_hotspot, keywords, patterns
                FROM files
                WHERE path = ?1
                "#,
                params![path_str.as_ref()],
                |row| Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                    row.get(8)?,
                    row.get(9)?,
                    row.get(10)?,
                ))
            ).optional()
            .context("Failed to query file metadata")?;
        
        if let Some((path, lang_str, purpose_str, loc, complexity, last_modified, last_author, 
                     change_frequency, bug_hotspot, keywords_json, patterns_json)) = result {
            let language: Language = serde_json::from_str(&format!("\"{}\"", lang_str))
                .unwrap_or(Language::Unknown);
            let purpose: FilePurpose = serde_json::from_str(&format!("\"{}\"", purpose_str))
                .unwrap_or(FilePurpose::Unknown);
            let keywords: Vec<String> = serde_json::from_str(&keywords_json)
                .unwrap_or_default();
            let patterns: Vec<String> = serde_json::from_str(&patterns_json)
                .unwrap_or_default();
            
            Ok(Some(FileMetadata {
                path: PathBuf::from(path),
                language,
                purpose,
                loc,
                complexity,
                last_modified: SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(last_modified as u64),
                last_author,
                change_frequency,
                bug_hotspot: bug_hotspot != 0,
                keywords,
                patterns,
            }))
        } else {
            Ok(None)
        }
    }
    
    /// Query files by keywords with relevance scoring
    pub fn query_files(&self, query: &ContextQuery) -> Result<Vec<ContextItem>> {
        let mut sql = String::from(
            r#"
            SELECT 
                f.path,
                f.purpose,
                f.keywords,
                f.loc,
                f.last_modified,
                f.change_frequency,
                f.bug_hotspot
            FROM files f
            WHERE 1=1
            "#
        );
        
        let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        
        // CRITICAL: Filter by keywords FIRST in SQL to get relevant files
        // Without this, we just get recent files regardless of relevance
        if !query.keywords.is_empty() {
            // Build OR clause for each keyword (matches in JSON keywords array)
            let keyword_conditions: Vec<String> = query.keywords.iter()
                .enumerate()
                .map(|(i, _)| format!("LOWER(f.keywords) LIKE LOWER(?{})", params_vec.len() + i + 1))
                .collect();
            
            sql.push_str(" AND (");
            sql.push_str(&keyword_conditions.join(" OR "));
            sql.push_str(")");
            
            // Add keyword params with wildcards for LIKE matching
            for keyword in &query.keywords {
                params_vec.push(Box::new(format!("%{}%", keyword)));
            }
        }
        
        // Filter by purpose if specified
        if let Some(ref purpose) = query.file_purpose {
            sql.push_str(" AND f.purpose = ?");
            params_vec.push(Box::new(format!("{:?}", purpose)));
        }
        
        // Filter by language if specified
        if let Some(ref language) = query.language {
            sql.push_str(" AND f.language = ?");
            params_vec.push(Box::new(format!("{:?}", language)));
        }
        
        // Order by recency and limit
        let fetch_limit = query.max_results * 3; // Fetch extra for scoring
        sql.push_str(" ORDER BY f.last_modified DESC LIMIT ?");
        params_vec.push(Box::new(fetch_limit));
        
        let params_refs: Vec<&dyn rusqlite::ToSql> = params_vec.iter()
            .map(|p| p.as_ref() as &dyn rusqlite::ToSql)
            .collect();
        
        let mut stmt = self.conn.prepare(&sql)
            .context("Failed to prepare query")?;
        
        let rows = stmt.query_map(params_refs.as_slice(), |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, usize>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, f64>(5)?,
                row.get::<_, i32>(6)?,
            ))
        }).context("Failed to execute query")?;
        
        let mut results = Vec::new();
        
        for row in rows {
            let (path, purpose_str, keywords_json, loc, last_modified, change_frequency, bug_hotspot) = 
                row.context("Failed to read row")?;
            
            let keywords: Vec<String> = serde_json::from_str(&keywords_json)
                .unwrap_or_default();
            
            // Calculate relevance score with query-specific weights
            let keyword_score = self.calculate_keyword_score(&keywords, &query.keywords);
            let recency_score = if query.recency_boost {
                self.calculate_recency_score(last_modified)
            } else {
                0.5 // Neutral score when recency boost disabled
            };
            let purpose_bonus = if query.file_purpose.is_some() { 5.0 } else { 0.0 };
            let bug_penalty = if bug_hotspot != 0 { -3.0 } else { 0.0 };
            let activity_bonus = if query.prefer_active_files && change_frequency > 0.5 {
                change_frequency * 2.0
            } else {
                0.0
            };
            
            let relevance_score = keyword_score * 10.0 
                + purpose_bonus 
                + recency_score * 2.0 
                + bug_penalty 
                + change_frequency * 1.5
                + activity_bonus;
            
            // Apply minimum relevance threshold
            if relevance_score >= query.min_relevance || query.keywords.is_empty() {
                results.push(ContextItem {
                    file: PathBuf::from(path),
                    purpose: purpose_str,
                    relevance_score,
                    excerpt: String::new(), // Filled later with actual content
                    line_range: (0, loc),
                    symbols: Vec::new(), // Filled later with symbol query
                });
            }
        }
        
        // Sort by relevance score descending
        results.sort_by(|a, b| b.relevance_score.partial_cmp(&a.relevance_score).unwrap());
        
        // Limit to max_results after filtering
        results.truncate(query.max_results);
        
        Ok(results)
    }
    
    /// Calculate keyword match score using simple overlap
    fn calculate_keyword_score(&self, file_keywords: &[String], query_keywords: &[String]) -> f64 {
        if query_keywords.is_empty() {
            return 1.0;
        }
        
        let mut matches = 0;
        for query_kw in query_keywords {
            for file_kw in file_keywords {
                if file_kw.to_lowercase().contains(&query_kw.to_lowercase()) 
                    || query_kw.to_lowercase().contains(&file_kw.to_lowercase()) {
                    matches += 1;
                    break;
                }
            }
        }
        
        matches as f64 / query_keywords.len() as f64
    }
    
    /// Calculate recency score (newer files score higher)
    fn calculate_recency_score(&self, last_modified: i64) -> f64 {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        
        let age_days = (now - last_modified) / 86400;
        
        // Exponential decay: files modified in last week score highest
        if age_days < 7 {
            1.0
        } else if age_days < 30 {
            0.7
        } else if age_days < 90 {
            0.4
        } else {
            0.2
        }
    }
    
    /// Store a symbol
    pub fn store_symbol(&self, symbol: &SymbolInfo, file_path: &Path) -> Result<i64> {
        // Get file_id
        let file_id: i64 = self.conn.query_row(
            "SELECT id FROM files WHERE path = ?1",
            params![file_path.to_string_lossy().as_ref()],
            |row| row.get(0)
        ).with_context(|| format!("File not found: {}", file_path.display()))?;
        
        let calls_json = serde_json::to_string(&symbol.calls)
            .context("Failed to serialize calls")?;
        let called_by_json = serde_json::to_string(&symbol.called_by)
            .context("Failed to serialize called_by")?;
        let uses_types_json = serde_json::to_string(&symbol.uses_types)
            .context("Failed to serialize uses_types")?;
        
        // Build signature from symbol info (simplified)
        let signature = format!("{} {}", symbol.kind, symbol.name);
        
        self.conn.execute(
            r#"
            INSERT INTO symbols 
                (name, kind, file_id, file_path, line_start, line_end, signature, docstring,
                 calls, called_by, uses_types, doc_comment, complexity)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
            "#,
            params![
                &symbol.name,
                &symbol.kind,
                file_id,
                file_path.to_string_lossy().as_ref(),
                symbol.line_range.0,
                symbol.line_range.1,
                signature,
                symbol.doc_comment.as_deref(),
                calls_json,
                called_by_json,
                uses_types_json,
                symbol.doc_comment.as_deref(),
                symbol.complexity,
            ],
        ).context("Failed to store symbol")?;
        
        Ok(self.conn.last_insert_rowid())
    }
    
    /// Get symbols for a file
    pub fn get_symbols(&self, file_path: &Path) -> Result<Vec<SymbolInfo>> {
        let file_id: Option<i64> = self.conn.query_row(
            "SELECT id FROM files WHERE path = ?1",
            params![file_path.to_string_lossy().as_ref()],
            |row| row.get(0)
        ).optional().context("Failed to query file")?;
        
        let file_id = match file_id {
            Some(id) => id,
            None => return Ok(Vec::new()),
        };
        
        let mut stmt = self.conn.prepare(
            r#"
            SELECT name, kind, line_start, line_end, calls, called_by, 
                   uses_types, doc_comment, complexity
            FROM symbols
            WHERE file_id = ?1
            ORDER BY line_start
            "#
        ).context("Failed to prepare symbol query")?;
        
        let rows = stmt.query_map(params![file_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, usize>(2)?,
                row.get::<_, usize>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, Option<String>>(7)?,
                row.get::<_, u32>(8)?,
            ))
        }).context("Failed to execute symbol query")?;
        
        let mut symbols = Vec::new();
        
        for row in rows {
            let (name, kind, line_start, line_end, calls_json, called_by_json, 
                 uses_types_json, doc_comment, complexity) = row.context("Failed to read symbol row")?;
            
            let calls: Vec<String> = serde_json::from_str(&calls_json).unwrap_or_default();
            let called_by: Vec<String> = serde_json::from_str(&called_by_json).unwrap_or_default();
            let uses_types: Vec<String> = serde_json::from_str(&uses_types_json).unwrap_or_default();
            
            symbols.push(SymbolInfo {
                name,
                kind,
                file: file_path.to_path_buf(),
                line_range: (line_start, line_end),
                calls,
                called_by,
                uses_types,
                doc_comment,
                complexity,
            });
        }
        
        Ok(symbols)
    }
    
    /// Store a dependency relationship
    pub fn store_dependency(&self, from: &Path, to: &Path, import_type: &str, weight: f64) -> Result<()> {
        let from_id: i64 = self.conn.query_row(
            "SELECT id FROM files WHERE path = ?1",
            params![from.to_string_lossy().as_ref()],
            |row| row.get(0)
        ).with_context(|| format!("From file not found: {}", from.display()))?;
        
        let to_id: i64 = self.conn.query_row(
            "SELECT id FROM files WHERE path = ?1",
            params![to.to_string_lossy().as_ref()],
            |row| row.get(0)
        ).with_context(|| format!("To file not found: {}", to.display()))?;
        
        self.conn.execute(
            r#"
            INSERT INTO dependencies (from_file_id, to_file_id, import_type, weight)
            VALUES (?1, ?2, ?3, ?4)
            ON CONFLICT(from_file_id, to_file_id) DO UPDATE SET
                import_type = excluded.import_type,
                weight = excluded.weight
            "#,
            params![from_id, to_id, import_type, weight],
        ).context("Failed to store dependency")?;
        
        Ok(())
    }
    
    /// Get dependencies for a file
    ///
    /// Returns full FileMetadata for each dependency, ordered by weight (most important first).
    /// If the file doesn't exist or has no dependencies, returns an empty vector.
    pub fn get_dependencies(&self, file_path: &Path) -> Result<Vec<FileMetadata>> {
        let file_id: Option<i64> = self.conn.query_row(
            "SELECT id FROM files WHERE path = ?1",
            params![file_path.to_string_lossy().as_ref()],
            |row| row.get(0)
        ).optional().context("Failed to query file")?;
        
        let file_id = match file_id {
            Some(id) => id,
            None => return Ok(Vec::new()),
        };
        
        let mut stmt = self.conn.prepare(
            r#"
            SELECT 
                f.path, f.language, f.purpose, f.loc, f.complexity, 
                f.last_modified, f.last_author, f.change_frequency, 
                f.bug_hotspot, f.keywords, f.patterns
            FROM dependencies d
            JOIN files f ON d.to_file_id = f.id
            WHERE d.from_file_id = ?1
            ORDER BY d.weight DESC
            "#
        ).context("Failed to prepare dependency query")?;
        
        let rows = stmt.query_map(params![file_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, usize>(3)?,
                row.get::<_, f64>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, f64>(7)?,
                row.get::<_, i32>(8)?,
                row.get::<_, String>(9)?,
                row.get::<_, String>(10)?,
            ))
        }).context("Failed to execute dependency query")?;
        
        let mut deps = Vec::new();
        for row in rows {
            let (path, lang_str, purpose_str, loc, complexity, last_modified, 
                 last_author, change_frequency, bug_hotspot, keywords_json, patterns_json) = 
                row.context("Failed to read dependency row")?;
            
            // Parse enums and JSON fields
            let language: Language = serde_json::from_str(&format!("\"{}\"", lang_str))
                .unwrap_or(Language::Unknown);
            let purpose: FilePurpose = serde_json::from_str(&format!("\"{}\"", purpose_str))
                .unwrap_or(FilePurpose::Unknown);
            let keywords: Vec<String> = serde_json::from_str(&keywords_json)
                .unwrap_or_default();
            let patterns: Vec<String> = serde_json::from_str(&patterns_json)
                .unwrap_or_default();
            
            deps.push(FileMetadata {
                path: PathBuf::from(path),
                language,
                purpose,
                loc,
                complexity,
                last_modified: SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(last_modified as u64),
                last_author,
                change_frequency,
                bug_hotspot: bug_hotspot != 0,
                keywords,
                patterns,
            });
        }
        
        Ok(deps)
    }
    
    /// Query symbols by name with optional filters
    ///
    /// Searches for symbols matching the given name pattern across all files.
    /// Supports partial matching (case-insensitive) and filtering by symbol kind.
    ///
    /// # Arguments
    /// * `name_pattern` - Symbol name to search for (partial match, case-insensitive)
    /// * `kind_filter` - Optional filter by symbol kind (e.g., "function", "struct")
    /// * `max_results` - Maximum number of results to return
    ///
    /// # Returns
    /// Vector of matching symbols ordered by relevance (exact matches first, then partial)
    pub fn query_symbols(
        &self,
        name_pattern: &str,
        kind_filter: Option<&str>,
        max_results: usize,
    ) -> Result<Vec<SymbolInfo>> {
        let mut sql = String::from(
            r#"
            SELECT 
                s.name, s.kind, s.line_start, s.line_end, 
                s.calls, s.called_by, s.uses_types, s.doc_comment, s.complexity,
                f.path
            FROM symbols s
            JOIN files f ON s.file_id = f.id
            WHERE LOWER(s.name) LIKE LOWER(?)
            "#
        );
        
        let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        
        // Add wildcard for partial matching
        let pattern = format!("%{}%", name_pattern);
        params_vec.push(Box::new(pattern));
        
        // Filter by kind if specified
        if let Some(kind) = kind_filter {
            sql.push_str(" AND s.kind = ?");
            params_vec.push(Box::new(kind.to_string()));
        }
        
        // Order by exact match first, then alphabetically
        sql.push_str(
            r#"
            ORDER BY 
                CASE WHEN LOWER(s.name) = LOWER(?) THEN 0 ELSE 1 END,
                s.name
            LIMIT ?
            "#
        );
        params_vec.push(Box::new(name_pattern.to_string()));
        params_vec.push(Box::new(max_results as i64));
        
        let params_refs: Vec<&dyn rusqlite::ToSql> = params_vec.iter()
            .map(|p| p.as_ref() as &dyn rusqlite::ToSql)
            .collect();
        
        let mut stmt = self.conn.prepare(&sql)
            .context("Failed to prepare symbol query")?;
        
        let rows = stmt.query_map(params_refs.as_slice(), |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, usize>(2)?,
                row.get::<_, usize>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, Option<String>>(7)?,
                row.get::<_, u32>(8)?,
                row.get::<_, String>(9)?,
            ))
        }).context("Failed to execute symbol query")?;
        
        let mut symbols = Vec::new();
        
        for row in rows {
            let (name, kind, line_start, line_end, calls_json, called_by_json,
                 uses_types_json, doc_comment, complexity, file_path) = 
                row.context("Failed to read symbol row")?;
            
            let calls: Vec<String> = serde_json::from_str(&calls_json)
                .unwrap_or_default();
            let called_by: Vec<String> = serde_json::from_str(&called_by_json)
                .unwrap_or_default();
            let uses_types: Vec<String> = serde_json::from_str(&uses_types_json)
                .unwrap_or_default();
            
            symbols.push(SymbolInfo {
                name,
                kind,
                file: PathBuf::from(file_path),
                line_range: (line_start, line_end),
                calls,
                called_by,
                uses_types,
                doc_comment,
                complexity,
            });
        }
        
        Ok(symbols)
    }
    
    /// Enrich context items with symbols and excerpts
    ///
    /// Takes a list of context items and fills in their symbol lists and
    /// optionally extracts relevant excerpts from the files.
    ///
    /// # Arguments
    /// * `items` - Mutable slice of context items to enrich
    /// * `extract_excerpts` - Whether to extract file excerpts
    /// * `max_excerpt_lines` - Maximum lines per excerpt
    ///
    /// # Returns
    /// Number of items successfully enriched
    pub fn enrich_context_items(
        &self,
        items: &mut [ContextItem],
        extract_excerpts: bool,
        max_excerpt_lines: usize,
    ) -> Result<usize> {
        let mut enriched = 0;

        for item in items.iter_mut() {
            // Get symbols for this file
            if let Ok(symbols) = self.get_symbols(&item.file) {
                item.symbols = symbols.into_iter()
                    .map(|s| format!("{}::{}", s.kind, s.name))
                    .collect();
            }

            // Extract excerpt if requested
            if extract_excerpts {
                if let Ok(content) = std::fs::read_to_string(&item.file) {
                    let lines: Vec<&str> = content.lines().collect();
                    
                    if lines.len() <= max_excerpt_lines {
                        // File is small enough, include all
                        item.excerpt = content.clone();
                        item.line_range = (0, lines.len());
                    } else {
                        // Extract first N lines as preview
                        let excerpt_lines = &lines[..max_excerpt_lines];
                        item.excerpt = excerpt_lines.join("\n");
                        item.line_range = (0, max_excerpt_lines);
                    }
                }
            }

            enriched += 1;
        }

        Ok(enriched)
    }

    /// Query files with full enrichment (symbols and excerpts)
    ///
    /// Convenience method that queries files and automatically enriches them
    /// with symbols and excerpts.
    pub fn query_files_enriched(
        &self,
        query: &ContextQuery,
        extract_excerpts: bool,
        max_excerpt_lines: usize,
    ) -> Result<Vec<ContextItem>> {
        let mut items = self.query_files(query)?;
        self.enrich_context_items(&mut items, extract_excerpts, max_excerpt_lines)?;
        Ok(items)
    }

    /// Get statistics about the metadata store
    pub fn get_stats(&self) -> Result<StoreStats> {
        let file_count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM files",
            [],
            |row| row.get(0)
        ).context("Failed to count files")?;
        
        let symbol_count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM symbols",
            [],
            |row| row.get(0)
        ).context("Failed to count symbols")?;
        
        let dependency_count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM dependencies",
            [],
            |row| row.get(0)
        ).context("Failed to count dependencies")?;
        
        let pattern_count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM patterns",
            [],
            |row| row.get(0)
        ).context("Failed to count patterns")?;
        
        // Get last scan time (most recent indexed_at timestamp)
        // Note: MAX() returns NULL when table is empty, so we handle it in the row extraction
        let last_scan_time: Option<i64> = self.conn.query_row(
            "SELECT MAX(indexed_at) FROM files",
            [],
            |row| row.get::<_, Option<i64>>(0)
        ).context("Failed to get last scan time")?;
        
        Ok(StoreStats {
            file_count: file_count as usize,
            symbol_count: symbol_count as usize,
            dependency_count: dependency_count as usize,
            pattern_count: pattern_count as usize,
            last_scan_time: last_scan_time.map(|ts| {
                SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(ts as u64)
            }),
        })
    }
    
    /// Get the database file path (if not in-memory)
    pub fn db_path(&self) -> Option<&std::path::Path> {
        // SQLite doesn't expose the path directly, so this would need to be stored
        // For now, return None - caller should track the path they passed to new()
        None
    }
    
    /// Create docs tables if they don't exist
    pub fn ensure_docs_tables(&self) -> Result<()> {
        self.conn.execute_batch(r#"
            CREATE TABLE IF NOT EXISTS docs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                path TEXT UNIQUE NOT NULL,
                title TEXT,
                word_count INTEGER DEFAULT 0,
                heading_count INTEGER DEFAULT 0,
                last_modified INTEGER NOT NULL,
                indexed_at INTEGER NOT NULL
            );
            
            CREATE TABLE IF NOT EXISTS doc_sections (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                doc_id INTEGER NOT NULL REFERENCES docs(id) ON DELETE CASCADE,
                heading TEXT NOT NULL,
                level INTEGER NOT NULL,
                line_start INTEGER NOT NULL,
                line_end INTEGER,
                content TEXT NOT NULL,
                word_count INTEGER DEFAULT 0,
                content_normalized TEXT,
                embedding_vector TEXT,
                embedding_length REAL DEFAULT 0.0,
                neural_embedding BLOB,
                UNIQUE(doc_id, line_start)
            );
            
            -- IDF scores table for TF-IDF calculations
            CREATE TABLE IF NOT EXISTS idf_scores (
                term TEXT PRIMARY KEY,
                idf_score REAL NOT NULL,
                doc_frequency INTEGER NOT NULL
            );
            
            -- Metadata for IDF calculation
            CREATE TABLE IF NOT EXISTS doc_metadata (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            
            CREATE INDEX IF NOT EXISTS idx_docs_path ON docs(path);
            CREATE INDEX IF NOT EXISTS idx_doc_sections_doc ON doc_sections(doc_id);
            CREATE INDEX IF NOT EXISTS idx_doc_sections_content ON doc_sections(content_normalized);
            CREATE INDEX IF NOT EXISTS idx_doc_sections_neural ON doc_sections(neural_embedding);
        "#).context("Failed to create docs tables")?;
        
        Ok(())
    }
    
    /// Store a parsed document
    pub fn store_doc(&self, doc: &super::doc_parser::ParsedDoc, last_modified: i64) -> Result<i64> {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        
        // Delete existing doc and sections first (cascade won't work without foreign key enforcement)
        self.conn.execute("DELETE FROM doc_sections WHERE doc_id IN (SELECT id FROM docs WHERE path = ?1)", [&doc.path])?;
        self.conn.execute("DELETE FROM docs WHERE path = ?1", [&doc.path])?;
        
        // Insert new doc
        self.conn.execute(
            r#"INSERT INTO docs (path, title, word_count, heading_count, last_modified, indexed_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6)"#,
            params![
                doc.path,
                doc.title,
                doc.word_count as i64,
                doc.sections.len() as i64,
                last_modified,
                now
            ],
        )?;
        
        let doc_id = self.conn.last_insert_rowid();
        
        // Insert sections (OR REPLACE handles duplicate line_start from parser edge cases)
        for section in &doc.sections {
            let normalized = super::doc_parser::normalize_for_search(&section.content);
            self.conn.execute(
                r#"INSERT OR REPLACE INTO doc_sections 
                   (doc_id, heading, level, line_start, line_end, content, word_count, content_normalized)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"#,
                params![
                    doc_id,
                    section.heading,
                    section.level as i64,
                    section.line_start as i64,
                    section.line_end as i64,
                    section.content,
                    section.word_count as i64,
                    normalized
                ],
            )?;
        }
        
        Ok(doc_id)
    }
    
    /// Search docs by keyword
    pub fn search_docs(&self, query: &str, limit: usize) -> Result<Vec<DocSearchResult>> {
        let normalized_query = super::doc_parser::normalize_for_search(query);
        let search_pattern = format!("%{}%", normalized_query);
        
        let mut stmt = self.conn.prepare(r#"
            SELECT d.path, d.title, s.heading, s.content, s.line_start
            FROM doc_sections s
            JOIN docs d ON d.id = s.doc_id
            WHERE s.content_normalized LIKE ?1
            ORDER BY s.level ASC, d.path ASC
            LIMIT ?2
        "#)?;
        
        let results = stmt.query_map(params![search_pattern, limit as i64], |row| {
            Ok(DocSearchResult {
                path: row.get(0)?,
                title: row.get(1)?,
                heading: row.get(2)?,
                content_preview: row.get::<_, String>(3)?
                    .chars()
                    .take(200)
                    .collect(),
                line: row.get(4)?,
                similarity: None, // Keyword search doesn't have similarity
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
        
        Ok(results)
    }
    
    /// Get doc count
    pub fn doc_count(&self) -> Result<usize> {
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM docs",
            [],
            |row| row.get(0)
        ).unwrap_or(0);
        Ok(count as usize)
    }
    
    /// Get embedding statistics
    pub fn get_embedding_stats(&self) -> Result<EmbeddingStats> {
        let symbol_count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM symbol_embeddings",
            [],
            |row| row.get(0)
        ).unwrap_or(0);
        
        let symbol_dims: i64 = self.conn.query_row(
            "SELECT COALESCE(length(embedding)/4, 0) FROM symbol_embeddings LIMIT 1",
            [],
            |row| row.get(0)
        ).unwrap_or(0);
        
        let file_count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM file_embeddings",
            [],
            |row| row.get(0)
        ).unwrap_or(0);
        
        let file_dims: i64 = self.conn.query_row(
            "SELECT COALESCE(length(embedding)/4, 0) FROM file_embeddings LIMIT 1",
            [],
            |row| row.get(0)
        ).unwrap_or(0);
        
        // Doc section embeddings can be stored in three formats:
        // 1. BLOB neural_embedding - Ollama embeddings (768 dims)
        // 2. TEXT embedding_vector (JSON) - TF-IDF embeddings (variable dims)
        // 3. Both (neural takes precedence in search)
        
        // Count neural embeddings first
        let neural_count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM doc_sections WHERE neural_embedding IS NOT NULL",
            [],
            |row| row.get(0)
        ).unwrap_or(0);
        
        let neural_dims: i64 = self.conn.query_row(
            "SELECT COALESCE(length(neural_embedding) / 4, 0) FROM doc_sections 
             WHERE neural_embedding IS NOT NULL LIMIT 1",
            [],
            |row| row.get(0)
        ).unwrap_or(0);
        
        // Count TF-IDF embeddings (fallback)
        let tfidf_count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM doc_sections WHERE embedding_vector IS NOT NULL",
            [],
            |row| row.get(0)
        ).unwrap_or(0);
        
        let tfidf_dims: i64 = if tfidf_count > 0 {
            self.conn.query_row(
                r#"SELECT COUNT(*) FROM json_each(
                    (SELECT embedding_vector FROM doc_sections 
                     WHERE embedding_vector IS NOT NULL LIMIT 1)
                )"#,
                [],
                |row| row.get(0)
            ).unwrap_or(0)
        } else {
            0
        };
        
        // Use neural if available, otherwise TF-IDF
        let (section_count, section_dims) = if neural_count > 0 {
            (neural_count, neural_dims)
        } else {
            (tfidf_count, tfidf_dims)
        };
        
        let total_symbols: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM symbols", [], |row| row.get(0)
        ).unwrap_or(0);
        
        let total_files: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM files", [], |row| row.get(0)
        ).unwrap_or(0);
        
        let total_sections: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM doc_sections", [], |row| row.get(0)
        ).unwrap_or(0);
        
        Ok(EmbeddingStats {
            symbol_count: symbol_count as usize,
            symbol_dims: symbol_dims as usize,
            total_symbols: total_symbols as usize,
            file_count: file_count as usize,
            file_dims: file_dims as usize,
            total_files: total_files as usize,
            section_count: section_count as usize,
            section_dims: section_dims as usize,
            total_sections: total_sections as usize,
        })
    }
    
    /// List embedded symbols with preview
    pub fn list_embedded_symbols(&self, limit: usize) -> Result<Vec<EmbeddedItemPreview>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.name, s.kind, substr(se.embed_text, 1, 60) 
             FROM symbols s 
             JOIN symbol_embeddings se ON se.symbol_id = s.id 
             LIMIT ?"
        )?;
        
        let results = stmt.query_map([limit as i64], |row| {
            Ok(EmbeddedItemPreview {
                name: row.get(0)?,
                kind: row.get(1)?,
                preview: row.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
        
        Ok(results)
    }
    
    /// List embedded files with preview
    pub fn list_embedded_files(&self, limit: usize) -> Result<Vec<EmbeddedItemPreview>> {
        let mut stmt = self.conn.prepare(
            "SELECT f.path, f.language, substr(fe.embed_text, 1, 60) 
             FROM files f 
             JOIN file_embeddings fe ON fe.file_id = f.id 
             LIMIT ?"
        )?;
        
        let results = stmt.query_map([limit as i64], |row| {
            let path: String = row.get(0)?;
            let short_path = path.split('/').last().unwrap_or(&path).to_string();
            Ok(EmbeddedItemPreview {
                name: short_path,
                kind: row.get(1)?,
                preview: row.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
        
        Ok(results)
    }
    
    /// List embedded doc sections with preview
    pub fn list_embedded_sections(&self, limit: usize) -> Result<Vec<EmbeddedItemPreview>> {
        // Prefer neural embeddings, fall back to TF-IDF
        let mut stmt = self.conn.prepare(
            "SELECT d.path, s.heading, substr(s.content, 1, 50)
             FROM doc_sections s
             JOIN docs d ON d.id = s.doc_id
             WHERE (s.neural_embedding IS NOT NULL OR (s.embedding_vector IS NOT NULL AND s.embedding_vector != ''))
             LIMIT ?"
        )?;
        
        let results = stmt.query_map([limit as i64], |row| {
            let path: String = row.get(0)?;
            let short_path = path.split('/').last().unwrap_or(&path).to_string();
            let heading: String = row.get(1)?;
            Ok(EmbeddedItemPreview {
                name: format!("{} > {}", short_path, heading),
                kind: "doc".to_string(),
                preview: row.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
        
        Ok(results)
    }
    
    /// Get relevant doc sections for agent context
    ///
    /// Searches for documentation sections relevant to the given prompt text
    /// and returns them formatted for inclusion in agent context.
    /// Uses semantic search if embeddings are available, falls back to keyword search.
    ///
    /// # Arguments
    /// * `prompt` - The prompt text to search for relevant documentation
    /// * `max_sections` - Maximum number of sections to return
    ///
    /// # Returns
    /// Vector of formatted documentation strings ready for context injection
    pub fn get_docs_for_context(&self, prompt: &str, max_sections: usize) -> Result<Vec<String>> {
        // Try semantic search first if embeddings are available
        let results = match self.search_docs_semantic(prompt, max_sections) {
            Ok(results) if !results.is_empty() => results,
            _ => {
                // Fall back to keyword search
                self.search_docs(prompt, max_sections)?
            }
        };
        
        Ok(results.iter().map(|r| {
            format!(
                "## {} (from {})\n\n{}",
                r.heading,
                r.path,
                r.content_preview
            )
        }).collect())
    }
    
    /// Search docs using semantic similarity (neural or TF-IDF embeddings)
    ///
    /// Tries neural embeddings first (if available), then falls back to TF-IDF.
    /// Returns empty if no embeddings available (caller will use keyword search).
    pub fn search_docs_semantic(&self, query: &str, limit: usize) -> Result<Vec<DocSearchResult>> {
        // Try neural embeddings first
        let neural_count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM doc_sections WHERE neural_embedding IS NOT NULL",
            [],
            |row| row.get(0)
        ).unwrap_or(0);
        
        if neural_count > 0 {
            // Use neural embeddings
            return self.search_docs_neural(query, limit);
        }
        
        // Fall back to TF-IDF embeddings
        self.search_docs_tfidf(query, limit)
    }
    
    /// Search docs using neural embeddings (Ollama)
    fn search_docs_neural(&self, query: &str, limit: usize) -> Result<Vec<DocSearchResult>> {
        // Generate query embedding - use block_in_place if already in async context
        let query_embedding = match tokio::runtime::Handle::try_current() {
            Ok(handle) => {
                // Already in async context, use block_in_place to avoid nested runtime panic
                tokio::task::block_in_place(|| {
                    handle.block_on(super::embeddings::generate_embedding(query))
                })?
            }
            Err(_) => {
                // No runtime, create one
                let rt = tokio::runtime::Runtime::new()
                    .context("Failed to create tokio runtime")?;
                rt.block_on(super::embeddings::generate_embedding(query))?
            }
        };
        
        // Query all sections with neural embeddings
        let mut stmt = self.conn.prepare(r#"
            SELECT d.path, d.title, s.heading, s.content, s.line_start, s.neural_embedding
            FROM doc_sections s
            JOIN docs d ON d.id = s.doc_id
            WHERE s.neural_embedding IS NOT NULL
        "#)?;
        
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, Vec<u8>>(5)?,
            ))
        })?;
        
        let mut results_with_scores = Vec::new();
        
        for row in rows {
            let (path, title, heading, content, line, embedding_bytes) = row?;
            
            // Convert bytes back to f32 vector
            let section_embedding: Vec<f32> = embedding_bytes
                .chunks_exact(4)
                .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
                .collect();
            
            // Calculate cosine similarity
            let similarity = cosine_similarity(&query_embedding, &section_embedding);
            
            // Threshold: 50% minimum match for neural embeddings
            if similarity > 0.5 {
                results_with_scores.push((
                    DocSearchResult {
                        path,
                        title,
                        heading,
                        content_preview: content.chars().take(200).collect(),
                        line,
                        similarity: Some(similarity),
                    },
                    similarity,
                ));
            }
        }
        
        // Sort by similarity descending
        results_with_scores.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        
        Ok(results_with_scores.into_iter()
            .take(limit)
            .map(|(result, _)| result)
            .collect())
    }
    
    /// Search docs using TF-IDF embeddings (fallback)
    fn search_docs_tfidf(&self, query: &str, limit: usize) -> Result<Vec<DocSearchResult>> {
        use super::embeddings::TfIdfVector;
        
        // Load IDF scores from database
        let idf_scores = self.load_idf_scores()?;
        
        if idf_scores.is_empty() {
            // No embeddings available, return empty (caller will fall back to keyword search)
            return Ok(Vec::new());
        }
        
        // Create query vector
        let query_vector = TfIdfVector::from_text(query, &idf_scores);
        
        // Query all sections with embeddings
        let mut stmt = self.conn.prepare(r#"
            SELECT d.path, d.title, s.heading, s.content, s.line_start,
                   s.embedding_vector, s.embedding_length
            FROM doc_sections s
            JOIN docs d ON d.id = s.doc_id
            WHERE s.embedding_vector IS NOT NULL
        "#)?;
        
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, f64>(6)?,
            ))
        })?;
        
        let mut results_with_scores = Vec::new();
        
        for row in rows {
            let (path, title, heading, content, line, embedding_json, embedding_length) = 
                row.context("Failed to read doc section row")?;
            
            // Deserialize embedding
            let section_vector = TfIdfVector::from_json(&embedding_json, embedding_length)
                .context("Failed to deserialize embedding")?;
            
            // Calculate similarity
            let similarity = query_vector.cosine_similarity(&section_vector);
            
            // Only include if similarity is above threshold (0.5 = 50% match minimum)
            // TF-IDF produces higher scores than neural embeddings, so needs higher threshold
            if similarity > 0.5 {
                results_with_scores.push((
                    DocSearchResult {
                        path,
                        title,
                        heading,
                        content_preview: content.chars().take(200).collect(),
                        line,
                        similarity: Some(similarity as f32),
                    },
                    similarity,
                ));
            }
        }
        
        // Sort by similarity descending
        results_with_scores.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        
        // Take top results
        Ok(results_with_scores.into_iter()
            .take(limit)
            .map(|(result, _)| result)
            .collect())
    }
    
    /// Load IDF scores from database
    fn load_idf_scores(&self) -> Result<std::collections::HashMap<String, f64>> {
        let mut stmt = self.conn.prepare("SELECT term, idf_score FROM idf_scores")?;
        
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?))
        })?;
        
        let mut scores = std::collections::HashMap::new();
        for row in rows {
            let (term, score) = row?;
            scores.insert(term, score);
        }
        
        Ok(scores)
    }
    
    /// Store IDF scores to database
    fn store_idf_scores(&self, idf_scores: &std::collections::HashMap<String, f64>) -> Result<()> {
        // Clear old scores
        self.conn.execute("DELETE FROM idf_scores", [])?;
        
        // Insert new scores
        let mut stmt = self.conn.prepare(
            "INSERT INTO idf_scores (term, idf_score, doc_frequency) VALUES (?1, ?2, 1)"
        )?;
        
        for (term, score) in idf_scores {
            stmt.execute(params![term, score])?;
        }
        
        Ok(())
    }
    
    /// Recompute embeddings for all doc sections
    ///
    /// This should be called after indexing new documents to update
    /// the TF-IDF embeddings and IDF scores.
    pub fn recompute_doc_embeddings(&self) -> Result<usize> {
        use super::embeddings::{IdfCalculator, TfIdfVector};
        
        // Step 1: Calculate IDF scores from all sections
        let mut idf_calc = IdfCalculator::new();
        
        let mut stmt = self.conn.prepare("SELECT content FROM doc_sections")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        
        for row in rows {
            let content = row?;
            idf_calc.add_document(&content);
        }
        
        let idf_scores = idf_calc.calculate_idf();
        
        // Store IDF scores
        self.store_idf_scores(&idf_scores)?;
        
        // Step 2: Compute and store embeddings for each section
        let mut stmt = self.conn.prepare("SELECT id, content FROM doc_sections")?;
        let rows: Vec<_> = stmt.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?.collect::<Result<_, _>>()?;
        
        let mut updated = 0;
        
        for (id, content) in rows {
            let vector = TfIdfVector::from_text(&content, &idf_scores);
            let vector_json = vector.to_json()?;
            
            self.conn.execute(
                "UPDATE doc_sections SET embedding_vector = ?1, embedding_length = ?2 WHERE id = ?3",
                params![vector_json, vector.length, id],
            )?;
            
            updated += 1;
        }
        
        Ok(updated)
    }
    
    /// Store a complete scan result atomically
    ///
    /// Persists all files, symbols, and dependencies from a scan result in a single
    /// transaction. For files that already exist, clears old symbols and dependencies
    /// before inserting new ones to ensure consistency.
    ///
    /// # Arguments
    /// * `scan` - The scan result containing files, symbols, and dependencies
    ///
    /// # Returns
    /// Number of files stored
    ///
    /// # Errors
    /// Returns error if database operations fail. Transaction is rolled back on error.
    pub fn store_scan_result(&mut self, scan: &ScanResult) -> Result<usize> {
        // Begin transaction for atomicity
        let tx = self.conn.transaction()
            .context("Failed to begin transaction")?;
        
        let mut files_stored = 0;
        
        // Step 1: Store all files first (needed for foreign key references)
        for file_meta in &scan.files {
            let now = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_secs() as i64;
            
            let last_modified = file_meta.last_modified
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_secs() as i64;
            
            let keywords_json = serde_json::to_string(&file_meta.keywords)
                .context("Failed to serialize keywords")?;
            let patterns_json = serde_json::to_string(&file_meta.patterns)
                .context("Failed to serialize patterns")?;
            
            // Insert or update file
            tx.execute(
                r#"
                INSERT INTO files 
                    (path, language, purpose, loc, complexity, last_modified, last_author,
                     change_frequency, bug_hotspot, keywords, patterns, indexed_at, updated_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                ON CONFLICT(path) DO UPDATE SET
                    language = excluded.language,
                    purpose = excluded.purpose,
                    loc = excluded.loc,
                    complexity = excluded.complexity,
                    last_modified = excluded.last_modified,
                    last_author = excluded.last_author,
                    change_frequency = excluded.change_frequency,
                    bug_hotspot = excluded.bug_hotspot,
                    keywords = excluded.keywords,
                    patterns = excluded.patterns,
                    updated_at = excluded.updated_at
                "#,
                params![
                    file_meta.path.to_string_lossy().as_ref(),
                    format!("{:?}", file_meta.language),
                    format!("{:?}", file_meta.purpose),
                    file_meta.loc,
                    file_meta.complexity,
                    last_modified,
                    file_meta.last_author.as_deref(),
                    file_meta.change_frequency,
                    file_meta.bug_hotspot as i32,
                    keywords_json,
                    patterns_json,
                    now,
                    now,
                ],
            ).with_context(|| format!("Failed to store file: {}", file_meta.path.display()))?;
            
            files_stored += 1;
        }
        
        // Step 2: Clear old symbols and dependencies for updated files
        // This ensures we don't have stale data when files are rescanned
        for file_meta in &scan.files {
            let file_id: Option<i64> = tx.query_row(
                "SELECT id FROM files WHERE path = ?1",
                params![file_meta.path.to_string_lossy().as_ref()],
                |row| row.get(0)
            ).optional()
            .with_context(|| format!("Failed to query file id for {}", file_meta.path.display()))?;
            
            if let Some(file_id) = file_id {
                // Delete old symbols (CASCADE will handle related data)
                tx.execute(
                    "DELETE FROM symbols WHERE file_id = ?1",
                    params![file_id],
                ).with_context(|| format!("Failed to delete old symbols for {}", file_meta.path.display()))?;
                
                // Delete old dependencies (both incoming and outgoing)
                tx.execute(
                    "DELETE FROM dependencies WHERE from_file_id = ?1 OR to_file_id = ?1",
                    params![file_id],
                ).with_context(|| format!("Failed to delete old dependencies for {}", file_meta.path.display()))?;
                
                // Delete old patterns
                tx.execute(
                    "DELETE FROM patterns WHERE file_id = ?1",
                    params![file_id],
                ).with_context(|| format!("Failed to delete old patterns for {}", file_meta.path.display()))?;
            }
        }
        
        // Step 3: Store symbols
        for symbol in &scan.symbols {
            // Get file_id for this symbol
            let file_id: i64 = tx.query_row(
                "SELECT id FROM files WHERE path = ?1",
                params![symbol.file.to_string_lossy().as_ref()],
                |row| row.get(0)
            ).with_context(|| format!("File not found for symbol {}: {}", symbol.name, symbol.file.display()))?;
            
            let calls_json = serde_json::to_string(&symbol.calls)
                .context("Failed to serialize calls")?;
            let called_by_json = serde_json::to_string(&symbol.called_by)
                .context("Failed to serialize called_by")?;
            let uses_types_json = serde_json::to_string(&symbol.uses_types)
                .context("Failed to serialize uses_types")?;
            
            // Build signature from symbol info (simplified)
            let signature = format!("{} {}", symbol.kind, symbol.name);
            
            tx.execute(
                r#"
                INSERT INTO symbols 
                    (name, kind, file_id, file_path, line_start, line_end, signature, docstring,
                     calls, called_by, uses_types, doc_comment, complexity)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                "#,
                params![
                    &symbol.name,
                    &symbol.kind,
                    file_id,
                    symbol.file.to_string_lossy().as_ref(),
                    symbol.line_range.0,
                    symbol.line_range.1,
                    signature,
                    symbol.doc_comment.as_deref(),
                    calls_json,
                    called_by_json,
                    uses_types_json,
                    symbol.doc_comment.as_deref(),
                    symbol.complexity,
                ],
            ).with_context(|| format!("Failed to store symbol: {}", symbol.name))?;
        }
        
        // Step 4: Store dependencies
        for dep in &scan.dependencies {
            // Get file IDs
            let from_id: i64 = tx.query_row(
                "SELECT id FROM files WHERE path = ?1",
                params![dep.from.to_string_lossy().as_ref()],
                |row| row.get(0)
            ).with_context(|| format!("From file not found: {}", dep.from.display()))?;
            
            let to_id: i64 = tx.query_row(
                "SELECT id FROM files WHERE path = ?1",
                params![dep.to.to_string_lossy().as_ref()],
                |row| row.get(0)
            ).with_context(|| format!("To file not found: {}", dep.to.display()))?;
            
            tx.execute(
                r#"
                INSERT INTO dependencies (from_file_id, to_file_id, import_type, weight)
                VALUES (?1, ?2, ?3, ?4)
                ON CONFLICT(from_file_id, to_file_id) DO UPDATE SET
                    import_type = excluded.import_type,
                    weight = excluded.weight
                "#,
                params![from_id, to_id, &dep.import_type, dep.weight],
            ).with_context(|| format!("Failed to store dependency: {} -> {}", dep.from.display(), dep.to.display()))?;
        }
        
        // Step 5: Store patterns
        for pattern in &scan.patterns {
            // Get file_id
            let file_id: i64 = tx.query_row(
                "SELECT id FROM files WHERE path = ?1",
                params![pattern.file.to_string_lossy().as_ref()],
                |row| row.get(0)
            ).with_context(|| format!("File not found for pattern {}: {}", pattern.name, pattern.file.display()))?;
            
            let locations_json = serde_json::to_string(&pattern.locations)
                .context("Failed to serialize pattern locations")?;
            
            tx.execute(
                r#"
                INSERT INTO patterns (name, description, file_id, locations)
                VALUES (?1, ?2, ?3, ?4)
                "#,
                params![
                    &pattern.name,
                    &pattern.description,
                    file_id,
                    locations_json,
                ],
            ).with_context(|| format!("Failed to store pattern: {}", pattern.name))?;
        }
        
        // Commit transaction
        tx.commit()
            .context("Failed to commit transaction")?;
        
        Ok(files_stored)
    }
    
    // ========================================================================
    // Semantic Search Methods (Phase 1-3)
    // ========================================================================
    
    /// Store embedding for a symbol (Phase 1)
    pub fn store_symbol_embedding(
        &self,
        symbol_id: i64,
        embedding: &[f32],
        embed_text: &str,
    ) -> Result<()> {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        
        // Convert f32 slice to bytes using bytemuck
        let embedding_bytes: Vec<u8> = embedding.iter()
            .flat_map(|f| f.to_le_bytes())
            .collect();
        
        self.conn.execute(
            r#"INSERT OR REPLACE INTO symbol_embeddings 
               (symbol_id, embedding, embed_text, created_at)
               VALUES (?1, ?2, ?3, ?4)"#,
            params![symbol_id, embedding_bytes, embed_text, now],
        )?;
        
        Ok(())
    }
    
    /// Store embedding for a file (Phase 2)
    pub fn store_file_embedding(
        &self,
        file_id: i64,
        embedding: &[f32],
        embed_text: &str,
    ) -> Result<()> {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        
        let embedding_bytes: Vec<u8> = embedding.iter()
            .flat_map(|f| f.to_le_bytes())
            .collect();
        
        self.conn.execute(
            r#"INSERT OR REPLACE INTO file_embeddings 
               (file_id, embedding, embed_text, created_at)
               VALUES (?1, ?2, ?3, ?4)"#,
            params![file_id, embedding_bytes, embed_text, now],
        )?;
        
        Ok(())
    }
    
    /// Get all symbols for embedding generation (Phase 1)
    pub fn get_all_symbols_for_embedding(&self) -> Result<Vec<SymbolEmbedInfo>> {
        let mut stmt = self.conn.prepare(r#"
            SELECT s.id, s.name, s.kind, s.file_path, s.signature, s.docstring
            FROM symbols s
            LEFT JOIN symbol_embeddings se ON se.symbol_id = s.id
            WHERE se.symbol_id IS NULL
        "#)?;
        
        let results = stmt.query_map([], |row| {
            Ok(SymbolEmbedInfo {
                id: row.get(0)?,
                name: row.get(1)?,
                kind: row.get(2)?,
                file_path: row.get(3)?,
                signature: row.get(4)?,
                docstring: row.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
        
        Ok(results)
    }
    
    /// Get all files for embedding generation (Phase 2)
    pub fn get_all_files_for_embedding(&self) -> Result<Vec<FileEmbedInfo>> {
        let mut stmt = self.conn.prepare(r#"
            SELECT f.id, f.path, f.language, f.purpose, f.keywords
            FROM files f
            LEFT JOIN file_embeddings fe ON fe.file_id = f.id
            WHERE fe.file_id IS NULL
        "#)?;
        
        let results = stmt.query_map([], |row| {
            Ok(FileEmbedInfo {
                id: row.get(0)?,
                path: row.get(1)?,
                language: row.get(2)?,
                purpose: row.get(3)?,
                keywords: row.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
        
        Ok(results)
    }
    
    /// Semantic search symbols by query embedding (Phase 1)
    pub fn semantic_search_symbols(
        &self,
        query_embedding: &[f32],
        limit: usize,
    ) -> Result<Vec<SymbolSearchResult>> {
        // Get all symbol embeddings and compute cosine similarity
        let mut stmt = self.conn.prepare(r#"
            SELECT s.id, s.name, s.kind, s.file_path, s.line_start, se.embedding
            FROM symbols s
            JOIN symbol_embeddings se ON se.symbol_id = s.id
        "#)?;
        
        let mut results: Vec<(f32, SymbolSearchResult)> = stmt
            .query_map([], |row| {
                let embedding_bytes: Vec<u8> = row.get(5)?;
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                    embedding_bytes,
                ))
            })?
            .filter_map(|r| r.ok())
            .map(|(id, name, kind, path, line, emb_bytes)| {
                let stored_emb: Vec<f32> = emb_bytes
                    .chunks_exact(4)
                    .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
                    .collect();
                let similarity = cosine_similarity(query_embedding, &stored_emb);
                (similarity, SymbolSearchResult {
                    id,
                    name,
                    kind,
                    file_path: path,
                    line: line as usize,
                    similarity,
                })
            })
            .collect();
        
        // Sort by similarity descending
        results.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        
        Ok(results.into_iter().take(limit).map(|(_, r)| r).collect())
    }
    
    /// Semantic search files by query embedding (Phase 2)
    pub fn semantic_search_files(
        &self,
        query_embedding: &[f32],
        limit: usize,
    ) -> Result<Vec<FileSearchResult>> {
        let mut stmt = self.conn.prepare(r#"
            SELECT f.id, f.path, f.language, f.purpose, fe.embedding
            FROM files f
            JOIN file_embeddings fe ON fe.file_id = f.id
        "#)?;
        
        let mut results: Vec<(f32, FileSearchResult)> = stmt
            .query_map([], |row| {
                let embedding_bytes: Vec<u8> = row.get(4)?;
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    embedding_bytes,
                ))
            })?
            .filter_map(|r| r.ok())
            .map(|(id, path, lang, purpose, emb_bytes)| {
                let stored_emb: Vec<f32> = emb_bytes
                    .chunks_exact(4)
                    .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
                    .collect();
                let similarity = cosine_similarity(query_embedding, &stored_emb);
                (similarity, FileSearchResult {
                    id,
                    path,
                    language: lang,
                    purpose,
                    similarity,
                })
            })
            .collect();
        
        results.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        
        Ok(results.into_iter().take(limit).map(|(_, r)| r).collect())
    }
    
    /// Store neural embedding for a doc section
    pub fn store_doc_section_embedding(
        &self,
        section_id: i64,
        embedding: &[f32],
    ) -> Result<()> {
        let embedding_bytes: Vec<u8> = embedding.iter()
            .flat_map(|f| f.to_le_bytes())
            .collect();
        
        self.conn.execute(
            "UPDATE doc_sections SET neural_embedding = ?1 WHERE id = ?2",
            params![embedding_bytes, section_id],
        )?;
        
        Ok(())
    }
    
    /// Get doc sections without neural embeddings
    pub fn get_doc_sections_for_embedding(&self) -> Result<Vec<DocSectionForEmbed>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, heading, content FROM doc_sections WHERE neural_embedding IS NULL"
        )?;
        
        let results = stmt.query_map([], |row| {
            Ok(DocSectionForEmbed {
                id: row.get(0)?,
                heading: row.get(1)?,
                content: row.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
        
        Ok(results)
    }
    
    /// Unified semantic search across all content types (Phase 3)
    pub fn semantic_search_all(
        &self,
        query_embedding: &[f32],
        limit: usize,
    ) -> Result<Vec<SemanticResult>> {
        let mut all_results = Vec::new();
        
        // Search docs (using existing TF-IDF semantic search)
        // Note: We don't have a query string here, so skip docs for now
        // In a full implementation, we'd convert the embedding back to a query
        
        // Search symbols
        if let Ok(symbols) = self.semantic_search_symbols(query_embedding, limit) {
            all_results.extend(symbols.into_iter().map(SemanticResult::Symbol));
        }
        
        // Search files
        if let Ok(files) = self.semantic_search_files(query_embedding, limit) {
            all_results.extend(files.into_iter().map(SemanticResult::File));
        }
        
        // Sort all by similarity
        all_results.sort_by(|a, b| {
            b.similarity().partial_cmp(&a.similarity()).unwrap_or(std::cmp::Ordering::Equal)
        });
        
        Ok(all_results.into_iter().take(limit).collect())
    }
}

/// Cosine similarity between two vectors
fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    
    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let mag_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let mag_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    
    if mag_a == 0.0 || mag_b == 0.0 {
        0.0
    } else {
        dot / (mag_a * mag_b)
    }
}

/// File metadata for storage
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileMetadata {
    pub path: PathBuf,
    pub language: Language,
    pub purpose: FilePurpose,
    pub loc: usize,
    pub complexity: f64,
    pub last_modified: SystemTime,
    pub last_author: Option<String>,
    pub change_frequency: f64,
    pub bug_hotspot: bool,
    pub keywords: Vec<String>,
    pub patterns: Vec<String>,
}

/// Symbol information (function, struct, etc.)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolInfo {
    pub name: String,
    pub kind: String,
    pub file: PathBuf,
    pub line_range: (usize, usize),
    pub calls: Vec<String>,
    pub called_by: Vec<String>,
    pub uses_types: Vec<String>,
    pub doc_comment: Option<String>,
    pub complexity: u32,
}

/// Query for context assembly
#[derive(Debug, Clone, Default)]
pub struct ContextQuery {
    pub keywords: Vec<String>,
    pub language: Option<Language>,
    pub file_purpose: Option<FilePurpose>,
    pub max_results: usize,
    /// Minimum relevance score threshold (0.0-1.0)
    pub min_relevance: f64,
    /// Boost score for recently modified files
    pub recency_boost: bool,
    /// Include files with high change frequency (active development)
    pub prefer_active_files: bool,
}

impl ContextQuery {
    /// Create a new context query
    pub fn new() -> Self {
        Self {
            keywords: Vec::new(),
            language: None,
            file_purpose: None,
            max_results: 20,
            min_relevance: 0.0,
            recency_boost: true,
            prefer_active_files: false,
        }
    }
    
    /// Add keywords to the query
    pub fn with_keywords(mut self, keywords: Vec<String>) -> Self {
        self.keywords = keywords;
        self
    }
    
    /// Filter by language
    pub fn with_language(mut self, language: Language) -> Self {
        self.language = Some(language);
        self
    }
    
    /// Filter by file purpose
    pub fn with_purpose(mut self, purpose: FilePurpose) -> Self {
        self.file_purpose = Some(purpose);
        self
    }
    
    /// Set maximum number of results
    pub fn with_max_results(mut self, max: usize) -> Self {
        self.max_results = max;
        self
    }
    
    /// Set minimum relevance score threshold
    pub fn with_min_relevance(mut self, min: f64) -> Self {
        self.min_relevance = min;
        self
    }
    
    /// Enable/disable recency boost
    pub fn with_recency_boost(mut self, enabled: bool) -> Self {
        self.recency_boost = enabled;
        self
    }
    
    /// Prefer files with high change frequency
    pub fn prefer_active(mut self, enabled: bool) -> Self {
        self.prefer_active_files = enabled;
        self
    }
}

/// Context item returned from query
#[derive(Debug, Clone)]
pub struct ContextItem {
    pub file: PathBuf,
    pub purpose: String,
    pub relevance_score: f64,
    pub excerpt: String,
    pub line_range: (usize, usize),
    pub symbols: Vec<String>,
}

/// Store statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoreStats {
    pub file_count: usize,
    pub symbol_count: usize,
    pub dependency_count: usize,
    pub pattern_count: usize,
    pub last_scan_time: Option<SystemTime>,
}

/// Documentation search result
#[derive(Debug, Clone)]
pub struct DocSearchResult {
    pub path: String,
    pub title: Option<String>,
    pub heading: String,
    pub content_preview: String,
    pub line: i64,
    pub similarity: Option<f32>, // Optional similarity score for semantic search
}

impl DocSearchResult {
    /// Get similarity score, defaulting to 0.5 if not set
    pub fn similarity(&self) -> f32 {
        self.similarity.unwrap_or(0.5)
    }
}

/// Result of a codebase scan operation
///
/// Contains all metadata extracted from scanning a codebase, including
/// files, symbols, dependencies, and detected patterns.
#[derive(Debug, Clone)]
pub struct ScanResult {
    /// File metadata for all scanned files
    pub files: Vec<FileMetadata>,
    
    /// Symbols (functions, types, etc.) extracted from files
    pub symbols: Vec<SymbolInfo>,
    
    /// Dependencies between files
    pub dependencies: Vec<DependencyInfo>,
    
    /// Detected code patterns
    pub patterns: Vec<PatternInfo>,
}

impl ScanResult {
    /// Create a new empty scan result
    pub fn new() -> Self {
        Self {
            files: Vec::new(),
            symbols: Vec::new(),
            dependencies: Vec::new(),
            patterns: Vec::new(),
        }
    }
    
    /// Create a scan result with initial capacity
    pub fn with_capacity(file_count: usize) -> Self {
        Self {
            files: Vec::with_capacity(file_count),
            symbols: Vec::with_capacity(file_count * 10), // Estimate ~10 symbols per file
            dependencies: Vec::with_capacity(file_count * 2), // Estimate ~2 deps per file
            patterns: Vec::with_capacity(file_count / 2), // Estimate patterns in ~50% of files
        }
    }
}

impl Default for ScanResult {
    fn default() -> Self {
        Self::new()
    }
}

/// Dependency relationship between two files
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyInfo {
    /// Source file that imports/depends on another
    pub from: PathBuf,
    
    /// Target file being imported/depended upon
    pub to: PathBuf,
    
    /// Type of import (e.g., "direct", "indirect", "mod", "use")
    pub import_type: String,
    
    /// Weight/importance of this dependency (0.0-1.0)
    pub weight: f64,
}

/// Detected code pattern in a file
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatternInfo {
    /// Pattern name (e.g., "command_queue", "async_await")
    pub name: String,
    
    /// Human-readable description
    pub description: String,
    
    /// File where pattern was detected
    pub file: PathBuf,
    
    /// Line numbers where pattern appears
    pub locations: Vec<usize>,
}

// ============================================================================
// Semantic Search Types (Phase 1-3)
// ============================================================================

/// Symbol information for embedding generation
#[derive(Debug, Clone)]
pub struct SymbolEmbedInfo {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub file_path: String,
    pub signature: Option<String>,
    pub docstring: Option<String>,
}

/// File information for embedding generation
#[derive(Debug, Clone)]
pub struct FileEmbedInfo {
    pub id: i64,
    pub path: String,
    pub language: String,
    pub purpose: String,
    pub keywords: String, // JSON array
}

/// Symbol search result with similarity score
#[derive(Debug, Clone)]
pub struct SymbolSearchResult {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub file_path: String,
    pub line: usize,
    pub similarity: f32,
}

/// File search result with similarity score
#[derive(Debug, Clone)]
pub struct FileSearchResult {
    pub id: i64,
    pub path: String,
    pub language: String,
    pub purpose: String,
    pub similarity: f32,
}

/// Unified semantic search result (Phase 3)
#[derive(Debug, Clone)]
pub enum SemanticResult {
    Doc(DocSearchResult),
    Symbol(SymbolSearchResult),
    File(FileSearchResult),
}

impl SemanticResult {
    pub fn similarity(&self) -> f32 {
        match self {
            SemanticResult::Doc(r) => r.similarity(),
            SemanticResult::Symbol(r) => r.similarity,
            SemanticResult::File(r) => r.similarity,
        }
    }
}

/// Embedding statistics for the embeddings command
#[derive(Debug, Clone)]
pub struct EmbeddingStats {
    pub symbol_count: usize,
    pub symbol_dims: usize,
    pub total_symbols: usize,
    pub file_count: usize,
    pub file_dims: usize,
    pub total_files: usize,
    pub section_count: usize,
    pub section_dims: usize,
    pub total_sections: usize,
}

/// Preview of an embedded item
#[derive(Debug, Clone)]
pub struct EmbeddedItemPreview {
    pub name: String,
    pub kind: String,
    pub preview: String,
}

/// Doc section info for embedding generation
#[derive(Debug, Clone)]
pub struct DocSectionForEmbed {
    pub id: i64,
    pub heading: String,
    pub content: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_create_store() {
        let store = MetadataStore::new(":memory:").unwrap();
        let stats = store.get_stats().unwrap();
        
        assert_eq!(stats.file_count, 0);
        assert_eq!(stats.symbol_count, 0);
        assert_eq!(stats.dependency_count, 0);
    }
    
    #[test]
    fn test_store_and_retrieve_file() {
        let store = MetadataStore::new(":memory:").unwrap();
        
        let metadata = FileMetadata {
            path: PathBuf::from("src/main.rs"),
            language: Language::Rust,
            purpose: FilePurpose::Source,
            loc: 100,
            complexity: 5.5,
            last_modified: SystemTime::now(),
            last_author: Some("test".to_string()),
            change_frequency: 0.5,
            bug_hotspot: false,
            keywords: vec!["main".to_string(), "rust".to_string()],
            patterns: vec!["async".to_string()],
        };
        
        store.store_file(&metadata).unwrap();
        
        let retrieved = store.get_file(&PathBuf::from("src/main.rs")).unwrap();
        assert!(retrieved.is_some());
        
        let retrieved = retrieved.unwrap();
        assert_eq!(retrieved.path, PathBuf::from("src/main.rs"));
        assert_eq!(retrieved.language, Language::Rust);
        assert_eq!(retrieved.purpose, FilePurpose::Source);
        assert_eq!(retrieved.loc, 100);
        assert_eq!(retrieved.keywords, vec!["main", "rust"]);
    }
    
    #[test]
    fn test_query_files() {
        let store = MetadataStore::new(":memory:").unwrap();
        
        // Store multiple files
        let files = vec![
            FileMetadata {
                path: PathBuf::from("src/main.rs"),
                language: Language::Rust,
                purpose: FilePurpose::Source,
                loc: 100,
                complexity: 5.0,
                last_modified: SystemTime::now(),
                last_author: None,
                change_frequency: 0.5,
                bug_hotspot: false,
                keywords: vec!["main".to_string(), "render".to_string()],
                patterns: vec![],
            },
            FileMetadata {
                path: PathBuf::from("src/render.rs"),
                language: Language::Rust,
                purpose: FilePurpose::Source,
                loc: 200,
                complexity: 8.0,
                last_modified: SystemTime::now(),
                last_author: None,
                change_frequency: 1.0,
                bug_hotspot: false,
                keywords: vec!["render".to_string(), "graphics".to_string()],
                patterns: vec![],
            },
        ];
        
        for file in &files {
            store.store_file(file).unwrap();
        }
        
        // Query for render-related files
        let query = ContextQuery::new()
            .with_keywords(vec!["render".to_string()])
            .with_max_results(10);
        
        let results = store.query_files(&query).unwrap();
        
        assert!(!results.is_empty());
        assert!(results.iter().any(|r| r.file.to_str().unwrap().contains("render")));
    }
    
    #[test]
    fn test_store_and_retrieve_symbols() {
        let store = MetadataStore::new(":memory:").unwrap();
        
        // First store a file
        let file_metadata = FileMetadata {
            path: PathBuf::from("src/lib.rs"),
            language: Language::Rust,
            purpose: FilePurpose::Source,
            loc: 50,
            complexity: 3.0,
            last_modified: SystemTime::now(),
            last_author: None,
            change_frequency: 0.3,
            bug_hotspot: false,
            keywords: vec![],
            patterns: vec![],
        };
        
        store.store_file(&file_metadata).unwrap();
        
        // Store a symbol
        let symbol = SymbolInfo {
            name: "main".to_string(),
            kind: "function".to_string(),
            file: PathBuf::from("src/lib.rs"),
            line_range: (10, 20),
            calls: vec!["helper".to_string()],
            called_by: vec![],
            uses_types: vec!["String".to_string()],
            doc_comment: Some("Main function".to_string()),
            complexity: 2,
        };
        
        store.store_symbol(&symbol, &PathBuf::from("src/lib.rs")).unwrap();
        
        // Retrieve symbols
        let symbols = store.get_symbols(&PathBuf::from("src/lib.rs")).unwrap();
        
        assert_eq!(symbols.len(), 1);
        assert_eq!(symbols[0].name, "main");
        assert_eq!(symbols[0].kind, "function");
        assert_eq!(symbols[0].line_range, (10, 20));
    }
    
    #[test]
    fn test_store_and_retrieve_dependencies() {
        let store = MetadataStore::new(":memory:").unwrap();
        
        // Store two files
        let file1 = FileMetadata {
            path: PathBuf::from("src/main.rs"),
            language: Language::Rust,
            purpose: FilePurpose::Source,
            loc: 50,
            complexity: 3.0,
            last_modified: SystemTime::now(),
            last_author: None,
            change_frequency: 0.3,
            bug_hotspot: false,
            keywords: vec![],
            patterns: vec![],
        };
        
        let file2 = FileMetadata {
            path: PathBuf::from("src/lib.rs"),
            language: Language::Rust,
            purpose: FilePurpose::Source,
            loc: 100,
            complexity: 5.0,
            last_modified: SystemTime::now(),
            last_author: None,
            change_frequency: 0.5,
            bug_hotspot: false,
            keywords: vec![],
            patterns: vec![],
        };
        
        store.store_file(&file1).unwrap();
        store.store_file(&file2).unwrap();
        
        // Store dependency
        store.store_dependency(
            &PathBuf::from("src/main.rs"),
            &PathBuf::from("src/lib.rs"),
            "direct",
            1.0
        ).unwrap();
        
        // Retrieve dependencies - now returns FileMetadata
        let deps = store.get_dependencies(&PathBuf::from("src/main.rs")).unwrap();
        
        assert_eq!(deps.len(), 1);
        assert_eq!(deps[0].path, PathBuf::from("src/lib.rs"));
        assert_eq!(deps[0].language, Language::Rust);
        assert_eq!(deps[0].loc, 100);
    }
    
    #[test]
    fn test_query_symbols_by_name() {
        let store = MetadataStore::new(":memory:").unwrap();
        
        // Store a file
        let file_metadata = FileMetadata {
            path: PathBuf::from("src/lib.rs"),
            language: Language::Rust,
            purpose: FilePurpose::Source,
            loc: 100,
            complexity: 5.0,
            last_modified: SystemTime::now(),
            last_author: None,
            change_frequency: 0.5,
            bug_hotspot: false,
            keywords: vec![],
            patterns: vec![],
        };
        
        store.store_file(&file_metadata).unwrap();
        
        // Store multiple symbols
        let symbols = vec![
            SymbolInfo {
                name: "render_text".to_string(),
                kind: "function".to_string(),
                file: PathBuf::from("src/lib.rs"),
                line_range: (10, 20),
                calls: vec![],
                called_by: vec![],
                uses_types: vec![],
                doc_comment: Some("Renders text to screen".to_string()),
                complexity: 3,
            },
            SymbolInfo {
                name: "render_sprite".to_string(),
                kind: "function".to_string(),
                file: PathBuf::from("src/lib.rs"),
                line_range: (30, 40),
                calls: vec![],
                called_by: vec![],
                uses_types: vec![],
                doc_comment: None,
                complexity: 2,
            },
            SymbolInfo {
                name: "TextRenderer".to_string(),
                kind: "struct".to_string(),
                file: PathBuf::from("src/lib.rs"),
                line_range: (50, 60),
                calls: vec![],
                called_by: vec![],
                uses_types: vec![],
                doc_comment: None,
                complexity: 1,
            },
        ];
        
        for symbol in &symbols {
            store.store_symbol(symbol, &PathBuf::from("src/lib.rs")).unwrap();
        }
        
        // Query for "render" - should match render_text and render_sprite
        let results = store.query_symbols("render", None, 10).unwrap();
        assert_eq!(results.len(), 3); // render_text, render_sprite, TextRenderer
        
        // Query for exact match "render_text"
        let results = store.query_symbols("render_text", None, 10).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "render_text");
        
        // Query with kind filter - only functions
        let results = store.query_symbols("render", Some("function"), 10).unwrap();
        assert_eq!(results.len(), 2); // render_text and render_sprite
        assert!(results.iter().all(|s| s.kind == "function"));
        
        // Query with kind filter - only structs
        let results = store.query_symbols("text", Some("struct"), 10).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "TextRenderer");
    }
    
    #[test]
    fn test_query_symbols_case_insensitive() {
        let store = MetadataStore::new(":memory:").unwrap();
        
        let file_metadata = FileMetadata {
            path: PathBuf::from("src/lib.rs"),
            language: Language::Rust,
            purpose: FilePurpose::Source,
            loc: 50,
            complexity: 3.0,
            last_modified: SystemTime::now(),
            last_author: None,
            change_frequency: 0.3,
            bug_hotspot: false,
            keywords: vec![],
            patterns: vec![],
        };
        
        store.store_file(&file_metadata).unwrap();
        
        let symbol = SymbolInfo {
            name: "MyFunction".to_string(),
            kind: "function".to_string(),
            file: PathBuf::from("src/lib.rs"),
            line_range: (10, 20),
            calls: vec![],
            called_by: vec![],
            uses_types: vec![],
            doc_comment: None,
            complexity: 2,
        };
        
        store.store_symbol(&symbol, &PathBuf::from("src/lib.rs")).unwrap();
        
        // Case-insensitive search
        let results = store.query_symbols("myfunction", None, 10).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "MyFunction");
        
        let results = store.query_symbols("MYFUNCTION", None, 10).unwrap();
        assert_eq!(results.len(), 1);
        
        let results = store.query_symbols("myfunc", None, 10).unwrap();
        assert_eq!(results.len(), 1);
    }
    
    #[test]
    fn test_get_dependencies_returns_empty_for_nonexistent_file() {
        let store = MetadataStore::new(":memory:").unwrap();
        
        let deps = store.get_dependencies(&PathBuf::from("nonexistent.rs")).unwrap();
        assert_eq!(deps.len(), 0);
    }
    
    #[test]
    fn test_get_dependencies_ordered_by_weight() {
        let store = MetadataStore::new(":memory:").unwrap();
        
        // Store three files
        let files = vec![
            FileMetadata {
                path: PathBuf::from("src/main.rs"),
                language: Language::Rust,
                purpose: FilePurpose::Source,
                loc: 50,
                complexity: 3.0,
                last_modified: SystemTime::now(),
                last_author: None,
                change_frequency: 0.3,
                bug_hotspot: false,
                keywords: vec![],
                patterns: vec![],
            },
            FileMetadata {
                path: PathBuf::from("src/utils.rs"),
                language: Language::Rust,
                purpose: FilePurpose::Source,
                loc: 100,
                complexity: 5.0,
                last_modified: SystemTime::now(),
                last_author: None,
                change_frequency: 0.5,
                bug_hotspot: false,
                keywords: vec![],
                patterns: vec![],
            },
            FileMetadata {
                path: PathBuf::from("src/core.rs"),
                language: Language::Rust,
                purpose: FilePurpose::Source,
                loc: 200,
                complexity: 8.0,
                last_modified: SystemTime::now(),
                last_author: None,
                change_frequency: 0.8,
                bug_hotspot: false,
                keywords: vec![],
                patterns: vec![],
            },
        ];
        
        for file in &files {
            store.store_file(file).unwrap();
        }
        
        // Store dependencies with different weights
        store.store_dependency(
            &PathBuf::from("src/main.rs"),
            &PathBuf::from("src/utils.rs"),
            "direct",
            0.5
        ).unwrap();
        
        store.store_dependency(
            &PathBuf::from("src/main.rs"),
            &PathBuf::from("src/core.rs"),
            "direct",
            1.0
        ).unwrap();
        
        // Retrieve dependencies - should be ordered by weight (core.rs first)
        let deps = store.get_dependencies(&PathBuf::from("src/main.rs")).unwrap();
        
        assert_eq!(deps.len(), 2);
        assert_eq!(deps[0].path, PathBuf::from("src/core.rs")); // Higher weight
        assert_eq!(deps[1].path, PathBuf::from("src/utils.rs")); // Lower weight
    }
}