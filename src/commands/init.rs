// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Init command - initializes a new conductor project
//!
//! Creates .conductor directory with configuration files and tool scripts.

use anyhow::Result;
use std::path::Path;

use crate::systems::FsContext;

/// Initialize .conductor directory with full project structure
pub fn init_conductor(fs_ctx: &FsContext) -> Result<()> {
    let conductor_dir = fs_ctx.pwd().join(".conductor");

    // Create directory structure
    std::fs::create_dir_all(&conductor_dir)?;
    std::fs::create_dir_all(conductor_dir.join("tools"))?;
    std::fs::create_dir_all(conductor_dir.join("pipelines"))?;
    std::fs::create_dir_all(conductor_dir.join("components"))?;

    // Create config files
    write_if_missing(&conductor_dir.join("config.toml"), CONFIG_TEMPLATE)?;
    write_if_missing(&conductor_dir.join("routing.toml"), ROUTING_TEMPLATE)?;
    write_if_missing(&conductor_dir.join("tools.toml"), TOOLS_TEMPLATE)?;
    write_if_missing(&conductor_dir.join("context.toml"), CONTEXT_TEMPLATE)?;
    write_if_missing(
        &conductor_dir.join("pipelines").join("daily-summary.toml"),
        PIPELINE_TEMPLATE,
    )?;
    write_if_missing(
        &conductor_dir.join("components").join("code-review.toml"),
        COMPONENT_TEMPLATE,
    )?;

    // Create tool scripts
    create_tool_scripts(&conductor_dir)?;

    print_init_success(fs_ctx);

    Ok(())
}

/// Write content to file only if it doesn't exist
fn write_if_missing(path: &Path, content: &str) -> Result<()> {
    if !path.exists() {
        std::fs::write(path, content)?;
    }
    Ok(())
}

/// Create the default tool scripts in .conductor/tools/
fn create_tool_scripts(conductor_dir: &Path) -> Result<()> {
    let tools_dir = conductor_dir.join("tools");

    // Hello world tool
    let hello_path = tools_dir.join("hello.sh");
    if !hello_path.exists() {
        std::fs::write(&hello_path, HELLO_SCRIPT)?;
        make_executable(&hello_path)?;
    }

    // Cursor CLI wrapper
    let cursor_path = tools_dir.join("cursor-cli.sh");
    if !cursor_path.exists() {
        std::fs::write(&cursor_path, CURSOR_CLI_SCRIPT)?;
        make_executable(&cursor_path)?;
    }

    // Git log tool
    let git_log_path = tools_dir.join("git-log.sh");
    if !git_log_path.exists() {
        std::fs::write(&git_log_path, GIT_LOG_SCRIPT)?;
        make_executable(&git_log_path)?;
    }

    Ok(())
}

/// Make a file executable on Unix systems
#[cfg(unix)]
fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = std::fs::metadata(path)?.permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(path, perms)?;
    Ok(())
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> Result<()> {
    Ok(())
}

/// Print success message with directory structure
fn print_init_success(fs_ctx: &FsContext) {
    println!("🌱 Initialized Conductor in {}", fs_ctx.pwd().display());
    println!();
    println!("   .conductor/");
    println!("   ├── config.toml        # Core settings");
    println!("   ├── routing.toml       # Route prompts → pipelines/tools");
    println!("   ├── tools.toml         # Tool registry");
    println!("   ├── context.toml       # Context gathering config");
    println!("   ├── tools/             # External tool scripts");
    println!("   │   ├── hello.sh       # Test tool");
    println!("   │   ├── cursor-cli.sh  # Cursor AI agent");
    println!("   │   └── git-log.sh     # Git history");
    println!("   ├── pipelines/         # Reusable pipelines");
    println!("   │   └── daily-summary.toml");
    println!("   └── components/        # Component templates");
    println!("       └── code-review.toml");
    println!();
    println!("   Run 'conductor --list-tools' to see available tools");
    println!("   Run 'conductor --show-routes' to see routing config");
    println!("   Run 'conductor \"hello world\"' to test");
}

// =============================================================================
// TEMPLATES
// =============================================================================

const CONFIG_TEMPLATE: &str = r#"# Conductor Configuration
# Core settings for the conductor runtime

[context]
# Maximum tokens for context window
max_tokens = 128000
# Priority for user prompts (higher = kept longer)
prompt_priority = 100
# Priority for file content
file_priority = 50

[execution]
# Timeout for tool execution (seconds)
timeout_secs = 300
# Maximum concurrent tasks
max_concurrent = 1
# Continue executing if a tool fails
continue_on_error = false

[logging]
# Default log level: error, warn, info, debug, trace
level = "warn"
# Optional log file
# log_file = ".conductor/conductor.log"
"#;

const ROUTING_TEMPLATE: &str = r#"# Conductor Routing Configuration
# Maps prompts to tools and pipelines

# Default tool chain when no rules match
default_chain = ["cursor-cli"]

# ============================================================
# PIPELINE REFERENCES
# ============================================================
# Reference pipelines defined in pipelines/ folder

[[rules]]
patterns = ["summary of work", "what did I do today", "standup"]
pipeline = "daily-summary"
priority = 30

# ============================================================
# SIMPLE RULES
# ============================================================

[[rules]]
patterns = ["hello world", "test", "hello", "hi"]
tool_chain = ["hello-world-tool"]
priority = 10

[[rules]]
patterns = ["create", "make", "write", "new file"]
tool_chain = ["cursor-cli"]
priority = 20

[[rules]]
patterns = ["fix", "refactor", "implement", "update"]
tool_chain = ["cursor-cli"]
priority = 15
"#;

const TOOLS_TEMPLATE: &str = r#"# Conductor Tool Registry
# Define tools as external executables

# ============================================================
# EXAMPLE TOOLS
# ============================================================
# These are starter tools - customize or replace as needed

[[tools]]
name = "hello-world-tool"
description = "Simple test tool that echoes input"
executable = "tools/hello.sh"
pass_prompt = true

[[tools]]
name = "cursor-cli"
description = "Invoke Cursor AI agent"
executable = "tools/cursor-cli.sh"
pass_prompt = true

[[tools]]
name = "git-log"
description = "Get recent git commit history"
executable = "tools/git-log.sh"
pass_prompt = false

# ============================================================
# ADD YOUR OWN TOOLS
# ============================================================
# [[tools]]
# name = "my-tool"
# description = "What it does"
# executable = "tools/my-tool.sh"
# pass_prompt = true
# args = ["--some-flag"]
# stdin_context = false
# env = { MY_VAR = "value" }
"#;

const PIPELINE_TEMPLATE: &str = r#"# Daily Summary Pipeline
# Gathers git logs and summarizes work

name = "daily-summary"
description = "Summarizes today's work from git history"

[[steps]]
tool = "git-log"
as_context = true  # Output becomes context for next step

[[steps]]
tool = "cursor-cli"
prompt_template = "Based on the git commits above, provide a brief summary of work done."
"#;

const COMPONENT_TEMPLATE: &str = r#"# Code Review Component Template
# Attached to tasks that perform code reviews

[context]
# Files to include in context
include_patterns = ["*.rs", "*.ts", "*.py"]
exclude_patterns = ["target/*", "node_modules/*"]
max_tokens = 50000

[metadata]
type = "code-review"
require_approval = false
"#;

const CONTEXT_TEMPLATE: &str = r#"# Conductor Context Configuration
# Tune how context is gathered for your project
#
# These settings become default components for ContextRequest entities.
# Override per-task by specifying components in routing rules.

# ============================================================
# RELEVANCE WEIGHTS
# ============================================================
# How to weight different factors when scoring file relevance.
# All weights should sum to 1.0 for normalized scoring.

[relevance]
# Weight for keyword matching (TF-IDF based)
keyword = 0.4

# Weight for file purpose matching (Source, Test, etc.)
purpose = 0.2

# Weight for recency (recently modified files)
recency = 0.2

# Weight for dependency relationships
dependency = 0.2

# ============================================================
# FILE FILTERS
# ============================================================
# Which files to include/exclude from context gathering.
# Uses glob patterns.

[filters]
# Include these file patterns (empty = all files)
include = ["*.rs", "*.ts", "*.tsx", "*.js", "*.py", "*.go", "*.toml", "*.md"]

# Exclude these patterns (applied after include)
exclude = ["target/**", "node_modules/**", "dist/**", ".git/**", "*.lock"]

# Skip files larger than this (KB)
max_file_size_kb = 500

# ============================================================
# TOKEN BUDGET
# ============================================================
# Control how much context is gathered.

[budget]
# Maximum total tokens for all context
max_total = 50000

# Maximum tokens per individual file
max_per_file = 2000

# Maximum number of primary (most relevant) files
max_primary_files = 5

# Maximum number of related (dependency) files
max_related_files = 3

# ============================================================
# SEARCH STRATEGY
# ============================================================
# Configure how files are discovered and matched.

[search]
# Use semantic (embedding-based) search
semantic_search = true

# Use keyword/TF-IDF search
keyword_search = true

# Traverse dependencies of matched files
dependency_traversal = true

# Minimum relevance score threshold (0.0-1.0)
min_relevance = 0.1

# Boost score for recently modified files
recency_boost = true
"#;

// =============================================================================
// TOOL SCRIPTS
// =============================================================================

const HELLO_SCRIPT: &str = r#"#!/bin/bash
# Hello World Tool
# A simple test tool that echoes the prompt

echo "👋 Hello from Conductor!"
echo ""
echo "You said: $1"
"#;

const CURSOR_CLI_SCRIPT: &str = r#"#!/bin/bash
# Cursor CLI Tool
# Invokes the Cursor AI agent with the prompt

# Find cursor executable
CURSOR_BIN=""
for path in \
    "/Applications/Cursor.app/Contents/MacOS/Cursor" \
    "/usr/local/bin/cursor" \
    "$HOME/.local/bin/cursor" \
    "$(which cursor 2>/dev/null)"
do
    if [ -x "$path" ]; then
        CURSOR_BIN="$path"
        break
    fi
done

if [ -z "$CURSOR_BIN" ]; then
    echo "Error: cursor executable not found"
    exit 1
fi

# Run cursor agent
exec "$CURSOR_BIN" agent "$1"
"#;

const GIT_LOG_SCRIPT: &str = r#"#!/bin/bash
# Git Log Tool
# Returns recent git commit history

echo "📋 Recent commits:"
echo ""
git log --oneline -20 2>/dev/null || echo "Not a git repository"
"#;