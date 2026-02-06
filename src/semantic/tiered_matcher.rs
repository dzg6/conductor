// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Tiered matching system
//!
//! # Matching Tiers
//!
//! - **Tier 1**: Pattern match - routing.toml rules (substring, regex)
//! - **Tier 1.5**: History match - recent prompts with same/similar text
//! - **Tier 2**: Semantic match - vector similarity search
//! - **Tier 3**: LLM fallback - when confidence is low
//!
//! Each tier is tried in order. Higher confidence matches short-circuit.

use anyhow::Result;

use super::embedder::Embedder;
use super::storage::{EmbeddingRecord, HistoryEntry, SemanticStore};
use crate::systems::routing::{MatchResult, RoutingMatcher};

/// Which tier produced the match
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchTier {
    /// Tier 1: Pattern match from routing.toml
    Pattern,
    /// Tier 1.5: History match from previous invocations
    History,
    /// Tier 2: Semantic vector similarity
    Semantic,
    /// Tier 3: LLM fallback (no confident match found)
    LlmFallback,
}

impl MatchTier {
    pub fn as_str(&self) -> &'static str {
        match self {
            MatchTier::Pattern => "pattern",
            MatchTier::History => "history",
            MatchTier::Semantic => "semantic",
            MatchTier::LlmFallback => "llm_fallback",
        }
    }

    pub fn ordinal(&self) -> f32 {
        match self {
            MatchTier::Pattern => 1.0,
            MatchTier::History => 1.5,
            MatchTier::Semantic => 2.0,
            MatchTier::LlmFallback => 3.0,
        }
    }
}

/// Result from tiered matching
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct TieredMatchResult {
    /// The matching tier that produced this result
    pub tier: MatchTier,
    /// Confidence score (0.0 - 1.0)
    pub confidence: f32,
    /// Tool chain to execute
    pub tool_chain: Vec<String>,
    /// The pattern/text that matched
    pub matched_text: Option<String>,
    /// Is this the default fallback?
    pub is_default: bool,
    /// Is this a pipeline?
    pub is_pipeline: bool,
    /// Description of the match
    pub description: Option<String>,
    /// Additional match metadata
    pub metadata: Option<String>,
}

impl TieredMatchResult {
    /// Create from a standard MatchResult (Tier 1)
    pub fn from_pattern_match(result: MatchResult, confidence: f32) -> Self {
        Self {
            tier: MatchTier::Pattern,
            confidence,
            tool_chain: result.tool_chain,
            matched_text: result.matched_pattern,
            is_default: result.is_default,
            is_pipeline: result.is_pipeline,
            description: result.description,
            metadata: None,
        }
    }

    /// Create from a history entry (Tier 1.5)
    pub fn from_history(entry: &HistoryEntry, confidence: f32) -> Result<Self> {
        let tool_chain: Vec<String> = serde_json::from_str(&entry.tool_chain)?;
        
        Ok(Self {
            tier: MatchTier::History,
            confidence,
            tool_chain,
            matched_text: Some(entry.text.clone()),
            is_default: false,
            is_pipeline: false,
            description: None,
            metadata: entry.matched_pattern.clone(),
        })
    }

    /// Create from a semantic match (Tier 2)
    pub fn from_semantic(
        record: &EmbeddingRecord,
        similarity: f32,
        tool_chain: Vec<String>,
    ) -> Self {
        Self {
            tier: MatchTier::Semantic,
            confidence: similarity,
            tool_chain,
            matched_text: Some(record.text.clone()),
            is_default: false,
            is_pipeline: false,
            description: Some(format!("Semantic match: {:.1}% similar", similarity * 100.0)),
            metadata: record.metadata.clone(),
        }
    }

    /// Create an LLM fallback result (Tier 3)
    pub fn llm_fallback(default_chain: Vec<String>) -> Self {
        Self {
            tier: MatchTier::LlmFallback,
            confidence: 0.0,
            tool_chain: default_chain,
            matched_text: None,
            is_default: true,
            is_pipeline: false,
            description: Some("No confident match - falling back to LLM".to_string()),
            metadata: None,
        }
    }
}

/// Configuration for tiered matching
#[derive(Debug, Clone)]
pub struct TieredMatcherConfig {
    /// Minimum confidence for pattern match to short-circuit
    pub pattern_confidence_threshold: f32,
    /// Minimum confidence for history match to use
    pub history_confidence_threshold: f32,
    /// Minimum similarity for semantic match
    pub semantic_similarity_threshold: f32,
    /// Number of history entries to consider
    pub history_limit: usize,
    /// Number of semantic results to consider
    pub semantic_top_k: usize,
    /// Whether to use LLM fallback when no match
    pub enable_llm_fallback: bool,
}

impl Default for TieredMatcherConfig {
    fn default() -> Self {
        Self {
            pattern_confidence_threshold: 0.8,
            history_confidence_threshold: 0.7,
            semantic_similarity_threshold: 0.6,
            history_limit: 10,
            semantic_top_k: 5,
            enable_llm_fallback: true,
        }
    }
}

/// Multi-tier prompt matcher
pub struct TieredMatcher<'a> {
    /// Tier 1: Pattern matcher from routing.toml
    pattern_matcher: &'a RoutingMatcher,
    /// Semantic store for history and embeddings
    store: &'a SemanticStore,
    /// Embedder for generating query embeddings
    embedder: &'a Embedder,
    /// Configuration
    config: TieredMatcherConfig,
}

impl<'a> TieredMatcher<'a> {
    /// Create a new tiered matcher
    pub fn new(
        pattern_matcher: &'a RoutingMatcher,
        store: &'a SemanticStore,
        embedder: &'a Embedder,
    ) -> Self {
        Self {
            pattern_matcher,
            store,
            embedder,
            config: TieredMatcherConfig::default(),
        }
    }

    /// Create with custom configuration
    #[allow(dead_code)]
    pub fn with_config(
        pattern_matcher: &'a RoutingMatcher,
        store: &'a SemanticStore,
        embedder: &'a Embedder,
        config: TieredMatcherConfig,
    ) -> Self {
        Self {
            pattern_matcher,
            store,
            embedder,
            config,
        }
    }

    /// Match a prompt through all tiers
    ///
    /// Returns the best match with confidence scoring
    pub fn match_prompt(&self, prompt: &str) -> Result<TieredMatchResult> {
        // Tier 1: Pattern match
        let pattern_result = self.tier1_pattern_match(prompt);
        if pattern_result.confidence >= self.config.pattern_confidence_threshold {
            tracing::debug!(
                tier = "pattern",
                confidence = pattern_result.confidence,
                pattern = ?pattern_result.matched_text,
                "Tier 1 match"
            );
            return Ok(pattern_result);
        }

        // Tier 1.5: History match
        if let Some(history_result) = self.tier15_history_match(prompt)? {
            if history_result.confidence >= self.config.history_confidence_threshold {
                tracing::debug!(
                    tier = "history",
                    confidence = history_result.confidence,
                    text = ?history_result.matched_text,
                    "Tier 1.5 match"
                );
                return Ok(history_result);
            }
        }

        // Tier 2: Semantic match
        if let Some(semantic_result) = self.tier2_semantic_match(prompt)? {
            if semantic_result.confidence >= self.config.semantic_similarity_threshold {
                tracing::debug!(
                    tier = "semantic",
                    confidence = semantic_result.confidence,
                    text = ?semantic_result.matched_text,
                    "Tier 2 match"
                );
                return Ok(semantic_result);
            }
        }

        // Tier 3: LLM fallback
        tracing::debug!("No confident match - Tier 3 LLM fallback");
        
        // Use pattern result even if low confidence (or default)
        if !pattern_result.is_default {
            Ok(pattern_result)
        } else if self.config.enable_llm_fallback {
            Ok(TieredMatchResult::llm_fallback(pattern_result.tool_chain))
        } else {
            Ok(pattern_result)
        }
    }

    /// Tier 1: Pattern matching from routing.toml
    fn tier1_pattern_match(&self, prompt: &str) -> TieredMatchResult {
        let result = self.pattern_matcher.match_prompt(prompt);

        // Calculate confidence based on match quality
        let confidence = if result.is_default {
            0.0
        } else {
            // Higher confidence for exact matches, lower for partial
            if let Some(ref pattern) = result.matched_pattern {
                if prompt.to_lowercase() == pattern.to_lowercase() {
                    1.0 // Exact match
                } else if prompt.to_lowercase().contains(&pattern.to_lowercase()) {
                    0.9 // Contains pattern
                } else {
                    0.7 // Word match
                }
            } else {
                0.5
            }
        };

        TieredMatchResult::from_pattern_match(result, confidence)
    }

    /// Tier 1.5: History matching
    fn tier15_history_match(&self, prompt: &str) -> Result<Option<TieredMatchResult>> {
        // Try exact match first
        if let Some(entry) = self.store.find_history_exact(prompt)? {
            // High confidence for exact match with good success rate
            let confidence = 0.95 * entry.success_rate.max(0.5) as f32;
            return Ok(Some(TieredMatchResult::from_history(&entry, confidence)?));
        }

        // Try fuzzy match
        let fuzzy_matches = self.store.find_history_fuzzy(prompt, self.config.history_limit)?;
        
        if let Some(entry) = fuzzy_matches.first() {
            // Calculate similarity based on text overlap
            let similarity = text_similarity(prompt, &entry.text);
            let confidence = similarity * 0.8 * entry.success_rate.max(0.5) as f32;
            
            if confidence >= 0.5 {
                return Ok(Some(TieredMatchResult::from_history(entry, confidence)?));
            }
        }

        Ok(None)
    }

    /// Tier 2: Semantic vector similarity
    fn tier2_semantic_match(&self, prompt: &str) -> Result<Option<TieredMatchResult>> {
        // Generate embedding for the query
        let query_embedding = self.embedder.embed_one(prompt)?;

        // Get all pattern embeddings
        let patterns = self.store.get_embeddings_by_kind("pattern")?;
        
        if patterns.is_empty() {
            return Ok(None);
        }

        // Find most similar patterns
        let candidates = patterns.iter()
            .enumerate()
            .map(|(i, r)| (i, r.embedding.as_slice()));

        let top_matches = Embedder::find_similar(
            &query_embedding,
            candidates,
            self.config.semantic_top_k,
        );

        // Get best match
        if let Some((idx, similarity)) = top_matches.first() {
            if *similarity >= self.config.semantic_similarity_threshold {
                let record = &patterns[*idx];
                
                // Extract tool chain from metadata
                let tool_chain = if let Some(ref meta) = record.metadata {
                    extract_tool_chain(meta).unwrap_or_else(|| vec!["cursor-cli".to_string()])
                } else {
                    vec!["cursor-cli".to_string()]
                };

                return Ok(Some(TieredMatchResult::from_semantic(
                    record,
                    *similarity,
                    tool_chain,
                )));
            }
        }

        Ok(None)
    }

    /// Record a prompt execution in history
    #[allow(dead_code)]
    pub fn record_execution(
        &self,
        prompt: &str,
        tool_chain: &[String],
        matched_pattern: Option<&str>,
        success: bool,
    ) -> Result<()> {
        // Record in history
        self.store.record_history(prompt, tool_chain, matched_pattern)?;
        self.store.record_result(prompt, success)?;

        // Also index the prompt if it's new
        if self.store.get_embedding(prompt, "prompt")?.is_none() {
            let embedding = self.embedder.embed_one(prompt)?;
            let metadata = serde_json::json!({
                "tool_chain": tool_chain,
                "success": success,
            });
            self.store.upsert_embedding(
                prompt,
                "prompt",
                prompt,
                &embedding,
                Some(&metadata.to_string()),
            )?;
        }

        Ok(())
    }
}

/// Simple text similarity (Jaccard-like on words)
fn text_similarity(a: &str, b: &str) -> f32 {
    let a_lower = a.to_lowercase();
    let b_lower = b.to_lowercase();
    
    let words_a: std::collections::HashSet<_> = a_lower.split_whitespace().collect();
    let words_b: std::collections::HashSet<_> = b_lower.split_whitespace().collect();

    if words_a.is_empty() || words_b.is_empty() {
        return 0.0;
    }

    let intersection = words_a.intersection(&words_b).count();
    let union = words_a.union(&words_b).count();

    intersection as f32 / union as f32
}

/// Extract tool chain from metadata JSON
fn extract_tool_chain(metadata: &str) -> Option<Vec<String>> {
    let parsed: serde_json::Value = serde_json::from_str(metadata).ok()?;
    
    // Try tool_chain field directly
    if let Some(chain) = parsed.get("tool_chain") {
        if let Some(arr) = chain.as_array() {
            let tools: Vec<String> = arr.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect();
            if !tools.is_empty() {
                return Some(tools);
            }
        }
        // Might be a string (pipeline name or single tool)
        if let Some(s) = chain.as_str() {
            return Some(vec![s.to_string()]);
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_text_similarity() {
        assert!((text_similarity("hello world", "hello world") - 1.0).abs() < 0.001);
        assert!(text_similarity("hello world", "goodbye moon") < 0.01);
        // "fix the bug" vs "fix a bug": intersection={fix, bug}=2, union={fix, the, bug, a}=4
        // Jaccard = 2/4 = 0.5, so use >= 0.5
        assert!(text_similarity("fix the bug", "fix a bug") >= 0.5);
    }

    #[test]
    fn test_match_tier_ordinals() {
        assert!(MatchTier::Pattern.ordinal() < MatchTier::History.ordinal());
        assert!(MatchTier::History.ordinal() < MatchTier::Semantic.ordinal());
        assert!(MatchTier::Semantic.ordinal() < MatchTier::LlmFallback.ordinal());
    }
}