//! TOML-based routing configuration

mod config;
mod matcher;

#[allow(unused_imports)]
pub use config::{PipelineRef, RoutingConfig, Rule};
pub use matcher::{MatchResult, RoutingMatcher};
