// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Embeddings command handler - view embedding statistics and samples

use anyhow::{Context, Result};
use crate::cli::{EmbeddingsArgs, EmbeddingsAction};
use crate::workspace::WorkspaceContext;
use crate::intelligence::MetadataStore;

pub async fn handle_embeddings_command(
    args: EmbeddingsArgs,
    workspace: &WorkspaceContext,
    _execution_id: &str,
) -> Result<()> {
    let store = MetadataStore::new(&workspace.metadata_db)
        .context("Failed to open metadata store")?;
    
    match args.action {
        EmbeddingsAction::Stats => show_stats(&store),
        EmbeddingsAction::List { r#type, limit } => show_list(&store, &r#type, limit),
    }
}

fn show_stats(store: &MetadataStore) -> Result<()> {
    eprintln!("📊 Embedding Statistics\n");
    
    let stats = store.get_embedding_stats()?;
    
    eprintln!("  Type              Count      Dimensions   Coverage");
    eprintln!("  ────────────────  ─────────  ───────────  ────────");
    
    let sym_coverage = if stats.total_symbols > 0 { 
        format!("{:.0}%", (stats.symbol_count as f64 / stats.total_symbols as f64) * 100.0)
    } else { 
        "N/A".to_string() 
    };
    eprintln!("  Symbols           {:>9}  {:>11}  {:>8}", 
        stats.symbol_count, stats.symbol_dims, sym_coverage);
    
    let file_coverage = if stats.total_files > 0 { 
        format!("{:.0}%", (stats.file_count as f64 / stats.total_files as f64) * 100.0)
    } else { 
        "N/A".to_string() 
    };
    eprintln!("  Files             {:>9}  {:>11}  {:>8}", 
        stats.file_count, stats.file_dims, file_coverage);
    
    let section_coverage = if stats.total_sections > 0 { 
        format!("{:.0}%", (stats.section_count as f64 / stats.total_sections as f64) * 100.0)
    } else { 
        "N/A".to_string() 
    };
    eprintln!("  Doc Sections      {:>9}  {:>11}  {:>8}", 
        stats.section_count, stats.section_dims, section_coverage);
    
    eprintln!();
    eprintln!("  Total embeddings: {}", stats.symbol_count + stats.file_count + stats.section_count);
    
    Ok(())
}

fn show_list(store: &MetadataStore, type_filter: &str, limit: usize) -> Result<()> {
    eprintln!("📋 Embedded Items\n");
    
    // Symbols
    if type_filter == "all" || type_filter == "symbols" {
        eprintln!("🔧 Symbols:");
        match store.list_embedded_symbols(limit) {
            Ok(items) => {
                for item in items {
                    eprintln!("   {} ({}) - {}...", item.name, item.kind, item.preview);
                }
            }
            Err(_) => eprintln!("   (no symbol embeddings)"),
        }
        eprintln!();
    }
    
    // Files
    if type_filter == "all" || type_filter == "files" {
        eprintln!("📁 Files:");
        match store.list_embedded_files(limit) {
            Ok(items) => {
                for item in items {
                    eprintln!("   {} ({}) - {}...", item.name, item.kind, item.preview);
                }
            }
            Err(_) => eprintln!("   (no file embeddings)"),
        }
        eprintln!();
    }
    
    // Doc sections
    if type_filter == "all" || type_filter == "docs" {
        eprintln!("📄 Doc Sections:");
        match store.list_embedded_sections(limit) {
            Ok(items) => {
                for item in items {
                    eprintln!("   {} - {}...", item.name, item.preview);
                }
            }
            Err(_) => eprintln!("   (no doc section embeddings)"),
        }
        eprintln!();
    }
    
    Ok(())
}