# Contributing to Conductor

Thank you for your interest in contributing to Conductor! 

## Getting Started

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Make your changes
4. Run tests (`cargo test`)
5. Run formatting (`cargo fmt`)
6. Commit with sign-off (`git commit -s -m 'Add amazing feature'`)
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

## Developer Certificate of Origin (DCO)

All contributions must include a `Signed-off-by` line in the commit message, certifying that you have the right to submit the work under the project's license. This is the [Developer Certificate of Origin](https://developercertificate.org/):

> By making a contribution to this project, I certify that:
>
> (a) The contribution was created in whole or in part by me and I have the right to submit it under the open source license indicated in the file; or
>
> (b) The contribution is based upon previous work that, to the best of my knowledge, is covered under an appropriate open source license and I have the right under that license to submit that work with modifications, whether created in whole or in part by me, under the same open source license; or
>
> (c) The contribution was provided directly to me by some other person who certified (a), (b) or (c) and I have not modified it.

**To sign off your commits:**

```bash
git commit -s -m "Your commit message"
```

This adds a `Signed-off-by: Your Name <your@email.com>` line to your commit. PRs without sign-off will not be merged.

## License

By contributing, you agree that your contributions will be licensed under the project's [BSL-1.1](LICENSE) terms (converting to Apache 2.0 on February 6, 2029).

---

Thank you for helping make AI development more sustainable! 🌱
