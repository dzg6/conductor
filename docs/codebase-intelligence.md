# Codebase Intelligence

Conductor includes a semantic understanding layer that enables context-aware agent orchestration.

## Overview

Codebase intelligence provides:
- **Semantic search** — Find code by meaning, not just text
- **Symbol indexing** — Understand functions, types, and relationships
- **Pattern detection** — Recognize coding patterns and conventions
- **Context assembly** — Build minimal, relevant context for tasks

## Components

### Indexer

The indexer parses your codebase and creates searchable chunks:

```
Source Files → Parser → Chunks → Embeddings → Vector Store
```

Supported languages:
- Rust
- TypeScript/JavaScript
- Python
- More via tree-sitter

### Embedder

Converts code chunks to vector embeddings using local models:

```toml
# config.toml
[semantic]
model = "all-MiniLM-L6-v2"   # Fast, local model
```

Models run entirely on your machine — no API calls required.

### Semantic Store

Stores and searches embeddings:

```rust
// Internal API
let results = store.search("authentication logic", 10)?;
for chunk in results {
    println!("{}: {}", chunk.file_path, chunk.similarity);
}
```

## Usage

### Enable Semantic Search

```toml
# .conductor/config.toml
[semantic]
enabled = true
auto_index = true
```

### Manual Indexing

```bash
# Index current project
conductor index

# Index with verbose output
conductor index -v
```

### Search

```bash
# Search for relevant code
conductor search "how does authentication work"
```

## Context Assembly

When you run a task, Conductor uses semantic search to find relevant code:

```
Prompt: "Fix the login bug"
         ↓
┌─────────────────────────┐
│  Semantic Search        │
│  Query: "login bug"     │
│  Results:               │
│  - auth/login.rs (0.89) │
│  - user/session.rs (0.72)
└─────────────────────────┘
         ↓
┌─────────────────────────┐
│  Context Assembly       │
│  Include:               │
│  - login.rs (relevant)  │
│  - session.rs (related) │
│  Exclude:               │
│  - 500 other files      │
└─────────────────────────┘
         ↓
      Minimal Context → Agent
```

This reduces token usage by 10x compared to naive "send everything" approaches.

## Configuration

```toml
[semantic]
enabled = true
model = "all-MiniLM-L6-v2"
chunk_size = 512              # Tokens per chunk
chunk_overlap = 64            # Overlap between chunks
max_results = 20              # Search result limit

[semantic.ignore]
patterns = [
    "target/",
    "node_modules/",
    "*.min.js"
]
```

## Performance

### Indexing

- First index: ~1-5 seconds per 1000 lines
- Incremental: Only changed files re-indexed

### Search

- Query time: <50ms typical
- Runs entirely local, no network latency

### Storage

- Vector store: ~10KB per 1000 lines of code
- Stored in `.conductor/semantic/`
