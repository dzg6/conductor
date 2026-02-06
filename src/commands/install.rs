// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Install command - installs conductor to ~/.local/bin

use anyhow::{Context, Result};

use crate::systems::FsContext;

/// Install conductor to ~/.local/bin
pub fn install_conductor(fs_ctx: &FsContext) -> Result<()> {
    let home = std::env::var("HOME").context("HOME environment variable not set")?;
    let install_dir = std::path::PathBuf::from(&home).join(".local").join("bin");
    let install_path = install_dir.join("conductor");

    // Create install directory if needed
    std::fs::create_dir_all(&install_dir)
        .with_context(|| format!("Failed to create {}", install_dir.display()))?;

    // Copy current binary to install location
    let current_binary = fs_ctx.binary_path();

    // Don't copy if it's already in the install location
    if current_binary == install_path {
        println!("✅ Conductor already installed at {}", install_path.display());
        return Ok(());
    }

    std::fs::copy(current_binary, &install_path)
        .with_context(|| format!("Failed to copy to {}", install_path.display()))?;

    // Make executable (Unix)
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&install_path)?.permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&install_path, perms)?;
    }

    println!("✅ Installed conductor to {}", install_path.display());
    println!();
    println!("   Make sure {} is in your PATH:", install_dir.display());
    println!("   export PATH=\"{}:$PATH\"", install_dir.display());
    println!();
    println!("   Add to ~/.zshrc or ~/.bashrc to persist.");

    Ok(())
}