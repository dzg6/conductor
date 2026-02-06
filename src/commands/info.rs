// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Info command - displays conductor context information

use anyhow::Result;

use crate::systems::FsContext;

/// Show conductor context info
pub fn show_info(fs_ctx: &FsContext) -> Result<()> {
    println!("🔍 Conductor Context");
    println!();
    println!("   pwd:          {}", fs_ctx.pwd().display());
    println!("   binary:       {}", fs_ctx.binary_path().display());

    if let Some(dir) = fs_ctx.binary_dir() {
        println!("   binary_dir:   {}", dir.display());
    }

    if let Some(dir) = fs_ctx.conductor_dir() {
        println!("   .conductor:   {}", dir.display());
    } else {
        println!("   .conductor:   (not found - run 'conductor --init')");
    }

    if let Some(root) = fs_ctx.project_root() {
        println!("   project_root: {}", root.display());
    }

    println!();
    println!("   initialized:  {}", fs_ctx.is_initialized());

    Ok(())
}