// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Conductor - ECS-driven local agent mesh orchestrator

mod commands;
mod components;
mod config;
mod entities;
mod intelligence;
mod semantic;
mod services;
mod systems;
mod tools;
mod ui;

use anyhow::Result;
use clap::Parser;
use tracing::debug;
use tracing_subscriber::{fmt, EnvFilter};

use commands::{index_project, init_conductor, install_conductor, search_index, show_index_stats, show_info};
use config::Pipeline;
use systems::{FsContext, RoutingConfig, RoutingMatcher, TaskExecutor};
use tools::ToolRegistry;

/// ECS-driven local agent mesh orchestrator
#[derive(Parser)]
#[command(name = "conductor")]
#[command(about = "ECS-driven local agent mesh orchestrator")]
#[command(version)]
struct Cli {
    /// The prompt/task to execute
    prompt: Option<String>,

    /// Initialize Conductor in the current directory
    #[arg(long)]
    init: bool,

    /// List available tools
    #[arg(long)]
    list_tools: bool,

    /// Show routing configuration
    #[arg(long)]
    show_routes: bool,

    /// Show conductor context info (pwd, binary path, etc.)
    #[arg(long)]
    info: bool,

    /// Install conductor to ~/.local/bin
    #[arg(long)]
    install: bool,

    /// Index the project for semantic search
    #[arg(long)]
    index: bool,

    /// Search the semantic index (without executing)
    #[arg(long, value_name = "QUERY")]
    search: Option<String>,

    /// Show index statistics
    #[arg(long)]
    index_stats: bool,

    /// Verbose output - show INFO level execution sequence
    #[arg(short, long)]
    verbose: bool,

    /// Trace output - show DEBUG level with prompt values and I/O
    #[arg(long)]
    trace: bool,

    /// Additional prompts for multi-task execution (use with main prompt)
    #[arg(long = "task", short = 't')]
    tasks: Vec<String>,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize logging based on verbosity flags
    init_logging(cli.verbose, cli.trace);

    // Capture filesystem context - self-aware of where CLI was invoked
    let fs_ctx = FsContext::capture()?;
    debug!(
        "Filesystem context captured: pwd={}",
        fs_ctx.pwd().display()
    );

    // Dispatch to appropriate command handler
    dispatch_command(&cli, &fs_ctx)
}

/// Route CLI flags to command handlers
fn dispatch_command(cli: &Cli, fs_ctx: &FsContext) -> Result<()> {
    // Handle standalone commands (mutually exclusive)
    if cli.install {
        return install_conductor(fs_ctx);
    }
    if cli.info {
        return show_info(fs_ctx);
    }
    if cli.init {
        return init_conductor(fs_ctx);
    }
    if cli.list_tools {
        return list_tools();
    }
    if cli.index {
        return index_project(fs_ctx);
    }
    if let Some(ref query) = cli.search {
        return search_index(query, fs_ctx);
    }
    if cli.index_stats {
        return show_index_stats(fs_ctx);
    }
    if cli.show_routes {
        return show_routes();
    }

    // Build prompt list and execute
    let prompts = collect_prompts(cli);
    if prompts.is_empty() {
        print_usage();
        return Ok(());
    }

    run_prompts(&prompts, fs_ctx)
}

/// List available tools
fn list_tools() -> Result<()> {
    let registry = ToolRegistry::default();
    println!("📦 Available tools:");
    for name in registry.list() {
        if let Some(tool) = registry.get(name) {
            println!("   • {} - {}", name, tool.description());
        }
    }
    Ok(())
}

/// Show routing configuration
fn show_routes() -> Result<()> {
    let config = RoutingConfig::load_from_conductor_dir()?;
    println!("🗺️  Routing configuration:");
    println!("   Default chain: {:?}", config.default_chain);
    println!();
    for (i, rule) in config.rules.iter().enumerate() {
        println!("   Rule {}:", i + 1);
        println!("      Patterns: {:?}", rule.patterns);
        println!("      Tool chain: {:?}", rule.tool_chain);
        println!("      Priority: {}", rule.priority);
    }
    Ok(())
}

/// Collect prompts from CLI args
fn collect_prompts(cli: &Cli) -> Vec<String> {
    let mut prompts = Vec::new();
    if let Some(ref prompt) = cli.prompt {
        prompts.push(prompt.clone());
    }
    prompts.extend(cli.tasks.clone());
    prompts
}

/// Execute prompts through the task executor
fn run_prompts(prompts: &[String], fs_ctx: &FsContext) -> Result<()> {
    let registry = ToolRegistry::default();
    let routing_config = RoutingConfig::load_from_conductor_dir()?;
    let pipelines = load_pipelines(fs_ctx);
    let matcher = RoutingMatcher::with_pipelines(routing_config, pipelines);
    let mut executor = TaskExecutor::new(registry);

    if prompts.len() == 1 {
        // Single task - simple output
        let prompt = &prompts[0];
        println!("🎯 Prompt: {}", prompt);
        println!("   pwd: {}", fs_ctx.pwd().display());
        println!();
        executor.run_prompt(prompt, &matcher, fs_ctx)?;
    } else {
        // Multi-task execution
        println!("🎯 Multi-task execution: {} tasks", prompts.len());
        println!("   pwd: {}", fs_ctx.pwd().display());

        let prompt_refs: Vec<&str> = prompts.iter().map(|s| s.as_str()).collect();
        let task_ids = executor.run_prompts(&prompt_refs, &matcher, fs_ctx)?;

        println!();
        println!("\x1b[36m━━━ Task Summary ━━━\x1b[0m");
        for id in task_ids {
            if let Some(summary) = executor.task_summary(id) {
                println!("   {}", summary);
            }
        }
    }

    println!();
    println!("\x1b[32m✅ Done\x1b[0m");
    Ok(())
}

/// Load pipelines from .conductor/pipelines/
fn load_pipelines(fs_ctx: &FsContext) -> Vec<Pipeline> {
    let pipelines_dir = match fs_ctx.conductor_dir() {
        Some(dir) => dir.join("pipelines"),
        None => return vec![],
    };

    match Pipeline::load_all(&pipelines_dir) {
        Ok(pipelines) => {
            if !pipelines.is_empty() {
                debug!(count = pipelines.len(), "Loaded pipelines");
            }
            pipelines
        }
        Err(e) => {
            debug!(error = %e, "Failed to load pipelines");
            vec![]
        }
    }
}

/// Print usage help
fn print_usage() {
    println!("Conductor - ECS-driven local agent mesh orchestrator");
    println!();
    println!("Usage: conductor <PROMPT>");
    println!("       conductor <PROMPT> -t \"task 2\" -t \"task 3\"");
    println!("       conductor --init");
    println!("       conductor --list-tools");
    println!("       conductor --show-routes");
    println!("       conductor --info");
    println!("       conductor --install");
    println!();
    println!("Flags:");
    println!("   -v, --verbose    Show execution sequence");
    println!("   --trace          Show detailed debug output");
    println!("   -t, --task       Add additional tasks for multi-task execution");
    println!();
    println!("Run 'conductor --help' for more options.");
}

/// Initialize tracing based on verbosity flags
fn init_logging(verbose: bool, trace: bool) {
    let filter = if trace {
        EnvFilter::new("conductor=debug")
    } else if verbose {
        EnvFilter::new("conductor=info")
    } else {
        EnvFilter::new("conductor=warn")
    };

    fmt()
        .with_env_filter(filter)
        .with_target(false)
        .with_level(true)
        .without_time()
        .init();
}