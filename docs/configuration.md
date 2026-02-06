# Configuration

Conductor is configured through TOML files in your project's `.conductor/` directory.

## Directory Structure

```
.conductor/
├── config.toml      # Runtime settings
├── routing.toml     # Prompt patterns → tool chains
├── tools.toml       # External tool definitions
├── tools/           # Executable scripts
└── pipelines/       # Named reusable pipelines
```

## config.toml

Runtime settings for Conductor:

```toml
[general]
log_level = "info"           # debug, info, warn, error
timeout_seconds = 300        # Task timeout

[context]
max_tokens = 4000            # Context window budget
include_gitignore = true     # Respect .gitignore

[semantic]
enabled = true               # Enable semantic search
model = "all-MiniLM-L6-v2"   # Embedding model
```

## routing.toml

Define how prompts map to tool chains:

```toml
[[rules]]
pattern = "fix.*bug"
tools = ["analyze", "cursor-cli"]
description = "Bug fixing workflow"
priority = 10

[[rules]]
pattern = "add.*feature"
tools = ["plan", "implement", "test"]
description = "Feature development"
priority = 5

[[rules]]
pattern = ".*"
tools = ["cursor-cli"]
description = "Default fallback"
priority = 0
```

### Rule Fields

| Field | Required | Description |
|-------|----------|-------------|
| `pattern` | Yes | Regex pattern to match prompts |
| `tools` | Yes | Ordered list of tools to execute |
| `description` | No | Human-readable description |
| `priority` | No | Higher wins on conflicts (default: 0) |

## tools.toml

Define external tools:

```toml
[[tools]]
name = "cursor-cli"
description = "Send to Cursor IDE"
executable = "tools/cursor-cli.sh"
pass_prompt = true

[[tools]]
name = "analyze"
description = "Analyze codebase context"
executable = "tools/analyze.sh"
pass_prompt = true
timeout = 60
```

### Tool Fields

| Field | Required | Description |
|-------|----------|-------------|
| `name` | Yes | Tool identifier used in routing |
| `executable` | Yes | Path to script (relative to `.conductor/`) |
| `description` | No | Human-readable description |
| `pass_prompt` | No | Pass prompt as argument (default: false) |
| `timeout` | No | Override global timeout (seconds) |

## CLI Commands

| Command | Purpose |
|---------|---------|
| `conductor "prompt"` | Execute task with routing |
| `conductor --init` | Scaffold `.conductor/` structure |
| `conductor --list-tools` | Show available tools |
| `conductor --show-routes` | Show routing rules |
| `conductor --info` | Show pwd, binary path |
| `conductor -v` | Verbose (INFO logs) |
| `conductor --trace` | Debug (full I/O logging) |

## Environment Variables

| Variable | Description |
|----------|-------------|
| `CONDUCTOR_CONFIG` | Override config directory path |
| `CONDUCTOR_LOG` | Override log level |
