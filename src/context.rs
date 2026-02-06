// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Automatic context discovery from working docs
//!
//! Scans a documentation directory and includes relevant files
//! based on keyword matching against the task description.
//!
//! Features intelligent filtering:
//! - Semantic keyword expansion (synonyms, related terms)
//! - Domain-specific vocabulary for Conductor concepts
//! - Section-level granularity for focused context

use anyhow::{Context, Result};
use std::collections::HashMap;
use std::path::Path;

/// Domain-specific semantic mappings for Conductor concepts.
/// Maps primary terms to related/synonym terms for query expansion.
fn semantic_aliases() -> HashMap<&'static str, &'static [&'static str]> {
    HashMap::from([
        // Agent/routing concepts
        ("agent", &["coordinator", "pool", "routing", "dispatch", "tier"][..]),
        ("routing", &["dispatch", "coordinator", "agent", "router"][..]),
        ("coordinator", &["routing", "agent", "dispatch", "orchestrate"][..]),
        
        // Model tier concepts
        ("model", &["tier", "haiku", "sonnet", "opus", "llm", "anthropic"][..]),
        ("tier", &["model", "haiku", "sonnet", "opus", "cost"][..]),
        ("haiku", &["tier", "model", "cheap", "fast", "analyst"][..]),
        ("sonnet", &["tier", "model", "balanced", "coordinator", "reviewer"][..]),
        ("opus", &["tier", "model", "powerful", "generic_coder", "planner"][..]),
        
        // Prompt concepts
        ("prompt", &["template", "system", "context", "instruction"][..]),
        ("template", &["prompt", "format", "structure", "component"][..]),
        
        // Architecture concepts
        ("architecture", &["design", "system", "component", "diagram"][..]),
        ("design", &["architecture", "system", "principle", "pattern"][..]),
        
        // CLI concepts
        ("cli", &["command", "argument", "clap", "terminal", "interface"][..]),
        ("command", &["cli", "argument", "subcommand", "option"][..]),
        
        // Task/sequence concepts
        ("task", &["sequence", "dag", "node", "workflow", "step"][..]),
        ("sequence", &["task", "dag", "workflow", "orchestrate", "node"][..]),
        
        // Code concepts
        ("code", &["implement", "generic_coder", "rust", "function", "module"][..]),
        ("implement", &["code", "build", "create", "write"][..]),
        
        // Context concepts
        ("context", &["docs", "working", "knowledge", "reference"][..]),
    ])
}

/// Expand query terms with semantic aliases
fn expand_with_aliases(words: &[String]) -> Vec<String> {
    let aliases = semantic_aliases();
    let mut expanded = words.to_vec();
    
    for word in words {
        if let Some(related) = aliases.get(word.as_str()) {
            for alias in *related {
                let alias_str = (*alias).to_string();
                if !expanded.contains(&alias_str) {
                    expanded.push(alias_str);
                }
            }
        }
    }
    
    expanded
}

/// Represents a discovered working document with its relevance score
#[derive(Debug)]
pub struct ScoredDoc {
    pub path: String,
    pub name: String,
    pub content: String,
    pub score: u32,
}

/// A section within a document, scored independently
#[derive(Debug, Clone)]
pub struct ScoredSection {
    pub doc_name: String,
    pub heading: String,
    pub content: String,
    pub score: u32,
}

/// Index of working documents with keyword mappings
#[derive(Debug, Default)]
pub struct DocIndex {
    docs: Vec<DocEntry>,
}

#[derive(Debug)]
struct DocEntry {
    path: String,
    name: String,
    content: String,
    keywords: Vec<String>,
    sections: Vec<Section>,
}

/// A parsed markdown section
#[derive(Debug, Clone)]
struct Section {
    heading: String,
    content: String,
    keywords: Vec<String>,
}

impl DocIndex {
    /// Build an index from a directory of markdown files
    pub async fn from_directory(dir: &Path) -> Result<Self> {
        let mut docs = Vec::new();

        let mut entries = tokio::fs::read_dir(dir)
            .await
            .with_context(|| format!("Failed to read docs directory: {}", dir.display()))?;

        while let Some(entry) = entries
            .next_entry()
            .await
            .with_context(|| "Failed to read directory entry")?
        {
            let path = entry.path();

            // Only process markdown files
            if path.extension().map(|e| e == "md").unwrap_or(false) {
                let content = tokio::fs::read_to_string(&path)
                    .await
                    .with_context(|| format!("Failed to read: {}", path.display()))?;

                let name = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("unknown")
                    .to_string();

                let keywords = extract_keywords(&name, &content);
                let sections = parse_sections(&content);

                docs.push(DocEntry {
                    path: path.display().to_string(),
                    name,
                    content,
                    keywords,
                    sections,
                });
            }
        }

        Ok(Self { docs })
    }

    /// Find documents relevant to a task, sorted by relevance score
    pub fn find_relevant(&self, task: &str, max_results: usize) -> Vec<ScoredDoc> {
        let task_words = tokenize(task);
        let mut scored: Vec<ScoredDoc> = self
            .docs
            .iter()
            .filter_map(|doc| {
                let score = compute_score(&task_words, &doc.keywords);
                // Require very strong match to avoid including generic implementation docs
                // that happen to contain common development keywords
                if score >= 25 {
                    Some(ScoredDoc {
                        path: doc.path.clone(),
                        name: doc.name.clone(),
                        content: doc.content.clone(),
                        score,
                    })
                } else {
                    None
                }
            })
            .collect();

        // Sort by score descending
        scored.sort_by(|a, b| b.score.cmp(&a.score));
        scored.truncate(max_results);
        scored
    }

    /// Find relevant sections across all docs, filtered and scored by task keywords
    ///
    /// Returns sections sorted by relevance. This provides finer-grained context
    /// than `find_relevant`, including only the sections that match the task.
    pub fn find_relevant_sections(&self, task: &str, max_sections: usize) -> Vec<ScoredSection> {
        let task_words = tokenize(task);
        let mut scored: Vec<ScoredSection> = Vec::new();

        for doc in &self.docs {
            // Check if doc name itself is relevant (boosts all sections)
            let doc_name_bonus = compute_score(&task_words, &extract_keywords(&doc.name, ""));

            for section in &doc.sections {
                let section_score = compute_score(&task_words, &section.keywords);

                // Include section if it or its parent doc is relevant
                let total_score = section_score + (doc_name_bonus / 2);

                if total_score > 0 {
                    scored.push(ScoredSection {
                        doc_name: doc.name.clone(),
                        heading: section.heading.clone(),
                        content: section.content.clone(),
                        score: total_score,
                    });
                }
            }
        }

        scored.sort_by(|a, b| b.score.cmp(&a.score));
        scored.truncate(max_sections);
        scored
    }

    /// Get all available document names
    pub fn available_docs(&self) -> Vec<&str> {
        self.docs.iter().map(|d| d.name.as_str()).collect()
    }

    /// Get specific documents by name
    ///
    /// Returns docs in the order requested. Missing docs are skipped with a warning.
    pub fn get_by_names(&self, names: &[String]) -> Vec<ScoredDoc> {
        names
            .iter()
            .filter_map(|name| {
                self.docs
                    .iter()
                    .find(|d| d.name.eq_ignore_ascii_case(name))
                    .map(|doc| ScoredDoc {
                        path: doc.path.clone(),
                        name: doc.name.clone(),
                        content: doc.content.clone(),
                        score: u32::MAX, // Required docs get highest priority
                    })
            })
            .collect()
    }
}

/// Parse markdown into sections split by ## headings
fn parse_sections(content: &str) -> Vec<Section> {
    let mut sections = Vec::new();
    let mut current_heading = String::new();
    let mut current_content = String::new();

    for line in content.lines() {
        // Match ## headings (level 2) as section boundaries
        if line.starts_with("## ") {
            // Save previous section if it has content
            if !current_heading.is_empty() || !current_content.trim().is_empty() {
                let heading = if current_heading.is_empty() {
                    "Introduction".to_string()
                } else {
                    current_heading.clone()
                };

                let keywords = extract_section_keywords(&heading, &current_content);
                sections.push(Section {
                    heading,
                    content: current_content.trim().to_string(),
                    keywords,
                });
            }

            current_heading = line.trim_start_matches('#').trim().to_string();
            current_content = String::new();
        } else {
            current_content.push_str(line);
            current_content.push('\n');
        }
    }

    // Don't forget the last section
    if !current_heading.is_empty() || !current_content.trim().is_empty() {
        let heading = if current_heading.is_empty() {
            "Introduction".to_string()
        } else {
            current_heading
        };

        let keywords = extract_section_keywords(&heading, &current_content);
        sections.push(Section {
            heading,
            content: current_content.trim().to_string(),
            keywords,
        });
    }

    sections
}

/// Extract keywords from a section's heading and content
fn extract_section_keywords(heading: &str, content: &str) -> Vec<String> {
    let mut keywords = Vec::new();

    // Heading words get priority
    for word in tokenize(heading) {
        if !keywords.contains(&word) {
            keywords.push(word);
        }
    }

    // Sub-headings (###) within the section
    for line in content.lines() {
        if line.starts_with("###") {
            let subheading = line.trim_start_matches('#').trim();
            for word in tokenize(subheading) {
                if !keywords.contains(&word) {
                    keywords.push(word);
                }
            }
        }
    }

    // Emphasized terms
    for word in extract_emphasized_terms(content) {
        if !keywords.contains(&word) {
            keywords.push(word);
        }
    }

    // Table content (pipe-delimited) often contains key terms
    for line in content.lines() {
        if line.contains('|') {
            for cell in line.split('|') {
                for word in tokenize(cell) {
                    if !keywords.contains(&word) {
                        keywords.push(word);
                    }
                }
            }
        }
    }

    keywords
}

/// Discover and assemble context from working docs based on task keywords
pub async fn discover_context(
    docs_dir: &Path,
    task: &str,
    max_docs: usize,
) -> Result<Option<String>> {
    let index = DocIndex::from_directory(docs_dir).await?;
    let relevant = index.find_relevant(task, max_docs);

    if relevant.is_empty() {
        return Ok(None);
    }

    // Assemble context from relevant docs
    let context = relevant
        .iter()
        .map(|doc| format!("# {}\n\n{}", doc.name, doc.content))
        .collect::<Vec<_>>()
        .join("\n\n---\n\n");

    Ok(Some(context))
}

/// Discover relevant sections from docs, returning only matching sections
///
/// More granular than `discover_context` - instead of whole files, returns
/// only the sections whose keywords match the task.
pub async fn discover_sections(
    docs_dir: &Path,
    task: &str,
    max_sections: usize,
) -> Result<Option<String>> {
    let index = DocIndex::from_directory(docs_dir).await?;
    let sections = index.find_relevant_sections(task, max_sections);

    if sections.is_empty() {
        return Ok(None);
    }

    Ok(Some(format_sections(&sections)))
}

/// Discover relevant sections with minimum score threshold
///
/// Only returns sections that meet or exceed the score threshold,
/// useful for filtering out weakly-matched content.
pub async fn discover_sections_with_threshold(
    docs_dir: &Path,
    task: &str,
    max_sections: usize,
    min_score: u32,
) -> Result<Option<String>> {
    let index = DocIndex::from_directory(docs_dir).await?;
    let sections: Vec<_> = index
        .find_relevant_sections(task, max_sections)
        .into_iter()
        .filter(|s| s.score >= min_score)
        .collect();

    if sections.is_empty() {
        return Ok(None);
    }

    Ok(Some(format_sections(&sections)))
}

/// Format sections into readable markdown output
fn format_sections(sections: &[ScoredSection]) -> String {
    // Group sections by document for cleaner output
    let mut by_doc: HashMap<&str, Vec<&ScoredSection>> = HashMap::new();
    for section in sections {
        by_doc.entry(&section.doc_name).or_default().push(section);
    }

    // Sort docs by highest section score within each
    let mut doc_order: Vec<_> = by_doc.keys().collect();
    doc_order.sort_by(|a, b| {
        let a_max = by_doc[*a].iter().map(|s| s.score).max().unwrap_or(0);
        let b_max = by_doc[*b].iter().map(|s| s.score).max().unwrap_or(0);
        b_max.cmp(&a_max)
    });

    // Assemble context with clear section markers
    let mut parts = Vec::new();
    for doc_name in doc_order {
        let doc_sections = &by_doc[doc_name];
        let mut doc_content = format!("# {} (filtered)\n", doc_name);
        for section in doc_sections {
            doc_content.push_str(&format!("\n## {}\n\n{}\n", section.heading, section.content));
        }
        parts.push(doc_content);
    }

    parts.join("\n---\n\n")
}

/// Classify task intent for smarter routing
///
/// Returns keywords that indicate the task's domain, useful for
/// prioritizing certain documents or sections.
pub fn classify_task_intent(task: &str) -> Vec<&'static str> {
    let task_lower = task.to_lowercase();
    let mut intents = Vec::new();
    
    // Agent/routing related
    if task_lower.contains("agent")
        || task_lower.contains("route")
        || task_lower.contains("dispatch")
        || task_lower.contains("coordinator")
    {
        intents.push("agents");
    }
    
    // Architecture/design related
    if task_lower.contains("architect")
        || task_lower.contains("design")
        || task_lower.contains("system")
        || task_lower.contains("component")
    {
        intents.push("architecture");
    }
    
    // Model/tier related
    if task_lower.contains("model")
        || task_lower.contains("tier")
        || task_lower.contains("haiku")
        || task_lower.contains("sonnet")
        || task_lower.contains("opus")
        || task_lower.contains("cost")
    {
        intents.push("models");
    }
    
    // Prompt/template related
    if task_lower.contains("prompt")
        || task_lower.contains("template")
        || task_lower.contains("instruction")
    {
        intents.push("prompts");
    }
    
    // CLI related
    if task_lower.contains("cli")
        || task_lower.contains("command")
        || task_lower.contains("argument")
        || task_lower.contains("flag")
    {
        intents.push("cli");
    }
    
    // Sequence/workflow related
    if task_lower.contains("sequence")
        || task_lower.contains("workflow")
        || task_lower.contains("dag")
        || task_lower.contains("task")
    {
        intents.push("sequences");
    }
    
    intents
}

/// Extract keywords from document name and content
fn extract_keywords(name: &str, content: &str) -> Vec<String> {
    let mut keywords = Vec::new();

    // Keywords from filename (split on underscores, strip file prefixes)
    for part in name.split('_') {
        let word = part.to_lowercase();
        if word.len() > 2 && !is_stopword(&word) {
            keywords.push(word);
        }
    }

    // Keywords from markdown headings
    for line in content.lines() {
        if line.starts_with('#') {
            let heading = line.trim_start_matches('#').trim();
            for word in tokenize(heading) {
                if !keywords.contains(&word) {
                    keywords.push(word);
                }
            }
        }
    }

    // High-value terms from content (appears in bold or as code)
    for word in extract_emphasized_terms(content) {
        if !keywords.contains(&word) {
            keywords.push(word);
        }
    }

    keywords
}

/// Extract terms that appear in bold (**term**) or code (`term`)
fn extract_emphasized_terms(content: &str) -> Vec<String> {
    let mut terms = Vec::new();

    // Simple pattern matching for **bold** and `code`
    let mut chars = content.chars().peekable();
    let mut buffer = String::new();
    let mut in_bold = false;
    let mut in_code = false;

    while let Some(c) = chars.next() {
        match c {
            '*' if chars.peek() == Some(&'*') => {
                chars.next();
                if in_bold {
                    // End of bold
                    for word in tokenize(&buffer) {
                        if !terms.contains(&word) {
                            terms.push(word);
                        }
                    }
                    buffer.clear();
                }
                in_bold = !in_bold;
            }
            '`' => {
                if in_code {
                    // End of code
                    let word = buffer.to_lowercase();
                    if word.len() > 2 && !is_stopword(&word) && !terms.contains(&word) {
                        terms.push(word);
                    }
                    buffer.clear();
                }
                in_code = !in_code;
            }
            _ => {
                if in_bold || in_code {
                    buffer.push(c);
                }
            }
        }
    }

    terms
}

/// Tokenize text into lowercase words, filtering stopwords
fn tokenize(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '_')
        .map(|w| w.to_lowercase())
        .filter(|w| w.len() > 2 && !is_stopword(w))
        .collect()
}

/// Compute relevance score between task words and doc keywords
///
/// Uses a tiered scoring system:
/// - Direct matches: highest score
/// - Semantic aliases: medium score  
/// - Partial/substring matches: lowest score
fn compute_score(task_words: &[String], doc_keywords: &[String]) -> u32 {
    let mut score = 0u32;

    // Build a frequency map for doc keywords (some keywords are more central)
    let keyword_set: HashMap<&str, u32> = doc_keywords
        .iter()
        .enumerate()
        .map(|(i, k)| {
            // Earlier keywords (from title/filename) score higher
            let weight = if i < 5 { 3 } else { 1 };
            (k.as_str(), weight)
        })
        .collect();

    // Expand task words with semantic aliases
    let expanded_words = expand_with_aliases(task_words);
    let original_count = task_words.len();

    for (idx, word) in expanded_words.iter().enumerate() {
        let is_original = idx < original_count;
        
        // Exact match (full score for originals, reduced for expansions)
        if let Some(&weight) = keyword_set.get(word.as_str()) {
            if is_original {
                score += weight * 3; // Direct match bonus
            } else {
                score += weight; // Semantic expansion match
            }
        }

        // Partial match (keyword contains task word or vice versa)
        // Only for original terms to avoid noise from expansions
        if is_original {
            for (keyword, &weight) in &keyword_set {
                if word != *keyword && (word.contains(keyword) || keyword.contains(word.as_str())) {
                    score += weight;
                }
            }
        }
    }

    score
}

/// Common words to exclude from keyword matching
fn is_stopword(word: &str) -> bool {
    const STOPWORDS: &[&str] = &[
        "the", "and", "for", "are", "but", "not", "you", "all", "can", "had", "her", "was", "one",
        "our", "out", "day", "get", "has", "him", "his", "how", "its", "may", "new", "now", "old",
        "see", "two", "way", "who", "did", "use", "she", "each", "which", "their", "will", "from",
        "this", "that", "with", "have", "been", "more", "when", "some", "what", "there", "into",
        "them", "than", "then", "only", "over", "such", "make", "like", "just", "also", "used",
        "using", "should", "would", "could", "about",
    ];
    STOPWORDS.contains(&word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tokenize() {
        let words = tokenize("Add streaming support to llm.rs");
        assert!(words.contains(&"streaming".to_string()));
        assert!(words.contains(&"support".to_string()));
        assert!(words.contains(&"llm".to_string()));
        // "add" and "to" are too short or stopwords
    }

    #[test]
    fn test_extract_keywords() {
        let name = "PROMPT_TEMPLATE_SPEC";
        let content = "# Prompt Template\n\nDefines the **10-component** system.";
        let keywords = extract_keywords(name, content);

        assert!(keywords.contains(&"prompt".to_string()));
        assert!(keywords.contains(&"template".to_string()));
        assert!(keywords.contains(&"spec".to_string()));
    }

    #[test]
    fn test_compute_score() {
        let task_words = vec!["prompt".to_string(), "template".to_string()];
        let doc_keywords = vec![
            "prompt".to_string(),
            "template".to_string(),
            "spec".to_string(),
        ];

        let score = compute_score(&task_words, &doc_keywords);
        assert!(score > 0);
    }

    #[test]
    fn test_stopwords() {
        assert!(is_stopword("the"));
        assert!(is_stopword("with"));
        assert!(!is_stopword("prompt"));
        assert!(!is_stopword("conductor"));
    }

    #[test]
    fn test_extract_emphasized_terms() {
        let content = "Use **Haiku** for simple tasks. See `conductor` CLI.";
        let terms = extract_emphasized_terms(content);

        assert!(terms.contains(&"haiku".to_string()));
        assert!(terms.contains(&"conductor".to_string()));
    }

    #[test]
    fn test_parse_sections() {
        let content = r#"# Title

Intro text.

## First Section

Content here.

## Second Section

More content.
"#;
        let sections = parse_sections(content);

        assert_eq!(sections.len(), 3);
        assert_eq!(sections[0].heading, "Introduction");
        assert_eq!(sections[1].heading, "First Section");
        assert_eq!(sections[2].heading, "Second Section");
    }

    #[test]
    fn test_extract_section_keywords_with_table() {
        let heading = "Core Agent Pool";
        let content = r#"
| Agent | Tier | Purpose |
|-------|------|---------|
| **Coordinator** | Sonnet | Routes tasks |
| **Analyst** | Haiku | Extract, classify |
"#;
        let keywords = extract_section_keywords(heading, content);

        assert!(keywords.contains(&"agent".to_string()));
        assert!(keywords.contains(&"pool".to_string()));
        assert!(keywords.contains(&"coordinator".to_string()));
        assert!(keywords.contains(&"analyst".to_string()));
        assert!(keywords.contains(&"haiku".to_string()));
        assert!(keywords.contains(&"sonnet".to_string()));
    }

    #[test]
    fn test_find_relevant_sections() {
        let index = DocIndex {
            docs: vec![DocEntry {
                path: "test.md".to_string(),
                name: "TEST_DOC".to_string(),
                content: String::new(),
                keywords: vec!["test".to_string()],
                sections: vec![
                    Section {
                        heading: "Agent Pool".to_string(),
                        content: "About agents".to_string(),
                        keywords: vec!["agent".to_string(), "pool".to_string()],
                    },
                    Section {
                        heading: "CLI Usage".to_string(),
                        content: "Command line stuff".to_string(),
                        keywords: vec!["cli".to_string(), "command".to_string()],
                    },
                ],
            }],
        };

        let sections = index.find_relevant_sections("agent routing", 5);
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].heading, "Agent Pool");
    }

    #[test]
    fn test_semantic_expansion() {
        let words = vec!["agent".to_string()];
        let expanded = expand_with_aliases(&words);
        
        // Should include original plus aliases
        assert!(expanded.contains(&"agent".to_string()));
        assert!(expanded.contains(&"coordinator".to_string()));
        assert!(expanded.contains(&"routing".to_string()));
        assert!(expanded.contains(&"dispatch".to_string()));
    }

    #[test]
    fn test_semantic_scoring_boost() {
        let task_words = vec!["routing".to_string()];
        // Doc about agents should match via semantic expansion
        let doc_keywords = vec!["agent".to_string(), "coordinator".to_string()];
        
        let score = compute_score(&task_words, &doc_keywords);
        // Should score > 0 because "routing" expands to include "agent" and "coordinator"
        assert!(score > 0, "Semantic expansion should match related terms");
    }

    #[test]
    fn test_direct_match_scores_higher() {
        let direct_words = vec!["agent".to_string()];
        let indirect_words = vec!["routing".to_string()]; // expands to agent
        let doc_keywords = vec!["agent".to_string()];
        
        let direct_score = compute_score(&direct_words, &doc_keywords);
        let indirect_score = compute_score(&indirect_words, &doc_keywords);
        
        // Direct match should score higher than semantic expansion
        assert!(
            direct_score > indirect_score,
            "Direct match ({}) should score higher than expansion ({})",
            direct_score,
            indirect_score
        );
    }

    #[test]
    fn test_classify_task_intent() {
        let intents = classify_task_intent("add agent routing logic");
        assert!(intents.contains(&"agents"));
        
        let intents = classify_task_intent("update CLI commands");
        assert!(intents.contains(&"cli"));
        
        let intents = classify_task_intent("design system architecture");
        assert!(intents.contains(&"architecture"));
        
        let intents = classify_task_intent("choose model tier for task");
        assert!(intents.contains(&"models"));
    }

    #[test]
    fn test_format_sections_ordering() {
        let sections = vec![
            ScoredSection {
                doc_name: "LOW_DOC".to_string(),
                heading: "Low Score".to_string(),
                content: "Content".to_string(),
                score: 5,
            },
            ScoredSection {
                doc_name: "HIGH_DOC".to_string(),
                heading: "High Score".to_string(),
                content: "Content".to_string(),
                score: 20,
            },
        ];
        
        let formatted = format_sections(&sections);
        let high_pos = formatted.find("HIGH_DOC").unwrap();
        let low_pos = formatted.find("LOW_DOC").unwrap();
        
        // Higher scored doc should appear first
        assert!(high_pos < low_pos, "Higher scored doc should come first");
    }
}