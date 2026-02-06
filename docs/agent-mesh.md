# Agent Mesh

Conductor's agent mesh enables multiple Conductor instances to coordinate across projects on your local machine.

## Concept

Instead of one monolithic AI agent trying to understand your entire system, the agent mesh uses **specialized agents** that each focus on a specific domain:

```
┌─────────────────────────────────────────────────┐
│                  Local Machine                   │
│                                                  │
│  ┌──────────┐  ┌──────────┐  ┌──────────┐       │
│  │ Frontend │  │ Backend  │  │  Infra   │       │
│  │ Conductor│  │ Conductor│  │ Conductor│       │
│  └────┬─────┘  └────┬─────┘  └────┬─────┘       │
│       │             │             │              │
│       └─────────────┼─────────────┘              │
│                     ↓                            │
│              ┌──────────┐                        │
│              │  Mesh    │                        │
│              │ Coordinator                       │
│              └──────────┘                        │
└─────────────────────────────────────────────────┘
```

## Benefits

### Context Efficiency

Each agent only loads context relevant to its domain:
- Frontend agent knows React, CSS, components
- Backend agent knows APIs, databases, services
- Neither wastes tokens on the other's domain

### Specialized Expertise

Agents can have domain-specific:
- Routing rules
- Tool chains
- Context assembly strategies

### Parallel Execution

Independent tasks can run across agents simultaneously.

## Setup

### Multi-Project Workspace

Initialize Conductor in each project:

```bash
cd frontend-app
conductor init

cd ../backend-api
conductor init

cd ../infrastructure
conductor init
```

### Cross-Project Routing

In your main project's `routing.toml`, define cross-project handoffs:

```toml
[[rules]]
pattern = "frontend.*"
tools = ["delegate-frontend"]
description = "Route to frontend agent"

[[rules]]
pattern = "api.*|backend.*"
tools = ["delegate-backend"]
description = "Route to backend agent"
```

### Delegation Tools

Create delegation tools that invoke other Conductor instances:

```bash
#!/bin/bash
# tools/delegate-frontend.sh
cd ../frontend-app
conductor "$1"
```

## Communication

Agents communicate through:
- **Shared filesystem** — Results written to known locations
- **Stdout/stderr** — Captured and passed between agents
- **Exit codes** — Success/failure signaling

## Context Sharing

When agents need shared context:

```toml
# In shared-context.toml
[shared]
api_schema = "../backend-api/openapi.yaml"
component_index = "../frontend-app/.conductor/index.json"
```

## Future: Mesh Protocol

Planned features for advanced mesh coordination:
- Agent discovery and registration
- Structured message passing
- Distributed task queues
- Shared semantic index
