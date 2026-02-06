# Contributing to Conductor

Thank you for your interest in contributing to Conductor! 

## Getting Started

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Make your changes
4. Run tests (`cargo test`)
5. Run formatting (`cargo fmt`)
6. Commit (`git commit -m 'Add amazing feature'`)
7. Push (`git push origin feature/amazing-feature`)
8. Open a Pull Request

## Development Setup

```bash
# Clone your fork
git clone https://github.com/YOUR_USERNAME/conductor
cd conductor

# Build
cargo build

# Run tests
cargo test

# Run with example
cargo run -- "Your task here"
```

## Code Style

- Run `cargo fmt` before committing
- Run `cargo clippy` and address warnings
- Add tests for new functionality
- Update documentation as needed
- Keep commits focused and atomic

## Pull Request Process

1. Update README.md if adding user-facing features
2. Update docs/ for new functionality
3. Ensure all CI checks pass
4. **All PRs require review and approval from the project owner (@dzg6) before merging** — no exceptions
5. Squash commits if requested
6. Only the project owner merges into `main`

> **Note:** Conductor uses a single-owner governance model. All contributions, regardless of size, must be reviewed and approved by the project owner before entering mainline. See [GOVERNANCE.md](GOVERNANCE.md) for details.

## Reporting Issues

When reporting issues, please include:

- Conductor version (`conductor --version`)
- Operating system
- Steps to reproduce
- Expected vs actual behavior
- Relevant logs or error messages

## Feature Requests

We welcome feature requests! Please:

1. Check existing issues first
2. Describe the use case
3. Explain why it would benefit others
4. Be open to discussion

## Code of Conduct

Please read and follow our [Code of Conduct](CODE_OF_CONDUCT.md).

## Questions?

- Open a GitHub Discussion
- Join our Discord *(coming soon)*

## License

By contributing, you agree that your contributions will be licensed under the project's [BSL-1.1](LICENSE) terms (converting to Apache 2.0 on February 6, 2029).

---

Thank you for helping make AI development more sustainable! 🌱
