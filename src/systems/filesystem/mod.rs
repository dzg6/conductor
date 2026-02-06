// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Filesystem system - pwd-aware file operations
//!
//! Provides self-aware internal tooling that always knows where the CLI was invoked from,
//! regardless of where the conductor binary is installed.

mod context;
mod ops;

pub use context::FsContext;

// Re-export for future tool use
#[allow(unused_imports)]
pub use ops::FsOps;