// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Markdown document parser for docs indexing

#![allow(dead_code)]

use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};
use std::path::Path;

/// Parsed documentation file
#[derive(Debug, Clone)]
pub struct ParsedDoc {
    pub path: String,
    pub title: Option<String>,
    pub sections: Vec<DocSection>,
    pub word_count: usize,
}

/// A section within a document (defined by a heading)
#[derive(Debug, Clone)]
pub struct DocSection {
    pub heading: String,
    pub level: u8,
    pub line_start: usize,
    pub line_end: usize,
    pub content: String,
    pub word_count: usize,
}

/// Parse a markdown file into structured sections
pub fn parse_markdown(path: &Path, content: &str) -> ParsedDoc {
    let mut sections = Vec::new();
    let mut current_heading: Option<String> = None;
    let mut current_level: u8 = 1;
    let mut current_line_start: usize = 1;
    let mut current_content = String::new();
    let mut title: Option<String> = None;
    
    let mut line_number: usize = 1;
    let mut in_heading = false;
    let mut heading_text = String::new();
    
    let parser = Parser::new(content);
    
    for event in parser {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                // Save previous section if exists
                if let Some(heading) = current_heading.take() {
                    let word_count = count_words(&current_content);
                    sections.push(DocSection {
                        heading,
                        level: current_level,
                        line_start: current_line_start,
                        line_end: line_number.saturating_sub(1),
                        content: current_content.trim().to_string(),
                        word_count,
                    });
                    current_content.clear();
                }
                
                in_heading = true;
                heading_text.clear();
                current_level = match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    HeadingLevel::H6 => 6,
                };
                current_line_start = line_number;
            }
            Event::End(TagEnd::Heading(_)) => {
                in_heading = false;
                let heading = heading_text.trim().to_string();
                
                // First H1 becomes title
                if current_level == 1 && title.is_none() {
                    title = Some(heading.clone());
                }
                
                current_heading = Some(heading);
            }
            Event::Text(text) => {
                if in_heading {
                    heading_text.push_str(&text);
                } else {
                    current_content.push_str(&text);
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                line_number += 1;
                if !in_heading {
                    current_content.push('\n');
                }
            }
            Event::Code(code) => {
                if !in_heading {
                    current_content.push_str(&code);
                }
            }
            _ => {}
        }
    }
    
    // Don't forget the last section
    if let Some(heading) = current_heading {
        let word_count = count_words(&current_content);
        sections.push(DocSection {
            heading,
            level: current_level,
            line_start: current_line_start,
            line_end: line_number,
            content: current_content.trim().to_string(),
            word_count,
        });
    }
    
    // If no sections but content exists, create a root section
    if sections.is_empty() && !content.trim().is_empty() {
        let word_count = count_words(content);
        sections.push(DocSection {
            heading: path.file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Untitled")
                .to_string(),
            level: 1,
            line_start: 1,
            line_end: content.lines().count(),
            content: content.to_string(),
            word_count,
        });
    }
    
    let total_words: usize = sections.iter().map(|s| s.word_count).sum();
    
    ParsedDoc {
        path: path.to_string_lossy().to_string(),
        title,
        sections,
        word_count: total_words,
    }
}

fn count_words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// Normalize text for keyword search
pub fn normalize_for_search(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() || c.is_whitespace() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}