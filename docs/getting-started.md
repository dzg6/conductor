# Getting Started

Get Conductor running in your project in under 5 minutes.

## Prerequisites

- Rust 1.70+ (for building from source)
- A project directory to orchestrate

## Installation

### From Source

```bash
git clone https://github.com/your-org/conductor
cd conductor
cargo build --release

# Install to your local bin
./target/release/conductor --install
```

### From Cargo

```bash
cargo install conductor
```

## Initialize Your Project

Navigate to your project and initialize Conductor:

```bash
cd your-project
conductor init
```

This creates a `.conductor/` directory with:

```
.conductor/
├── config.toml      # Runtime settings
├── routing.toml     # Prompt patterns → tool chains
├── tools.toml       # External tool definitions
└── tools/           # Executable scripts
```

## Your First Task

Run a simple task to verify everything works:

```bash
conductor "hello world"
```

Conductor will:
1. Match your prompt against routing rules
2. Assemble minimal context from your codebase
3. Execute the matched tool chain
4. Return the result

## Configuration

Edit `.conductor/routing.toml` to define how prompts route to tools:

```toml
[[rules]]
pattern = "fix.*bug"
tools = ["analyze", "cursor-cli"]
description = "Bug fixing workflow"
```

See [Configuration](configuration.md) for full details.

## Next Steps

- [Architecture](architecture.md) — Understand how Conductor works
- [Configuration](configuration.md) — Customize routing and tools
- [Agent Mesh](agent-mesh.md) — Coordinate across multiple projects
- [Codebase Intelligence](codebase-intelligence.md) — Semantic search and indexing
