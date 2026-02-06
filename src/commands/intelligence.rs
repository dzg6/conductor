// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Intelligence commands: scan, index, query

use std::collections::HashSet;
use std::path::PathBuf;
use std::fs;
use std::time::SystemTime;
use anyhow::{Context, Result};
use walkdir::WalkDir;

use crate::cli::{IndexArgs, IndexAction, QueryArgs};
use crate::{intelligence, logging};

/// Handle scan command
pub async fn handle_scan_command(
    path: Option<PathBuf>,
    no_save: bool,
    verbose: bool,
    mode: String,
    workspace: &crate::workspace::WorkspaceContext,
    execution_id: &str,
) -> Result<()> {
    let _span = tracing::info_span!(
        "handle_scan_command",
        execution_id = %execution_id,
        no_save = no_save,
        mode = %mode
    ).entered();
    
    // Determine scan directory
    let scan_path = path.unwrap_or_else(|| std::env::current_dir().expect("Failed to get current directory"));
    
    tracing::info!(
        scan_path = %scan_path.display(),
        "Starting codebase scan"
    );
    
    eprintln!("🔍 Scanning codebase: {}", scan_path.display());
    eprintln!();
    
    // Create scan result
    let mut scan_result = intelligence::ScanResult::new();
    let mut files_scanned = 0;
    let mut files_skipped = 0;
    let mut docs_scanned = 0;
    
    // Scan docs if in docs or all mode
    if mode == "docs" || mode == "all" {
        eprintln!("📚 Scanning documentation files...");
        
        // Open store early to ensure docs tables exist
        let store_path = workspace.metadata_db.clone();
        let store = intelligence::MetadataStore::new(&store_path)
            .context("Failed to open metadata store")?;
        store.ensure_docs_tables()
            .context("Failed to create docs tables")?;
        
        for entry in WalkDir::new(&scan_path)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| {
                let name = e.file_name().to_string_lossy();
                !name.starts_with('.') 
                    && name != "target" 
                    && name != "node_modules"
                    && name != "dist"
                    && name != "build"
            })
        {
            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    if verbose {
                        eprintln!("⚠️  Error accessing entry: {}", e);
                    }
                    continue;
                }
            };
            
            if !entry.file_type().is_file() {
                continue;
            }
            
            let file_path = entry.path();
            
            // Check if it's a markdown file
            if file_path.extension().and_then(|s| s.to_str()) != Some("md") {
                continue;
            }
            
            // Read and parse markdown
            let content = match fs::read_to_string(file_path) {
                Ok(c) => c,
                Err(e) => {
                    if verbose {
                        eprintln!("⚠️  Failed to read {}: {}", file_path.display(), e);
                    }
                    continue;
                }
            };
            
            let parsed = intelligence::parse_markdown(file_path, &content);
            
            // Get last modified time
            let modified = entry.metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            
            // Store immediately
            store.store_doc(&parsed, modified)
                .with_context(|| format!("Failed to store doc: {}", file_path.display()))?;
            
            docs_scanned += 1;
            
            if verbose {
                eprintln!("  ✓ {} ({} sections)", file_path.display(), parsed.sections.len());
            }
        }
        
        eprintln!("   Docs indexed: {}", docs_scanned);
        
        // Compute embeddings for semantic search
        if docs_scanned > 0 && !no_save {
            eprintln!();
            eprintln!("🧮 Computing semantic embeddings...");
            
            let store_path = workspace.metadata_db.clone();
            let store = intelligence::MetadataStore::new(&store_path)
                .context("Failed to open metadata store")?;
            
            // First compute TF-IDF embeddings (always available)
            match store.recompute_doc_embeddings() {
                Ok(count) => {
                    eprintln!("   ✓ Computed TF-IDF embeddings for {} sections", count);
                    tracing::info!(sections = count, "Computed TF-IDF embeddings");
                }
                Err(e) => {
                    eprintln!("   ⚠️  Failed to compute TF-IDF embeddings: {}", e);
                    tracing::warn!(error = %e, "Failed to compute TF-IDF embeddings");
                }
            }
            
            // Then try neural embeddings if Ollama is available
            if intelligence::check_embedding_service().await {
                eprintln!("   Generating neural embeddings for doc sections...");
                
                let sections = store.get_doc_sections_for_embedding()
                    .context("Failed to get doc sections for embedding")?;
                
                if !sections.is_empty() {
                    let total = sections.len();
                    let mut embedded_count = 0;
                    
                    for (i, section) in sections.iter().enumerate() {
                        // Build embed text from heading + content preview
                        let embed_text = format!(
                            "{} - {}",
                            section.heading,
                            section.content.chars().take(500).collect::<String>()
                        );
                        
                        if let Ok(embedding) = intelligence::generate_embedding(&embed_text).await {
                            store.store_doc_section_embedding(section.id, &embedding)?;
                            embedded_count += 1;
                        }
                        
                        // Progress every 50 items
                        if (i + 1) % 50 == 0 {
                            eprintln!("   Progress: {}/{} sections", i + 1, total);
                        }
                    }
                    
                    eprintln!("   ✓ Embedded {}/{} doc sections", embedded_count, total);
                    tracing::info!(sections = embedded_count, "Generated neural embeddings for docs");
                }
            }
        }
        
        eprintln!();
    }
    
    // Skip code scanning if in docs-only mode
    if mode == "docs" {
        eprintln!("📊 Scan complete:");
        eprintln!("   Docs scanned: {}", docs_scanned);
        
        if !no_save {
            let store_path = workspace.metadata_db.clone();
            let store = intelligence::MetadataStore::new(&store_path)
                .context("Failed to open metadata store")?;
            let doc_count = store.doc_count()
                .context("Failed to get doc count")?;
            
            eprintln!();
            eprintln!("📈 Metadata store stats:");
            eprintln!("   Total docs: {}", doc_count);
        }
        
        return Ok(());
    }
    
    // Walk directory tree for code files
    eprintln!("🔍 Scanning code files...");
    for entry in WalkDir::new(&scan_path)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            // Skip hidden directories and common ignore patterns
            let name = e.file_name().to_string_lossy();
            !name.starts_with('.') 
                && name != "target" 
                && name != "node_modules"
                && name != "dist"
                && name != "build"
        })
    {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                if verbose {
                    eprintln!("⚠️  Error accessing entry: {}", e);
                }
                continue;
            }
        };
        
        // Only process files
        if !entry.file_type().is_file() {
            continue;
        }
        
        let file_path = entry.path();
        
        // Check if it's a source file
        if !intelligence::is_source_file(file_path) {
            files_skipped += 1;
            continue;
        }
        
        // Detect language and purpose
        let language = intelligence::detect_language(file_path);
        let purpose = intelligence::detect_purpose(file_path, None);
        
        // Get file metadata
        let metadata = match fs::metadata(file_path) {
            Ok(m) => m,
            Err(e) => {
                if verbose {
                    eprintln!("⚠️  Failed to read metadata for {}: {}", file_path.display(), e);
                }
                files_skipped += 1;
                continue;
            }
        };
        
        let last_modified = metadata.modified().unwrap_or(SystemTime::now());
        
        // Count lines of code
        let content = match fs::read_to_string(file_path) {
            Ok(c) => c,
            Err(e) => {
                if verbose {
                    eprintln!("⚠️  Failed to read {}: {}", file_path.display(), e);
                }
                files_skipped += 1;
                continue;
            }
        };
        
        let loc = content.lines().filter(|line| !line.trim().is_empty()).count();
        
        // Extract simple keywords (just file name components for now)
        let keywords: Vec<String> = file_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .into_iter()
            .flat_map(|s| {
                s.split('_')
                    .chain(s.split('-'))
                    .map(|part| part.to_lowercase())
                    .collect::<Vec<_>>()
            })
            .collect();
        
        // Use absolute path so files can be read from any working directory
        let absolute_path = file_path.canonicalize()
            .unwrap_or_else(|_| file_path.to_path_buf());
        
        // Create file metadata
        let file_meta = intelligence::FileMetadata {
            path: absolute_path.clone(),
            language,
            purpose,
            loc,
            complexity: 0.0,      // v1: stub, planned for future release
            last_modified,
            last_author: None,    // v1: stub, git integration planned
            change_frequency: 0.0, // v1: stub, git integration planned
            bug_hotspot: false,   // v1: stub, git integration planned
            keywords,
            patterns: Vec::new(), // v1: stub, pattern detection planned
        };
        
        scan_result.files.push(file_meta);
        
        // Extract symbols from source code
        let language_str = match language {
            intelligence::Language::Rust => "rust",
            _ => "",
        };
        
        if !language_str.is_empty() {
            match intelligence::extract_symbols(&absolute_path, &content, language_str) {
                Ok(extracted_symbols) => {
                    for extracted in extracted_symbols {
                        let symbol = intelligence::store::SymbolInfo {
                            name: extracted.name,
                            kind: extracted.kind,
                            file: absolute_path.clone(),
                            line_range: (extracted.line_start, extracted.line_end),
                            calls: Vec::new(),
                            called_by: Vec::new(),
                            uses_types: Vec::new(),
                            doc_comment: extracted.docstring,
                            complexity: 0,
                        };
                        scan_result.symbols.push(symbol);
                    }
                }
                Err(e) => {
                    if verbose {
                        eprintln!("  ⚠️  Failed to extract symbols from {}: {}", file_path.display(), e);
                    }
                }
            }
        }
        
        files_scanned += 1;
        
        if verbose {
            eprintln!("  ✓ {}", file_path.display());
        }
    }
    
    eprintln!();
    eprintln!("📊 Scan complete:");
    eprintln!("   Files scanned: {}", files_scanned);
    eprintln!("   Files skipped: {}", files_skipped);
    eprintln!("   Symbols found: {}", scan_result.symbols.len());
    eprintln!("   Dependencies: {}", scan_result.dependencies.len());
    
    // Save results if not disabled
    if !no_save {
        eprintln!();
        eprintln!("💾 Saving to metadata store...");
        
        // Use project-local metadata store
        let store_path = workspace.metadata_db.clone();
        
        tracing::info!(
            store_path = %store_path.display(),
            files = files_scanned,
            "Saving scan results"
        );
        
        let mut store = intelligence::MetadataStore::new(&store_path)
            .context("Failed to open metadata store")?;
        
        let stored_count = store.store_scan_result(&scan_result)
            .context("Failed to save scan results")?;
        
        eprintln!("   ✅ Saved {} files to {}", stored_count, store_path.display());
        
        // Show store stats
        let stats = store.get_stats()
            .context("Failed to get store stats")?;
        
        eprintln!();
        eprintln!("📈 Metadata store stats:");
        eprintln!("   Total files: {}", stats.file_count);
        eprintln!("   Total symbols: {}", stats.symbol_count);
        eprintln!("   Total dependencies: {}", stats.dependency_count);
        eprintln!("   Total patterns: {}", stats.pattern_count);
        
        tracing::info!(
            execution_id = %execution_id,
            stored = stored_count,
            "Scan results saved successfully"
        );
        
        // Phase 1 & 2: Generate embeddings for symbols and files
        if mode == "code" || mode == "all" {
            if intelligence::check_embedding_service().await {
                eprintln!();
                eprintln!("🧠 Computing semantic embeddings...");
                
                // Phase 1: Symbol embeddings
                let symbols = store.get_all_symbols_for_embedding()
                    .context("Failed to get symbols for embedding")?;
                
                if !symbols.is_empty() {
                    let total = symbols.len();
                    eprintln!("   Embedding {} symbols...", total);
                    let mut embedded_count = 0;
                    
                    for (i, symbol) in symbols.iter().enumerate() {
                        let embed_text = intelligence::symbol_to_embed_text(
                            &symbol.name,
                            &symbol.kind,
                            symbol.signature.as_deref(),
                            symbol.docstring.as_deref(),
                        );
                        
                        if let Ok(embedding) = intelligence::generate_embedding(&embed_text).await {
                            store.store_symbol_embedding(symbol.id, &embedding, &embed_text)?;
                            embedded_count += 1;
                        }
                        
                        // Progress every 100 items
                        if (i + 1) % 100 == 0 {
                            eprintln!("   Progress: {}/{} symbols", i + 1, total);
                        }
                    }
                    
                    eprintln!("   ✓ Embedded {}/{} symbols", embedded_count, total);
                }
                
                // Phase 2: File embeddings
                let files = store.get_all_files_for_embedding()
                    .context("Failed to get files for embedding")?;
                
                if !files.is_empty() {
                    let total = files.len();
                    eprintln!("   Embedding {} files...", total);
                    let mut embedded_count = 0;
                    
                    for (i, file) in files.iter().enumerate() {
                        let keywords: Vec<String> = serde_json::from_str(&file.keywords)
                            .unwrap_or_default();
                        let embed_text = intelligence::file_to_embed_text(
                            &file.path,
                            &file.language,
                            &file.purpose,
                            &keywords,
                        );
                        
                        if let Ok(embedding) = intelligence::generate_embedding(&embed_text).await {
                            store.store_file_embedding(file.id, &embedding, &embed_text)?;
                            embedded_count += 1;
                        }
                        
                        // Progress every 100 items
                        if (i + 1) % 100 == 0 {
                            eprintln!("   Progress: {}/{} files", i + 1, total);
                        }
                    }
                    
                    eprintln!("   ✓ Embedded {}/{} files", embedded_count, total);
                }
            } else {
                eprintln!();
                eprintln!("ℹ️  Neural embeddings not available (using TF-IDF for docs only)");
            }
        }
    } else {
        eprintln!();
        eprintln!("⏭️  Skipped saving (--no-save flag)");
        
        tracing::info!(
            execution_id = %execution_id,
            "Scan results not saved (no-save flag)"
        );
    }
    
    Ok(())
}

/// Handle index command
pub async fn handle_index_command(args: IndexArgs, workspace: &crate::workspace::WorkspaceContext, execution_id: &str) -> Result<()> {
    let _span = tracing::info_span!(
        "handle_index_command",
        execution_id = %execution_id
    ).entered();
    
    match args.action {
        IndexAction::Stats => {
            tracing::info!(execution_id = %execution_id, "Displaying index stats");
            
            // Use project-local metadata store
            let store_path = workspace.metadata_db.clone();
            
            // Check if store exists
            if !store_path.exists() {
                eprintln!("📊 Metadata Index Statistics");
                eprintln!();
                eprintln!("❌ No metadata index found.");
                eprintln!("   Expected location: {}", store_path.display());
                eprintln!();
                eprintln!("💡 Run 'conductor scan' to create the index.");
                return Ok(());
            }
            
            tracing::info!(
                store_path = %store_path.display(),
                "Loading metadata store"
            );
            
            let store = intelligence::MetadataStore::new(&store_path)
                .context("Failed to open metadata store")?;
            
            let stats = store.get_stats()
                .context("Failed to get store stats")?;
            
            // Get database file size
            let db_size = std::fs::metadata(&store_path)
                .map(|m| m.len())
                .unwrap_or(0);
            
            // Format file size
            let size_str = if db_size < 1024 {
                format!("{} B", db_size)
            } else if db_size < 1024 * 1024 {
                format!("{:.2} KB", db_size as f64 / 1024.0)
            } else if db_size < 1024 * 1024 * 1024 {
                format!("{:.2} MB", db_size as f64 / (1024.0 * 1024.0))
            } else {
                format!("{:.2} GB", db_size as f64 / (1024.0 * 1024.0 * 1024.0))
            };
            
            // Format last scan time
            let last_scan_str = if let Some(last_scan) = stats.last_scan_time {
                use chrono::{DateTime, Local};
                let datetime: DateTime<Local> = last_scan.into();
                datetime.format("%Y-%m-%d %H:%M:%S").to_string()
            } else {
                "Never".to_string()
            };
            
            // Display stats
            eprintln!("📊 Metadata Index Statistics");
            eprintln!();
            eprintln!("   Location: {}", store_path.display());
            eprintln!("   Database size: {}", size_str);
            eprintln!("   Last scan: {}", last_scan_str);
            eprintln!();
            eprintln!("   Files indexed: {}", stats.file_count);
            eprintln!("   Symbols: {}", stats.symbol_count);
            eprintln!("   Dependencies: {}", stats.dependency_count);
            eprintln!("   Patterns: {}", stats.pattern_count);
            eprintln!();
            
            if stats.file_count == 0 {
                eprintln!("💡 Index is empty. Run 'conductor scan' to populate it.");
            } else {
                eprintln!("✅ Index is ready for use.");
            }
            
            tracing::info!(
                execution_id = %execution_id,
                files = stats.file_count,
                symbols = stats.symbol_count,
                "Index stats displayed"
            );
            
            Ok(())
        }
    }
}

/// Handle query command
pub async fn handle_query_command(args: QueryArgs, workspace: &crate::workspace::WorkspaceContext, execution_id: &str) -> Result<()> {
    let _span = tracing::info_span!(
        "handle_query_command",
        execution_id = %execution_id,
        keyword = %args.keyword,
        symbols = args.symbols
    ).entered();
    
    // Use project-local metadata store
    let store_path = workspace.metadata_db.clone();
    
    // Check if store exists
    if !store_path.exists() {
        eprintln!("❌ No metadata index found.");
        eprintln!("   Expected location: {}", store_path.display());
        eprintln!();
        eprintln!("💡 Run 'conductor scan' to create the index.");
        return Ok(());
    }
    
    tracing::info!(
        store_path = %store_path.display(),
        "Loading metadata store"
    );
    
    let store = intelligence::MetadataStore::new(&store_path)
        .context("Failed to open metadata store")?;
    
    // Phase 3: Unified semantic search
    if args.semantic {
        tracing::info!(
            execution_id = %execution_id,
            keyword = %args.keyword,
            "Performing semantic search"
        );
        
        eprintln!("🔍 Semantic search for: {}", args.keyword);
        eprintln!();
        
        // Generate embedding for query
        match intelligence::generate_embedding(&args.keyword).await {
            Ok(query_embedding) => {
                let results = store.semantic_search_all(&query_embedding, args.limit)
                    .context("Failed to perform semantic search")?;
                
                if results.is_empty() {
                    eprintln!("No results found for '{}'", args.keyword);
                    return Ok(());
                }
                
                let results_count = results.len();
                eprintln!("Found {} result(s):", results_count);
                eprintln!();
                
                for result in results {
                    match result {
                        intelligence::SemanticResult::Doc(r) => {
                            eprintln!("  📄 {} > {}", r.path, r.heading);
                            if let Some(ref title) = r.title {
                                eprintln!("     Title: {}", title);
                            }
                            eprintln!("     Line: {}", r.line);
                            eprintln!();
                        }
                        intelligence::SemanticResult::Symbol(r) => {
                            eprintln!("  🔧 {}() in {} (line {})", r.name, r.file_path, r.line);
                            eprintln!("     {} | {:.0}% match", r.kind, r.similarity * 100.0);
                            eprintln!();
                        }
                        intelligence::SemanticResult::File(r) => {
                            eprintln!("  📁 {}", r.path);
                            eprintln!("     {} | {:.0}% match", r.purpose, r.similarity * 100.0);
                            eprintln!();
                        }
                    }
                }
                
                tracing::info!(
                    execution_id = %execution_id,
                    results = results_count,
                    "Semantic search complete"
                );
                
                return Ok(());
            }
            Err(e) => {
                eprintln!("❌ Semantic search not available: {}", e);
                eprintln!("   Falling back to keyword search...");
                eprintln!();
                // Fall through to regular keyword search below
            }
        }
    }
    
    if args.docs {
        // Query docs
        tracing::info!(
            execution_id = %execution_id,
            keyword = %args.keyword,
            "Querying docs"
        );
        
        eprintln!("📚 Searching docs for: {}", args.keyword);
        eprintln!();
        
        let results = store.search_docs(&args.keyword, args.limit)
            .context("Failed to search docs")?;
        
        if results.is_empty() {
            eprintln!("No docs found matching '{}'", args.keyword);
            return Ok(());
        }
        
        eprintln!("Found {} result(s):", results.len());
        eprintln!();
        
        if args.files_only {
            // Show only unique file paths
            let mut seen_files = std::collections::HashSet::new();
            for result in &results {
                if seen_files.insert(&result.path) {
                    println!("{}", result.path);
                }
            }
        } else {
            // Show full doc details
            for result in &results {
                eprintln!("  {} > {}", 
                    result.path,
                    result.heading
                );
                eprintln!("     Line: {}", result.line);
                
                if let Some(ref title) = result.title {
                    eprintln!("     Title: {}", title);
                }
                
                let preview = if result.content_preview.len() > 100 {
                    format!("{}...", &result.content_preview[..97])
                } else {
                    result.content_preview.clone()
                };
                eprintln!("     {}", preview);
                
                eprintln!();
            }
        }
        
        tracing::info!(
            execution_id = %execution_id,
            results = results.len(),
            "Docs query complete"
        );
    } else if args.symbols {
        // Query symbols
        tracing::info!(
            execution_id = %execution_id,
            keyword = %args.keyword,
            kind = ?args.kind,
            "Querying symbols"
        );
        
        eprintln!("🔍 Searching symbols for: {}", args.keyword);
        if let Some(ref kind) = args.kind {
            eprintln!("   Filter: kind = {}", kind);
        }
        eprintln!();
        
        let symbols = store.query_symbols(
            &args.keyword,
            args.kind.as_deref(),
            args.limit,
        ).context("Failed to query symbols")?;
        
        if symbols.is_empty() {
            eprintln!("No symbols found matching '{}'", args.keyword);
            return Ok(());
        }
        
        eprintln!("Found {} symbol(s):", symbols.len());
        eprintln!();
        
        if args.files_only {
            // Show only unique file paths
            let mut seen_files = std::collections::HashSet::new();
            for symbol in &symbols {
                if seen_files.insert(&symbol.file) {
                    println!("{}", symbol.file.display());
                }
            }
        } else {
            // Show full symbol details
            for symbol in &symbols {
                eprintln!("  {} {} ({})", 
                    match symbol.kind.as_str() {
                        "function" => "fn",
                        "struct" => "struct",
                        "enum" => "enum",
                        "trait" => "trait",
                        "impl" => "impl",
                        "type" => "type",
                        "const" => "const",
                        "static" => "static",
                        _ => &symbol.kind,
                    },
                    symbol.name,
                    symbol.kind
                );
                eprintln!("     File: {} (lines {}-{})", 
                    symbol.file.display(),
                    symbol.line_range.0,
                    symbol.line_range.1
                );
                
                if let Some(ref doc) = symbol.doc_comment {
                    let doc_preview = if doc.len() > 60 {
                        format!("{}...", &doc[..57])
                    } else {
                        doc.clone()
                    };
                    eprintln!("     Doc: {}", doc_preview);
                }
                
                if symbol.complexity > 0 {
                    eprintln!("     Complexity: {}", symbol.complexity);
                }
                
                eprintln!();
            }
        }
        
        tracing::info!(
            execution_id = %execution_id,
            results = symbols.len(),
            "Symbol query complete"
        );
    } else {
        // Query files
        tracing::info!(
            execution_id = %execution_id,
            keyword = %args.keyword,
            "Querying files"
        );
        
        eprintln!("🔍 Searching files for: {}", args.keyword);
        eprintln!();
        
        let query = intelligence::ContextQuery::new()
            .with_keywords(vec![args.keyword.clone()])
            .with_max_results(args.limit);
        
        let results = store.query_files(&query)
            .context("Failed to query files")?;
        
        if results.is_empty() {
            eprintln!("No files found matching '{}'", args.keyword);
            return Ok(());
        }
        
        eprintln!("Found {} file(s):", results.len());
        eprintln!();
        
        if args.files_only {
            // Show only file paths
            for item in &results {
                println!("{}", item.file.display());
            }
        } else {
            // Show full file details
            for item in &results {
                eprintln!("  {} ({})", 
                    item.file.display(),
                    item.purpose
                );
                eprintln!("     Relevance: {:.2}", item.relevance_score);
                eprintln!("     Lines: {}-{}", item.line_range.0, item.line_range.1);
                
                if !item.symbols.is_empty() {
                    eprintln!("     Symbols: {}", item.symbols.join(", "));
                }
                
                eprintln!();
            }
        }
        
        tracing::info!(
            execution_id = %execution_id,
            results = results.len(),
            "File query complete"
        );
    }
    
    Ok(())
}