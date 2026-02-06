// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! CLI command implementations
//!
//! Each submodule handles a specific CLI command or group of related commands.

mod index;
mod info;
mod init;
mod install;

pub use index::{index_project, search_index, show_index_stats};
pub use info::show_info;
pub use init::init_conductor;
pub use install::install_conductor;