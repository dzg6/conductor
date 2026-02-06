// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Core configuration system
//!
//! Loads project-level configuration from `.conductor/`

mod loader;
mod pipeline;

#[allow(unused_imports)]
pub use loader::{ConductorConfig, ProjectConfig};
#[allow(unused_imports)]
pub use pipeline::{Pipeline, PipelineStep};