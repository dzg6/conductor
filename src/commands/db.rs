// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Database viewer command handler

use anyhow::{Context, Result};
use std::process::Command;

/// Open the metadata database in DB Browser for SQLite
pub async fn handle_db_command(
    workspace: &crate::workspace::WorkspaceContext,
    _execution_id: &str,
) -> Result<()> {
    let db_path = &workspace.metadata_db;
    
    if !db_path.exists() {
        anyhow::bail!(
            "Metadata database not found: {}\n   Run 'conductor scan' first to create the index.",
            db_path.display()
        );
    }
    
    eprintln!("📂 Opening database: {}", db_path.display());
    
    // Open with DB Browser for SQLite on macOS
    let status = Command::new("open")
        .args(["-a", "DB Browser for SQLite"])
        .arg(db_path)
        .status()
        .context("Failed to open DB Browser for SQLite")?;
    
    if !status.success() {
        anyhow::bail!(
            "Failed to open DB Browser for SQLite.\n   \
             Install it from: https://sqlitebrowser.org/\n   \
             Or use: sqlite3 {}", 
            db_path.display()
        );
    }
    
    Ok(())
}