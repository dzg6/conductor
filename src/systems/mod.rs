// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Systems that process entities

pub mod executor;
pub mod filesystem;
pub mod routing;

pub use executor::TaskExecutor;
pub use filesystem::FsContext;
pub use routing::{RoutingConfig, RoutingMatcher};