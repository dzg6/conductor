// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Core ECS components
//!
//! These are the minimal components required for task execution.
//! Add new components only when actually needed.

#![allow(dead_code)]
#![allow(unused_imports)]

mod execution_plan;
mod routing;
mod status;

// Renamed to avoid conflict with context/ submodule
mod task_context;

// Context-related components (configurable via .conductor/context.toml)
pub mod context;

pub use execution_plan::{ExecutionPlan, ExecutionStep, StepResult};
pub use routing::Routing;
pub use status::Status;
pub use task_context::Context;