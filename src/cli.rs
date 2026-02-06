// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! CLI argument parsing

use clap::{Parser, ValueEnum};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::str::FromStr;

/// AI agent orchestrator with structured prompts
#[derive(Parser)]
#[command(name = "conductor")]
#[command(about = "AI agent orchestrator with structured prompts")]
#[command(version)]
pub struct Args {
    #[command(subcommand)]
    pub command: Option<Command>,

    /// Override workspace root directory
    #[arg(long, global = true, value_name = "PATH")]
    pub root: Option<PathBuf>,

    /// The prompt/task to execute
    pub prompt: Option<String>,

    /// Agent to use (loads from agents/<name>.toml)
    #[arg(long, default_value = "generic_coder")]
    pub agent: String,

    /// Model tier override (haiku, sonnet, opus)
    #[arg(long, value_enum)]
    pub tier: Option<ModelTier>,

    /// Additional context (code, file contents, etc.)
    #[arg(long)]
    pub context: Option<String>,

    /// Use direct API call instead of Cursor CLI (default: use Cursor)
    #[arg(long)]
    pub direct: bool,

    /// Path to agents directory (relative to workspace root, or absolute)
    #[arg(long, default_value = "agents")]
    pub agents_dir: String,

    /// Path to working docs directory for auto-context (relative to workspace root, or absolute)
    #[arg(long, default_value = "workingDocs")]
    pub docs_dir: String,

    /// Disable automatic context from working docs
    #[arg(long)]
    pub no_auto_context: bool,

    /// Max number of relevant docs to include
    #[arg(long, default_value = "2")]
    pub max_docs: usize,

    // --- Session options ---
    /// Session name to continue or create (global flag)
    #[arg(short, long, value_name = "NAME")]
    pub session: Option<String>,

    // --- Planning options ---
    /// Enable multi-step task planning and execution
    #[arg(long)]
    pub plan: bool,

    /// Interactive design discussion before creating a plan
    #[arg(long)]
    pub design: bool,

    /// Disable automatic planning for complex tasks
    #[arg(long)]
    pub no_plan: bool,

    /// Review and confirm plan before execution (requires --plan or auto-planning)
    #[arg(long)]
    pub review: bool,

    /// Interactive execution mode - confirm each step before execution
    #[arg(short, long)]
    pub interactive: bool,

    /// Resume an interrupted plan by ID
    #[arg(long, value_name = "PLAN_ID", conflicts_with = "prompt")]
    pub resume_plan: Option<String>,

    /// Verbose output
    #[arg(short, long)]
    pub verbose: bool,

    /// Skip confirmation prompts and proceed with operations
    #[arg(long)]
    pub force: bool,

    /// Skip creating backup files before modifications
    #[arg(long)]
    pub no_backup: bool,

    /// Show what would be done without actually doing it
    #[arg(long)]
    pub dry_run: bool,

    /// Show the assembled prompt without executing it
    #[arg(long)]
    pub show_prompt: bool,

    /// Use indexed metadata for smart context (requires prior `conductor scan`)
    #[arg(long)]
    pub use_index: bool,
}

impl Args {
    /// Check if we're in explicit planning mode (--plan or --resume-plan)
    pub fn is_planning_mode(&self) -> bool {
        self.plan || self.resume_plan.is_some()
    }

    /// Check if automatic planning is disabled
    pub fn planning_disabled(&self) -> bool {
        self.no_plan || self.direct
    }
}

#[derive(clap::Subcommand)]
pub enum Command {
    /// Initialize conductor in the current project
    Init {
        /// Use a parent directory as workspace root (for monorepos)
        #[arg(long, value_name = "PATH")]
        parent: Option<PathBuf>,
    },
    /// Show usage statistics and costs
    Stats {
        /// Number of recent calls to show
        #[arg(long, default_value = "10")]
        limit: usize,
    },
    /// View and analyze logs
    Logs(LogsArgs),
    /// Plan management commands
    Plan(PlanArgs),
    /// Session management commands
    Session(SessionArgs),
    /// View execution analytics and cost tracking
    Analytics(AnalyticsArgs),
    /// Query Cursor team analytics and costs
    CursorCosts(CursorCostsArgs),
    /// Run verification command with optional auto-fix
    Verify(VerifyArgs),
    /// Check workspace health and safety
    Health {
        /// Show detailed output for all checks
        #[arg(short, long)]
        verbose: bool,
    },
    /// Rollback to a previous git backup
    Rollback {
        /// List available backups
        #[arg(long)]
        list: bool,
        /// Backup ID to restore (stash reference like 'stash@{0}')
        #[arg(long)]
        id: Option<String>,
    },
    /// Scan codebase and build metadata index
    Scan {
        /// Directory to scan (defaults to current directory)
        #[arg(long)]
        path: Option<PathBuf>,
        /// Skip saving results to metadata store
        #[arg(long)]
        no_save: bool,
        /// Show verbose output during scan
        #[arg(short, long)]
        verbose: bool,
        /// Scan mode: code, docs, or all
        #[arg(long, default_value = "code")]
        mode: String,
    },
    /// Metadata index management commands
    Index(IndexArgs),
    /// Query metadata index for files or symbols
    Query(QueryArgs),
    /// Configuration management commands
    Config(ConfigArgs),
    /// Agent management commands
    Agents(AgentsArgs),
    /// Workspace detection and info
    Workspace {
        /// Show detailed workspace information
        #[arg(short, long)]
        verbose: bool,
    },
    /// Migrate data from global ~/.conductor to project-local .conductor
    Migrate {
        /// Preview migration without actually copying files
        #[arg(long)]
        dry_run: bool,
    },
    /// Open metadata database in DB Browser for SQLite
    Db,
    /// View embedding statistics and samples
    Embeddings(EmbeddingsArgs),
}

/// Embeddings management subcommand
#[derive(Parser)]
pub struct EmbeddingsArgs {
    #[command(subcommand)]
    pub action: EmbeddingsAction,
}

#[derive(clap::Subcommand)]
pub enum EmbeddingsAction {
    /// Show embedding statistics
    Stats,
    /// List embedded items with previews
    List {
        /// Type: symbols, files, docs (default: all)
        #[arg(long, default_value = "all")]
        r#type: String,
        /// Maximum items to show
        #[arg(long, default_value = "10")]
        limit: usize,
    },
}

/// Index management subcommand
#[derive(Parser)]
pub struct IndexArgs {
    #[command(subcommand)]
    pub action: IndexAction,
}

/// Query metadata index
#[derive(Parser)]
pub struct QueryArgs {
    /// Search keyword or pattern
    pub keyword: String,
    
    /// Show only file paths (no metadata)
    #[arg(long)]
    pub files_only: bool,
    
    /// Search symbol names instead of files
    #[arg(long)]
    pub symbols: bool,
    
    /// Search documentation instead of code
    #[arg(long)]
    pub docs: bool,
    
    /// Use semantic search (embeddings) instead of keyword search
    #[arg(long)]
    pub semantic: bool,
    
    /// Filter by symbol kind (function, struct, etc.)
    #[arg(long)]
    pub kind: Option<String>,
    
    /// Maximum number of results to show
    #[arg(long, default_value = "20")]
    pub limit: usize,
}

#[derive(clap::Subcommand)]
pub enum IndexAction {
    /// Show metadata index statistics
    Stats,
}

/// Plan management subcommand
#[derive(Parser)]
pub struct PlanArgs {
    #[command(subcommand)]
    pub action: PlanAction,
}

#[derive(clap::Subcommand)]
pub enum PlanAction {
    /// List available plan templates
    Templates,
    /// Show details of a specific plan
    Show {
        /// Plan ID to display
        plan_id: String,
    },
    /// List recent/active plans
    List {
        /// Show only active (incomplete) plans
        #[arg(long)]
        active: bool,
        /// Maximum number of plans to show
        #[arg(long, default_value = "10")]
        limit: usize,
    },
    /// Cancel an in-progress plan
    Cancel {
        /// Plan ID to cancel
        plan_id: String,
    },
}

/// Log viewing and analysis subcommand
#[derive(Parser)]
pub struct LogsArgs {
    #[command(subcommand)]
    pub action: Option<LogsAction>,
    
    /// Number of lines to show (tail)
    #[arg(short = 'n', long, default_value = "50")]
    pub tail: usize,
    
    /// Filter by execution ID
    #[arg(long)]
    pub execution_id: Option<String>,
    
    /// Filter by log level (error, warn, info, debug)
    #[arg(long)]
    pub level: Option<String>,
    
    /// Show only errors
    #[arg(short, long)]
    pub errors: bool,
    
    /// Follow/tail the log file (watch for new entries)
    #[arg(short, long)]
    pub follow: bool,
}

/// Log viewing actions
#[derive(clap::Subcommand)]
pub enum LogsAction {
    /// Show log file locations
    Paths,
    /// Show execution trace for a specific execution ID
    Trace {
        /// Execution ID to trace
        execution_id: String,
    },
    /// List recent execution IDs
    Executions {
        /// Maximum number of executions to show
        #[arg(long, default_value = "20")]
        limit: usize,
    },
}

/// Session management subcommand
#[derive(Parser)]
pub struct SessionArgs {
    #[command(subcommand)]
    pub action: SessionAction,
}

#[derive(clap::Subcommand)]
pub enum SessionAction {
    /// Start a new session
    Start {
        /// Session name
        name: String,
        /// Workspace directory (defaults to current directory)
        #[arg(long)]
        workspace: Option<PathBuf>,
    },
    /// List sessions
    List {
        /// Show only active/resumable sessions
        #[arg(long)]
        active: bool,
        /// Maximum number of sessions to show
        #[arg(long, default_value = "10")]
        limit: usize,
    },
    /// Show session details
    Show {
        /// Session name or ID
        session: String,
    },
    /// End a session
    End {
        /// Session name or ID
        session: String,
        /// Summary of what was accomplished
        #[arg(long)]
        summary: Option<String>,
    },
    /// Delete a session
    Delete {
        /// Session name or ID
        session: String,
    },
    /// Clean up old ended sessions
    Cleanup {
        /// Delete sessions older than this many days
        #[arg(long, default_value = "30")]
        days: u64,
    },
}

/// Analytics and cost tracking subcommand
#[derive(Parser)]
pub struct AnalyticsArgs {
    #[command(subcommand)]
    pub action: Option<AnalyticsAction>,
}

/// Analytics viewing actions
#[derive(clap::Subcommand)]
pub enum AnalyticsAction {
    /// Show summary of all execution runs
    Summary,
    /// Show detailed report for a specific run
    Run {
        /// Run ID to display
        run_id: String,
    },
    /// List recent execution runs
    List {
        /// Maximum number of runs to show
        #[arg(long, default_value = "20")]
        limit: usize,
    },
}

/// Model tier for cost/capability tradeoff
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum, Deserialize, Serialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ModelTier {
    /// Fast, cheap - extraction, classification, validation
    Haiku,
    /// Balanced - reasoning, code review, writing
    #[default]
    Sonnet,
    /// Most capable - architecture, complex reasoning
    Opus,
}

impl FromStr for ModelTier {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "haiku" => Ok(ModelTier::Haiku),
            "sonnet" => Ok(ModelTier::Sonnet),
            "opus" => Ok(ModelTier::Opus),
            _ => Err(format!("Unknown model tier: {}", s)),
        }
    }
}

impl ModelTier {
    /// Get the Cursor CLI model ID for this tier
    pub fn model_id(&self) -> &'static str {
        match self {
            ModelTier::Haiku => "gemini-3-flash",      // Fast/cheap tier
            ModelTier::Sonnet => "sonnet-4.5",         // Balanced tier
            ModelTier::Opus => "opus-4.5",             // Most capable tier
        }
    }

    /// Get approximate cost per 1M input tokens (USD)
    pub fn input_cost_per_million(&self) -> f64 {
        match self {
            ModelTier::Haiku => 0.25,
            ModelTier::Sonnet => 3.0,
            ModelTier::Opus => 15.0,
        }
    }

    /// Get approximate cost per 1M output tokens (USD)
    pub fn output_cost_per_million(&self) -> f64 {
        match self {
            ModelTier::Haiku => 1.25,
            ModelTier::Sonnet => 15.0,
            ModelTier::Opus => 75.0,
        }
    }

    /// Calculate cost for given token counts
    pub fn cost_for_tokens(&self, input: u32, output: u32) -> f64 {
        let input_cost = (input as f64 / 1_000_000.0) * self.input_cost_per_million();
        let output_cost = (output as f64 / 1_000_000.0) * self.output_cost_per_million();
        input_cost + output_cost
    }
}

/// Cursor Analytics API subcommand
#[derive(Parser)]
pub struct CursorCostsArgs {
    #[command(subcommand)]
    pub action: Option<CursorCostsAction>,
    
    /// Start date (YYYY-MM-DD format, default: 7 days ago)
    #[arg(long)]
    pub start_date: Option<String>,
    
    /// End date (YYYY-MM-DD format, default: today)
    #[arg(long)]
    pub end_date: Option<String>,
    
    /// Filter to specific users (comma-separated emails)
    #[arg(long)]
    pub users: Option<String>,
}

/// Cursor costs actions
#[derive(clap::Subcommand)]
pub enum CursorCostsAction {
    /// Show team usage for a date range
    Team,
    /// Correlate Cursor usage with a specific Conductor execution
    Execution {
        /// Execution ID to correlate with
        execution_id: String,
    },
}

/// Verification subcommand
///
/// Run a verification command (like `cargo check` or `pytest`) and optionally
/// auto-fix errors using an AI agent.
///
/// # Examples
///
/// ```bash
/// # Run cargo check without auto-fix
/// conductor verify "cargo check"
///
/// # Run with auto-fix enabled
/// conductor verify "cargo check" --fix
///
/// # Use a different parser and max attempts
/// conductor verify "pytest tests/" --parser pytest --fix --max-attempts 5
///
/// # Specify workspace directory
/// conductor verify "cargo build" --workspace /path/to/project --fix
/// ```
#[derive(Parser)]
pub struct VerifyArgs {
    /// Verification command to run (e.g., "cargo check", "pytest")
    pub command: String,
    
    /// Enable automatic fixing of errors
    #[arg(long)]
    pub fix: bool,
    
    /// Maximum number of fix attempts
    #[arg(long, default_value = "3")]
    pub max_attempts: u8,
    
    /// Workspace directory (defaults to current directory)
    #[arg(long)]
    pub workspace: Option<PathBuf>,
    
    /// Output parser type
    #[arg(long, value_enum, default_value = "rustc")]
    pub parser: ParserType,
    
    /// Agent to use for fixing (defaults to "fixer")
    #[arg(long, default_value = "fixer")]
    pub fix_agent: String,
}

/// Parser type for verification output
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ParserType {
    /// Rust compiler (cargo check/build/test)
    Rustc,
    /// Python pytest
    Pytest,
    /// TypeScript compiler
    Typescript,
    /// Exit code only (no parsing)
    ExitCode,
}

impl ParserType {
    /// Convert to planning::OutputParser
    pub fn to_output_parser(self) -> crate::planning::OutputParser {
        use crate::planning::OutputParser;
        match self {
            ParserType::Rustc => OutputParser::Rustc,
            ParserType::Pytest => OutputParser::Pytest,
            ParserType::Typescript => OutputParser::Typescript,
            ParserType::ExitCode => OutputParser::ExitCode,
        }
    }
}

/// Configuration management subcommand
#[derive(Parser)]
pub struct ConfigArgs {
    #[command(subcommand)]
    pub action: ConfigAction,
}

/// Configuration actions
#[derive(clap::Subcommand)]
pub enum ConfigAction {
    /// List all configuration sources and their values
    List {
        /// Show only values from a specific source (user, project, etc.)
        #[arg(long)]
        source: Option<String>,
        /// Show detailed information including sources
        #[arg(short, long)]
        verbose: bool,
    },
    /// Show a specific configuration value
    Show {
        /// Configuration key to display (e.g., "general.default_tier")
        key: String,
    },
    /// Validate configuration files
    Validate {
        /// Path to config file (defaults to auto-detection)
        #[arg(long)]
        path: Option<std::path::PathBuf>,
    },
    /// Show configuration file locations
    Paths,
    /// Initialize a new configuration file
    Init {
        /// Create user config (~/.config/conductor/config.toml)
        #[arg(long)]
        user: bool,
        /// Create project config (./conductor.toml)
        #[arg(long)]
        project: bool,
        /// Overwrite existing config
        #[arg(long)]
        force: bool,
    },
}

/// Agent management subcommand
#[derive(Parser)]
pub struct AgentsArgs {
    #[command(subcommand)]
    pub action: AgentsAction,
}

/// Agent actions
#[derive(clap::Subcommand)]
pub enum AgentsAction {
    /// List all available agents
    List {
        /// Show detailed information for each agent
        #[arg(short, long)]
        verbose: bool,
        /// Filter by agent name pattern
        #[arg(long)]
        filter: Option<String>,
    },
    /// Show details of a specific agent
    Show {
        /// Agent name to display
        name: String,
    },
    /// Validate agent definitions
    Validate {
        /// Validate specific agent (defaults to all)
        #[arg(long)]
        agent: Option<String>,
    },
}