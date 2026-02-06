//! Core configuration system
//!
//! Loads project-level configuration from `.conductor/`

mod loader;
mod pipeline;

#[allow(unused_imports)]
pub use loader::{ConductorConfig, ProjectConfig};
#[allow(unused_imports)]
pub use pipeline::{Pipeline, PipelineStep};
