// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Relevance scoring algorithms for context selection
//!
//! Provides TF-IDF keyword matching, recency scoring, and fuzzy matching
//! to rank files by relevance to a given task.

use std::time::SystemTime;

/// Relevance scorer for ranking files by task relevance
///
/// Uses multi-factor scoring:
/// - 40% keyword overlap (TF-IDF weighted)
/// - 20% file purpose match
/// - 20% recency (newer files score higher)
/// - 20% dependency importance
#[derive(Debug, Default)]
pub struct RelevanceScorer;

impl RelevanceScorer {
    /// Create a new relevance scorer
    pub fn new() -> Self {
        Self
    }

    /// Calculate overall relevance score for a file
    ///
    /// # Arguments
    /// * `file_keywords` - Keywords extracted from the file
    /// * `task_keywords` - Keywords from the task description
    /// * `file_purpose` - Purpose of the file (Source, Test, etc.)
    /// * `target_purpose` - Desired file purpose for the task
    /// * `last_modified` - When the file was last modified
    /// * `is_dependency` - Whether this file is a dependency of a primary match
    ///
    /// # Returns
    /// Relevance score from 0.0 to 1.0 (higher is more relevant)
    pub fn score(
        &self,
        file_keywords: &[String],
        task_keywords: &[String],
        file_purpose: &str,
        target_purpose: Option<&str>,
        last_modified: SystemTime,
        is_dependency: bool,
    ) -> f64 {
        // Factor 1: Keyword overlap using TF-IDF (40% weight)
        let keyword_score = self.tfidf_score(file_keywords, task_keywords);

        // Factor 2: File purpose match (20% weight)
        let purpose_score = if let Some(target) = target_purpose {
            if file_purpose == target {
                1.0
            } else {
                0.0
            }
        } else {
            0.5 // No preference, give neutral score
        };

        // Factor 3: Recency (20% weight)
        let recency_score = self.recency_score(last_modified);

        // Factor 4: Dependency importance (20% weight)
        let dependency_score = if is_dependency {
            0.8 // Dependencies get a bonus for being directly related
        } else {
            1.0 // Primary matches get full score
        };

        // Weighted combination
        let total_score = (keyword_score * 0.4)
            + (purpose_score * 0.2)
            + (recency_score * 0.2)
            + (dependency_score * 0.2);

        // Clamp to [0.0, 1.0]
        total_score.clamp(0.0, 1.0)
    }

    /// Calculate TF-IDF based keyword matching score
    ///
    /// Computes term frequency in file keywords and inverse document frequency
    /// based on task keyword specificity. More specific matches score higher.
    pub fn tfidf_score(&self, file_keywords: &[String], task_keywords: &[String]) -> f64 {
        if task_keywords.is_empty() {
            return 0.5; // Neutral score when no keywords to match
        }

        if file_keywords.is_empty() {
            return 0.0;
        }

        let mut total_score = 0.0;
        let mut matched_keywords = 0;

        // Normalize keywords for comparison (lowercase)
        let file_kw_lower: Vec<String> =
            file_keywords.iter().map(|k| k.to_lowercase()).collect();

        for task_kw in task_keywords {
            let task_kw_lower = task_kw.to_lowercase();

            // Check for matches (exact or substring)
            let mut best_match_score: f64 = 0.0;

            for file_kw in &file_kw_lower {
                let match_score = if file_kw == &task_kw_lower {
                    // Exact match - highest score
                    1.0
                } else if file_kw.contains(&task_kw_lower) {
                    // File keyword contains task keyword
                    0.8
                } else if task_kw_lower.contains(file_kw) {
                    // Task keyword contains file keyword
                    0.7
                } else if self.fuzzy_match(file_kw, &task_kw_lower) {
                    // Fuzzy match (edit distance)
                    0.5
                } else {
                    0.0
                };

                best_match_score = best_match_score.max(match_score);
            }

            if best_match_score > 0.0 {
                // Term Frequency
                let tf = file_kw_lower
                    .iter()
                    .filter(|fk| fk.contains(&task_kw_lower) || task_kw_lower.contains(*fk))
                    .count() as f64
                    / file_keywords.len() as f64;

                // Inverse Document Frequency based on keyword length
                let idf = match task_kw.len() {
                    0..=3 => 0.5,  // Common short words
                    4..=6 => 0.8,  // Medium specificity
                    _ => 1.0,      // High specificity
                };

                let tfidf = tf * idf * best_match_score;
                total_score += tfidf;
                matched_keywords += 1;
            }
        }

        if matched_keywords == 0 {
            return 0.0;
        }

        // Normalize by number of task keywords
        let normalized_score = total_score / task_keywords.len() as f64;

        // Boost score if we matched a high percentage of task keywords
        let match_ratio = matched_keywords as f64 / task_keywords.len() as f64;
        let boosted_score = normalized_score * (0.7 + 0.3 * match_ratio);

        boosted_score.min(1.0)
    }

    /// Calculate recency score based on file modification time
    ///
    /// Newer files are more relevant as they reflect current codebase state.
    /// Uses stepped decay based on age in days.
    pub fn recency_score(&self, last_modified: SystemTime) -> f64 {
        let now = SystemTime::now();

        let age = match now.duration_since(last_modified) {
            Ok(duration) => duration.as_secs(),
            Err(_) => return 1.0, // File modified in the future? Treat as very recent
        };

        let age_days = age / 86400;

        match age_days {
            0..=7 => 1.0,   // Very recent
            8..=30 => 0.7,  // Recent
            31..=90 => 0.4, // Moderate
            _ => 0.2,       // Old but still relevant
        }
    }

    /// Check if two keywords are similar using simple prefix/suffix matching
    ///
    /// Only applies to longer keywords (4+ chars) to avoid false positives.
    pub fn fuzzy_match(&self, a: &str, b: &str) -> bool {
        // Only apply fuzzy matching to longer keywords
        if a.len() < 4 || b.len() < 4 {
            return false;
        }

        let min_len = a.len().min(b.len());
        if min_len < 4 {
            return false;
        }

        // Check common prefix (4+ chars)
        let common_prefix = a
            .chars()
            .zip(b.chars())
            .take_while(|(ca, cb)| ca == cb)
            .count();

        if common_prefix >= 4 {
            return true;
        }

        // Check common suffix (4+ chars)
        let common_suffix = a
            .chars()
            .rev()
            .zip(b.chars().rev())
            .take_while(|(ca, cb)| ca == cb)
            .count();

        common_suffix >= 4
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tfidf_exact_match() {
        let scorer = RelevanceScorer::new();
        let file_kw = vec!["render".to_string(), "graphics".to_string()];
        let task_kw = vec!["render".to_string()];

        let score = scorer.tfidf_score(&file_kw, &task_kw);
        // TF=0.5 (1/2 keywords), IDF=0.8 (6 chars), match=1.0, boosted by match_ratio
        assert!(score > 0.3, "Exact match should score reasonably: got {}", score);
    }

    #[test]
    fn test_tfidf_no_match() {
        let scorer = RelevanceScorer::new();
        let file_kw = vec!["database".to_string()];
        let task_kw = vec!["render".to_string()];

        let score = scorer.tfidf_score(&file_kw, &task_kw);
        assert_eq!(score, 0.0, "No match should score zero");
    }

    #[test]
    fn test_fuzzy_match() {
        let scorer = RelevanceScorer::new();

        assert!(scorer.fuzzy_match("rendering", "renderer"));
        assert!(scorer.fuzzy_match("authentication", "authenticate"));
        assert!(!scorer.fuzzy_match("abc", "xyz"));
        assert!(!scorer.fuzzy_match("ab", "abc")); // Too short
    }

    #[test]
    fn test_recency_recent() {
        let scorer = RelevanceScorer::new();
        let now = SystemTime::now();

        let score = scorer.recency_score(now);
        assert_eq!(score, 1.0, "Files modified now should score 1.0");
    }
}