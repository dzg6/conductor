// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Pattern matching for routing

use super::config::{RoutingConfig, Rule};
use crate::config::Pipeline;
use std::collections::HashMap;

/// Matcher that finds the right tool chain for a prompt
pub struct RoutingMatcher {
    config: RoutingConfig,
    /// Named pipelines loaded from .conductor/pipelines/
    pipelines: HashMap<String, Pipeline>,
}

impl RoutingMatcher {
    #[allow(dead_code)]
    pub fn new(config: RoutingConfig) -> Self {
        Self {
            config,
            pipelines: HashMap::new(),
        }
    }

    /// Create matcher with loaded pipelines
    pub fn with_pipelines(config: RoutingConfig, pipelines: Vec<Pipeline>) -> Self {
        let pipeline_map = pipelines
            .into_iter()
            .map(|p| (p.name.clone(), p))
            .collect();

        Self {
            config,
            pipelines: pipeline_map,
        }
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
                    // Check if this rule references a named pipeline
                    if let Some(pipeline_name) = rule.pipeline_name() {
                        if let Some(pipeline) = self.pipelines.get(pipeline_name) {
                            return self.result_from_pipeline(pipeline, pattern.clone());
                        } else {
                            // Pipeline not found - warn and fall through
                            tracing::warn!(
                                pipeline = pipeline_name,
                                "Referenced pipeline not found, using empty chain"
                            );
                        }
                    }

                    // Regular rule (not a named pipeline reference)
                    return MatchResult {
                        tool_chain: rule.effective_tool_chain(),
                        matched_pattern: Some(pattern.clone()),
                        is_default: false,
                        is_pipeline: rule.is_pipeline(),
                        context_tool_indices: rule.context_tool_indices(),
                        description: rule.description.clone(),
                        prompt_templates: vec![],
                    };
                }
            }
        }

        // No match - use default chain
        MatchResult {
            tool_chain: self.config.default_chain.clone(),
            matched_pattern: None,
            is_default: true,
            is_pipeline: false,
            context_tool_indices: vec![],
            description: None,
            prompt_templates: vec![],
        }
    }

    /// Build a MatchResult from a resolved Pipeline
    fn result_from_pipeline(&self, pipeline: &Pipeline, matched_pattern: String) -> MatchResult {
        let tool_chain = pipeline.tool_chain();
        let context_tool_indices = pipeline.context_step_indices();

        // Collect prompt templates for each step
        let prompt_templates: Vec<Option<String>> = pipeline
            .steps
            .iter()
            .map(|s| s.prompt_template.clone())
            .collect();

        MatchResult {
            tool_chain,
            matched_pattern: Some(matched_pattern),
            is_default: false,
            is_pipeline: true,
            context_tool_indices,
            description: Some(pipeline.description.clone()),
            prompt_templates,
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
#[derive(Debug, Clone)]
pub struct MatchResult {
    /// The tool chain to execute
    pub tool_chain: Vec<String>,
    /// The pattern that matched (if any)
    pub matched_pattern: Option<String>,
    /// Whether this is the default chain (no rule matched)
    pub is_default: bool,
    /// Whether this is a pipeline (context flows between tools)
    pub is_pipeline: bool,
    /// Indices of tools that contribute to context
    pub context_tool_indices: Vec<usize>,
    /// Description of the rule
    pub description: Option<String>,
    /// Prompt templates for each step (from pipeline definition)
    /// Empty or None entries use the original user prompt
    pub prompt_templates: Vec<Option<String>>,
}