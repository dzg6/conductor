// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Entity definitions
//!
//! Entities are the core units of work in Conductor. Each entity has a unique ID
//! and can have components attached to describe its state and behavior.

#![allow(dead_code)] // ECS API - used by systems
#![allow(unused_imports)]

mod context_request;
mod task;

pub use context_request::ContextRequest;
pub use task::Task;

/// Unique identifier for any entity
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EntityId(u64);

impl EntityId {
    /// Create a new entity ID
    pub fn new(id: u64) -> Self {
        Self(id)
    }

    /// Get the raw ID value
    pub fn raw(&self) -> u64 {
        self.0
    }
}

/// Counter for generating unique entity IDs
#[derive(Debug, Default)]
pub struct EntityIdGenerator {
    next_id: u64,
}

impl EntityIdGenerator {
    /// Create a new ID generator
    pub fn new() -> Self {
        Self { next_id: 1 }
    }

    /// Generate the next unique ID
    pub fn next(&mut self) -> EntityId {
        let id = EntityId(self.next_id);
        self.next_id += 1;
        id
    }
}