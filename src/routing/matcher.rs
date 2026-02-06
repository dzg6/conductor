// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Pattern matching for routing

use super::config::{RoutingConfig, Rule};

/// Matcher that finds the right tool chain for a prompt
pub struct RoutingMatcher {
    config: RoutingConfig,
}

impl RoutingMatcher {
    pub fn new(config: RoutingConfig) -> Self {
        Self { config }
    }

    /// Find the tool chain for a given prompt
    /// Returns the matched rule's tool chain, or the default chain if no match
    pub fn match_prompt(&self, prompt: &str) -> MatchResult {
        let prompt_lower = prompt.to_lowercase();

        // Sort rules by priority (highest first)
        let mut rules: Vec<&Rule> = self.config.rules.iter().collect();
        rules.sort_by(|a, b| b.priority.cmp(&a.priority));

        // Find first matching rule
        for rule in rules {
            for pattern in &rule.patterns {
                if self.pattern_matches(&prompt_lower, &pattern.to_lowercase()) {
                    return MatchResult {
                        tool_chain: rule.tool_chain.clone(),
                        matched_pattern: Some(pattern.clone()),
                        is_default: false,
                    };
                }
            }
        }

        // No match - use default chain
        MatchResult {
            tool_chain: self.config.default_chain.clone(),
            matched_pattern: None,
            is_default: true,
        }
    }

    /// Simple pattern matching
    /// Supports exact match and substring matching for now
    fn pattern_matches(&self, prompt: &str, pattern: &str) -> bool {
        // Exact match
        if prompt == pattern {
            return true;
        }

        // Substring match
        if prompt.contains(pattern) {
            return true;
        }

        // Word boundary match (pattern appears as words in prompt)
        let pattern_words: Vec<&str> = pattern.split_whitespace().collect();
        let prompt_words: Vec<&str> = prompt.split_whitespace().collect();

        // Check if all pattern words appear in prompt
        pattern_words.iter().all(|pw| {
            prompt_words.iter().any(|prw| prw.contains(pw))
        })
    }
}

/// Result of matching a prompt against routing rules
#[derive(Debug)]
pub struct MatchResult {
    /// The tool chain to execute
    pub tool_chain: Vec<String>,
    /// The pattern that matched (if any)
    pub matched_pattern: Option<String>,
    /// Whether this is the default chain (no rule matched)
    pub is_default: bool,
}