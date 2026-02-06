# Architecture

Conductor uses an ECS (Entity-Component-System) architecture to orchestrate AI agent tasks.

## Core Structure

```
src/
├── main.rs                 # CLI entry, arg parsing
├── entities/               # ECS Entities
│   └── task.rs             # Task entity (prompt + components)
├── components/             # ECS Components
│   ├── status.rs           # Pending → Running → Completed/Failed
│   ├── context.rs          # Prompt, pwd, metadata
│   ├── routing.rs          # Matched rule, tool chain
│   └── execution_plan.rs   # Steps + dynamic chaining
├── systems/                # ECS Systems
│   ├── routing/            # Prompt → tool chain matching
│   ├── executor/           # Task execution engine
│   └── filesystem/         # PWD-aware context
├── tools/                  # Tool abstraction
│   └── registry.rs         # External tool discovery
├── config/                 # Configuration loaders
├── semantic/               # Codebase intelligence
│   ├── indexer.rs          # Code parsing and chunking
│   ├── embedder.rs         # Vector embeddings
│   └── store.rs            # Semantic search
└── services/               # Shared services
    └── semantic_store.rs   # Semantic search service
```

## Data Flow

```
Prompt
   ↓
┌──────────────────┐
│  RoutingMatcher  │  ← reads routing.toml
└────────┬─────────┘
         ↓
┌──────────────────┐
│  Task Entity     │
│  ├── Context     │
│  ├── Routing     │
│  └── ExecutionPlan
└────────┬─────────┘
         ↓
┌──────────────────┐
│  TaskExecutor    │
│  └── ToolRegistry → ExternalTool.execute()
└────────┬─────────┘
         ↓
      Output
```

## ECS Pattern

### Entities

- **Task**: The primary entity, represents a unit of work from a prompt

### Components

- **Status**: Lifecycle state (Pending, Running, Completed, Failed)
- **Context**: Execution context (prompt, pwd, metadata)
- **Routing**: Matched routing rule and tool chain
- **ExecutionPlan**: Ordered steps with dynamic chaining support

### Systems

- **RoutingSystem**: Matches prompts to tool chains via TOML rules
- **ExecutorSystem**: Runs tasks through their execution plans
- **FilesystemSystem**: Provides PWD-aware file operations

## Tool System

Tools are external executables defined in `tools.toml`:

```toml
[[tools]]
name = "my-tool"
description = "What it does"
executable = "tools/my-tool.sh"
pass_prompt = true
```

## Design Principles

1. **No hardcoded tools** — All tools external via `tools.toml`
2. **Config-driven routing** — TOML rules, not code
3. **ECS architecture** — Entities + Components + Systems
4. **Dynamic execution** — Plans can chain/modify mid-run
5. **PWD-aware** — Always knows caller's working directory
6. **Context-aware** — Semantic understanding of your codebase
