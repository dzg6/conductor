// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Index commands - semantic indexing and search
//!
//! Handles --index, --search, and --index-stats commands.

use anyhow::{Context, Result};

use crate::config::Pipeline;
use crate::semantic::{self, Embedder, Indexer, SemanticStore, TieredMatcher};
use crate::services::ServiceRegistry;
use crate::systems::{FsContext, RoutingConfig, RoutingMatcher};

/// Index the project for semantic search
pub fn index_project(fs_ctx: &FsContext) -> Result<()> {
    let conductor_dir = match fs_ctx.conductor_dir() {
        Some(dir) => dir,
        None => {
            println!("❌ Not a conductor project (run 'conductor --init' first)");
            return Ok(());
        }
    };

    println!("🔍 Indexing project for semantic search...");
    println!();

    // Initialize embedder (will download model on first run)
    println!("   Loading embedding model...");
    let embedder = Embedder::new().context("Failed to initialize embedder")?;
    println!("   ✓ Model loaded (dimension: {})", embedder.dimension);

    // Open or create semantic store
    let store_path = semantic::default_store_path(&conductor_dir);
    let store = SemanticStore::open(&store_path).context("Failed to open semantic store")?;
    println!("   ✓ Store: {}", store_path.display());

    let indexer = Indexer::new(embedder, store);

    // Index routing patterns
    let routing_path = conductor_dir.join("routing.toml");
    println!();
    println!("   Indexing routing patterns...");
    let pattern_stats = indexer.index_routing_patterns(&routing_path)?;
    println!("   ✓ {} patterns indexed", pattern_stats.patterns_indexed);

    // Index source code (if in a project with code)
    let project_root = fs_ctx
        .project_root()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| fs_ctx.pwd().to_path_buf());
    let src_dir = project_root.join("src");

    if src_dir.exists() {
        println!();
        println!("   Indexing source code...");
        let code_extensions = ["rs", "ts", "js", "py", "go", "toml", "md"];
        let code_stats = indexer.index_directory(&src_dir, &code_extensions)?;
        println!(
            "   ✓ {} files, {} chunks indexed",
            code_stats.files_indexed, code_stats.chunks_indexed
        );

        if !code_stats.errors.is_empty() {
            println!("   ⚠ {} errors:", code_stats.errors.len());
            for err in code_stats.errors.iter().take(5) {
                println!("      {}", err);
            }
        }
    }

    println!();
    println!("✅ Indexing complete");
    println!("   Store: {}", store_path.display());
    println!("   Total embeddings: {}", indexer.store().embedding_count()?);

    Ok(())
}

/// Search the semantic index
pub fn search_index(query: &str, fs_ctx: &FsContext) -> Result<()> {
    let conductor_dir = match fs_ctx.conductor_dir() {
        Some(dir) => dir,
        None => {
            println!("❌ Not a conductor project (run 'conductor --init' first)");
            return Ok(());
        }
    };

    let store_path = semantic::default_store_path(&conductor_dir);
    if !store_path.exists() {
        println!("❌ No index found (run 'conductor --index' first)");
        return Ok(());
    }

    println!("🔍 Searching: \"{}\"", query);
    println!();

    // Use ServiceRegistry for cached access to embedder
    let mut services = ServiceRegistry::new();
    let embedder = services.embedder().context("Failed to initialize embedder")?;

    // Open store via services (use project root for caching)
    let project_root = fs_ctx
        .project_root()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| fs_ctx.pwd().to_path_buf());
    let store = services
        .semantic_store(&project_root)
        .context("Failed to open semantic store")?;

    // Load routing matcher for tier 1
    let routing_config = RoutingConfig::load_from_conductor_dir()?;
    let pipelines = load_pipelines(fs_ctx);
    let matcher = RoutingMatcher::with_pipelines(routing_config, pipelines);

    // Create tiered matcher - need to use old types for compatibility
    // TieredMatcher expects the old types, so we use semantic module directly
    let old_embedder =
        crate::semantic::Embedder::new().context("Failed to initialize embedder")?;
    let old_store = crate::semantic::SemanticStore::open(&store_path)?;
    let tiered = TieredMatcher::new(&matcher, &old_store, &old_embedder);

    // Perform tiered search
    let result = tiered.match_prompt(query)?;

    println!(
        "   Tier: {} ({:.1})",
        result.tier.as_str(),
        result.tier.ordinal()
    );
    println!("   Confidence: {:.1}%", result.confidence * 100.0);
    println!("   Tool chain: {:?}", result.tool_chain);

    if let Some(ref text) = result.matched_text {
        println!("   Matched: \"{}\"", text);
    }

    if let Some(ref desc) = result.description {
        println!("   Description: {}", desc);
    }

    println!();

    // Show alternative matches from semantic search (using services)
    println!("   Similar patterns:");
    let query_embedding = embedder.embed_one(query)?;
    let patterns = store.get_embeddings_by_kind("pattern")?;

    let candidates = patterns
        .iter()
        .enumerate()
        .map(|(i, r)| (i, r.embedding.as_slice()));

    let top_matches = crate::services::EmbedderService::find_similar(&query_embedding, candidates, 5);

    for (idx, similarity) in top_matches {
        let record = &patterns[idx];
        println!("      {:.1}% - \"{}\"", similarity * 100.0, record.text);
    }

    Ok(())
}

/// Show index statistics
pub fn show_index_stats(fs_ctx: &FsContext) -> Result<()> {
    let conductor_dir = match fs_ctx.conductor_dir() {
        Some(dir) => dir,
        None => {
            println!("❌ Not a conductor project");
            return Ok(());
        }
    };

    let store_path = semantic::default_store_path(&conductor_dir);
    if !store_path.exists() {
        println!("❌ No index found (run 'conductor --index' first)");
        return Ok(());
    }

    // Use ServiceRegistry
    let mut services = ServiceRegistry::new();
    let project_root = fs_ctx
        .project_root()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| fs_ctx.pwd().to_path_buf());
    let store = services.semantic_store(&project_root)?;

    println!("📊 Semantic Index Statistics");
    println!();
    println!("   Store: {}", store_path.display());
    println!("   Total embeddings: {}", store.embedding_count()?);
    println!();

    // Count by kind
    let patterns = store.get_embeddings_by_kind("pattern")?;
    let code = store.get_embeddings_by_kind("code")?;
    let prompts = store.get_embeddings_by_kind("prompt")?;

    println!("   By kind:");
    println!("      Patterns: {}", patterns.len());
    println!("      Code chunks: {}", code.len());
    println!("      Prompts: {}", prompts.len());

    // History stats
    println!();
    let recent = store.recent_history(10)?;
    println!("   Recent history ({} entries):", recent.len());
    for entry in recent.iter().take(5) {
        println!(
            "      \"{}\" → {:?} ({}x)",
            truncate(&entry.text, 40),
            serde_json::from_str::<Vec<String>>(&entry.tool_chain).unwrap_or_default(),
            entry.invocation_count
        );
    }

    Ok(())
}

/// Load pipelines from .conductor/pipelines/
fn load_pipelines(fs_ctx: &FsContext) -> Vec<Pipeline> {
    let pipelines_dir = match fs_ctx.conductor_dir() {
        Some(dir) => dir.join("pipelines"),
        None => return vec![],
    };

    Pipeline::load_all(&pipelines_dir).unwrap_or_default()
}

/// Truncate string with ellipsis
fn truncate(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else {
        format!("{}...", &s[..max_len.saturating_sub(3)])
    }
}