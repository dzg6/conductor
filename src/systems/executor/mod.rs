// Copyright 2024-2026 Mark Reynolds (@dzg6)
// SPDX-License-Identifier: BSL-1.1

//! Task executor system
//!
//! Executes tasks using the ECS architecture - creates tasks from prompts,
//! routes them, builds execution plans, and runs tool chains.

#![allow(dead_code)] // API methods available for future use

use anyhow::Result;
use tracing::{debug, info, instrument, span, Level};

use crate::components::{Context, ExecutionPlan, Routing, Status};
use crate::entities::{EntityId, EntityIdGenerator, Task};
use crate::systems::routing::RoutingMatcher;
use crate::systems::FsContext;
use crate::tools::{ToolContext, ToolRegistry};
use crate::ui::Spinner;

/// Executes tasks through the conductor pipeline
pub struct TaskExecutor {
    /// ID generator for new tasks
    id_gen: EntityIdGenerator,

    /// Tool registry
    registry: ToolRegistry,

    /// Active tasks (in a real ECS this would be a World)
    tasks: Vec<Task>,
}

impl TaskExecutor {
    /// Create a new task executor
    pub fn new(registry: ToolRegistry) -> Self {
        Self {
            id_gen: EntityIdGenerator::new(),
            registry,
            tasks: Vec::new(),
        }
    }

    /// Create a task from a prompt
    #[instrument(skip(self, fs_ctx), fields(prompt_len = prompt.len()))]
    pub fn create_task(&mut self, prompt: &str, fs_ctx: &FsContext) -> EntityId {
        let id = self.id_gen.next();
        let context = Context::from_fs_context(prompt, fs_ctx);
        let task = Task::new(id, prompt, context);

        info!(task_id = id.raw(), "Task created");
        debug!(prompt = %prompt, "Task prompt");

        self.tasks.push(task);
        id
    }

    /// Create multiple tasks from a list of prompts
    pub fn create_tasks(&mut self, prompts: &[&str], fs_ctx: &FsContext) -> Vec<EntityId> {
        prompts
            .iter()
            .map(|p| self.create_task(p, fs_ctx))
            .collect()
    }

    /// Route a task to determine its tool chain
    #[instrument(skip(self, matcher))]
    pub fn route_task(&mut self, task_id: EntityId, matcher: &RoutingMatcher) -> Result<()> {
        let task = self
            .get_task_mut(task_id)
            .ok_or_else(|| anyhow::anyhow!("Task not found: {:?}", task_id))?;

        let match_result = matcher.match_prompt(&task.prompt);

        let routing = Routing::from_match(
            match_result.tool_chain.clone(),
            match_result.matched_pattern.clone(),
            match_result.is_default,
        )
        .with_pipeline(match_result.is_pipeline, match_result.context_tool_indices.clone())
        .with_description(match_result.description.clone())
        .with_prompt_templates(match_result.prompt_templates.clone());

        info!(
            task_id = task_id.raw(),
            matched = !match_result.is_default,
            pattern = ?match_result.matched_pattern,
            pipeline = match_result.is_pipeline,
            "Task routed"
        );
        debug!(tool_chain = ?match_result.tool_chain, "Tool chain selected");

        if match_result.is_pipeline {
            debug!(
                context_tools = ?match_result.context_tool_indices,
                "Pipeline mode enabled"
            );
        }

        // Create execution plan from tool chain
        let plan = ExecutionPlan::from_tool_chain(&match_result.tool_chain);

        task.routing = Some(routing);
        task.execution_plan = Some(plan);

        Ok(())
    }

    /// Execute a single task
    #[instrument(skip(self))]
    pub fn execute_task(&mut self, task_id: EntityId) -> Result<()> {
        // Get task info (we need to avoid borrow issues)
        let (prompt, tool_chain, is_pipeline, context_tool_indices, prompt_templates) = {
            let task = self
                .get_task_mut(task_id)
                .ok_or_else(|| anyhow::anyhow!("Task not found: {:?}", task_id))?;

            task.start();
            info!(task_id = task_id.raw(), "Task execution started");

            let tool_chain = task
                .execution_plan
                .as_ref()
                .map(|p| p.steps.iter().map(|s| s.tool_name.clone()).collect::<Vec<_>>())
                .unwrap_or_default();

            let (is_pipeline, context_tool_indices, prompt_templates) = task
                .routing
                .as_ref()
                .map(|r| (r.is_pipeline, r.context_tool_indices.clone(), r.prompt_templates.clone()))
                .unwrap_or((false, vec![], vec![]));

            (task.prompt.clone(), tool_chain, is_pipeline, context_tool_indices, prompt_templates)
        };

        if tool_chain.is_empty() {
            let task = self.get_task_mut(task_id).unwrap();
            task.fail("No tools in execution plan");
            return Ok(());
        }

        // Track accumulated context for pipeline mode
        let mut accumulated_context = String::new();

        if is_pipeline {
            info!("Executing in pipeline mode");
        }

        // Execute each tool in the chain
        for (step_idx, tool_name) in tool_chain.iter().enumerate() {
            let _tool_span = span!(Level::INFO, "step", tool = %tool_name, step = step_idx).entered();

            // Update step status
            if let Some(task) = self.get_task_mut(task_id) {
                if let Some(plan) = &mut task.execution_plan {
                    if let Some(step) = plan.steps.get_mut(step_idx) {
                        step.start();
                    }
                }
            }

            // Determine the effective prompt for this step
            let step_prompt = prompt_templates
                .get(step_idx)
                .and_then(|t| t.as_ref())
                .cloned()
                .unwrap_or_else(|| prompt.clone());

            // Create context for this step
            let mut ctx = ToolContext::new(&step_prompt);

            // In pipeline mode, check if this tool should receive accumulated context
            let is_context_tool = context_tool_indices.contains(&step_idx);

            if is_pipeline && !accumulated_context.is_empty() && !is_context_tool {
                // Pass accumulated context to non-context tools (usually the final agent)
                ctx = ctx.with_pipeline_context(&accumulated_context);
                debug!(
                    context_len = accumulated_context.len(),
                    "Passing accumulated context to tool"
                );
            }

            info!(
                is_context_tool = is_context_tool,
                has_pipeline_context = ctx.pipeline_context.is_some(),
                using_template = prompt_templates.get(step_idx).and_then(|t| t.as_ref()).is_some(),
                "Executing tool"
            );

            match self.registry.get(tool_name) {
                Some(tool) => {
                    let spinner = Spinner::start(format!("Running {}...", tool_name));

                    match tool.execute(&ctx) {
                        Ok(result) => {
                            debug!(
                                output_len = result.output.len(),
                                success = result.success,
                                "Tool complete"
                            );

                            // In pipeline mode, accumulate context from context tools
                            if is_pipeline && is_context_tool && result.success {
                                if !accumulated_context.is_empty() {
                                    accumulated_context.push_str("\n\n---\n\n");
                                }
                                accumulated_context.push_str(&format!(
                                    "Output from {}:\n{}",
                                    tool_name, result.output
                                ));
                                debug!(
                                    accumulated_len = accumulated_context.len(),
                                    "Context accumulated from tool"
                                );
                            }

                            // Update step result
                            if let Some(task) = self.get_task_mut(task_id) {
                                if let Some(plan) = &mut task.execution_plan {
                                    if let Some(step) = plan.steps.get_mut(step_idx) {
                                        step.complete(result.output.clone(), result.success);
                                    }
                                    plan.advance();
                                }
                            }

                            if result.success {
                                if is_pipeline && is_context_tool {
                                    // For context tools, show abbreviated output
                                    let preview = truncate(&result.output, 100);
                                    spinner.success(format!("{}: {} (context gathered)", tool_name, preview));
                                } else {
                                    spinner.success(format!("{}: {}", tool_name, result.output));
                                }
                            } else {
                                spinner.fail(format!(
                                    "{}: {} (tool reported failure)",
                                    tool_name, result.output
                                ));
                            }
                        }
                        Err(e) => {
                            if let Some(task) = self.get_task_mut(task_id) {
                                if let Some(plan) = &mut task.execution_plan {
                                    if let Some(step) = plan.steps.get_mut(step_idx) {
                                        step.fail(e.to_string());
                                    }
                                }
                            }
                            spinner.fail(format!("{}: {}", tool_name, e));
                        }
                    }
                }
                None => {
                    info!("Unknown tool, skipping");
                    println!("\x1b[33m⚠\x1b[0m  Unknown tool: {} (skipping)", tool_name);

                    if let Some(task) = self.get_task_mut(task_id) {
                        if let Some(plan) = &mut task.execution_plan {
                            if let Some(step) = plan.steps.get_mut(step_idx) {
                                step.fail("Unknown tool".to_string());
                            }
                            plan.advance();
                        }
                    }
                }
            }
        }

        // Mark task complete
        if let Some(task) = self.get_task_mut(task_id) {
            let all_success = task
                .execution_plan
                .as_ref()
                .map(|p| p.steps.iter().all(|s| s.status.is_success()))
                .unwrap_or(false);

            if all_success {
                task.complete();
                info!(task_id = task_id.raw(), "Task completed successfully");
            } else {
                task.fail("One or more steps failed");
                info!(task_id = task_id.raw(), "Task completed with failures");
            }
        }

        Ok(())
    }

    /// Execute multiple tasks sequentially
    #[instrument(skip(self))]
    pub fn execute_tasks(&mut self, task_ids: &[EntityId]) -> Result<()> {
        info!(count = task_ids.len(), "Executing multiple tasks");

        for (idx, &task_id) in task_ids.iter().enumerate() {
            let _task_span = span!(Level::INFO, "task", idx = idx, id = task_id.raw()).entered();

            // Print task header
            if let Some(task) = self.get_task(task_id) {
                println!();
                println!(
                    "\x1b[36m━━━ Task {}/{}: {}\x1b[0m",
                    idx + 1,
                    task_ids.len(),
                    truncate(&task.prompt, 50)
                );
            }

            self.execute_task(task_id)?;
        }

        Ok(())
    }

    /// Execute a prompt (convenience method that creates, routes, and executes)
    pub fn run_prompt(
        &mut self,
        prompt: &str,
        matcher: &RoutingMatcher,
        fs_ctx: &FsContext,
    ) -> Result<EntityId> {
        let task_id = self.create_task(prompt, fs_ctx);
        self.route_task(task_id, matcher)?;
        self.execute_task(task_id)?;
        Ok(task_id)
    }

    /// Execute multiple prompts
    pub fn run_prompts(
        &mut self,
        prompts: &[&str],
        matcher: &RoutingMatcher,
        fs_ctx: &FsContext,
    ) -> Result<Vec<EntityId>> {
        let task_ids: Vec<_> = prompts
            .iter()
            .map(|p| {
                let id = self.create_task(p, fs_ctx);
                self.route_task(id, matcher).ok();
                id
            })
            .collect();

        self.execute_tasks(&task_ids)?;
        Ok(task_ids)
    }

    /// Get a task by ID
    pub fn get_task(&self, id: EntityId) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id == id)
    }

    /// Get a task by ID mutably
    pub fn get_task_mut(&mut self, id: EntityId) -> Option<&mut Task> {
        self.tasks.iter_mut().find(|t| t.id == id)
    }

    /// Get all tasks
    pub fn tasks(&self) -> &[Task] {
        &self.tasks
    }

    /// Get task summary for display
    pub fn task_summary(&self, id: EntityId) -> Option<String> {
        self.get_task(id).map(|task| {
            let status_icon = match &task.status {
                Status::Pending => "⏳",
                Status::Running => "🔄",
                Status::Completed => "✅",
                Status::Failed(_) => "❌",
                Status::Cancelled => "🚫",
            };

            let steps = task
                .execution_plan
                .as_ref()
                .map(|p| format!("{}/{}", p.completed_steps(), p.total_steps()))
                .unwrap_or_else(|| "0/0".to_string());

            format!(
                "{} [{}] {} (steps: {})",
                status_icon,
                task.id.raw(),
                truncate(&task.prompt, 40),
                steps
            )
        })
    }
}

/// Truncate a string to max length with ellipsis
fn truncate(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else {
        format!("{}...", &s[..max_len - 3])
    }
}