// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! TOML-based routing configuration

mod config;
mod matcher;

#[allow(unused_imports)]
pub use config::{PipelineRef, RoutingConfig, Rule};
pub use matcher::{MatchResult, RoutingMatcher};