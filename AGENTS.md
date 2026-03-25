# AGENTS.md

Operational guidance for coding agents working in `kube-sane`.

## Repository Snapshot

- Language: Rust
- Package manager/build tool: Cargo
- Rust edition: 2024 (`Cargo.toml`)
- Current crate type: binary (`src/main.rs`)
- Current scope: very early scaffold; no tests or lint config committed yet

## Source of Truth

- Always follow this file first for agent behavior in this repo.
- If repo-specific policy files are later added, they override generic guidance.
- At the time of writing, these files were **not found**:
  - `.cursorrules`
  - `.cursor/rules/`
  - `.github/copilot-instructions.md`
- If any of the above appear, re-read and align before making further edits.

## Setup Commands

- Check toolchain: `rustc --version && cargo --version`
- Fetch dependencies: `cargo fetch`
- Build debug binary: `cargo build`
- Build release binary: `cargo build --release`
- Run app: `cargo run`
- Run with args: `cargo run -- <args>`

## Test Commands

Even if tests are not present yet, use the standard Cargo flow.

- Run all tests: `cargo test`
- Run tests in one module/file by name filter: `cargo test <module_or_substring>`
- Run a single test exactly: `cargo test <test_name> -- --exact`
- Show test output: `cargo test <test_name> -- --exact --nocapture`
- Run integration test target: `cargo test --test <integration_test_file_stem>`
- Run doc tests: `cargo test --doc`
- Fast check without running tests: `cargo test --no-run`

## Lint / Format / QA Commands

- Format check: `cargo fmt --all -- --check`
- Apply formatting: `cargo fmt --all`
- Lint (strict): `cargo clippy --all-targets --all-features -- -D warnings`
- Basic compile check: `cargo check`
- Full local gate (recommended before commit):
  - `cargo fmt --all -- --check`
  - `cargo clippy --all-targets --all-features -- -D warnings`
  - `cargo test`

## Expected Agent Workflow

- Read relevant files before editing.
- Make minimal, focused changes tied to the requested outcome.
- Prefer clear correctness over premature optimization.
- Run targeted checks first, then broader checks.
- If you change public behavior, add/update tests in the same change.
- Keep diffs small and easy to review.

## Architecture Direction (Current + Near-Term)

For upcoming `kube-sane` work, prefer this shape:

- `src/main.rs`: CLI entrypoint and argument parsing only.
- `src/lib.rs`: reusable core logic for validation and graph building.
- `src/model/`: typed Kubernetes resource representations used internally.
- `src/parse/`: manifest loading/decoding and normalization.
- `src/graph/`: cross-resource dependency graph construction.
- `src/rules/`: validation passes (selectors, ports, references, namespace checks).
- `tests/`: integration scenarios using fixture YAMLs.

Keep CLI UX and validation engine decoupled so rules can be tested without shelling out.

## Code Style Guidelines (Rust)

### Formatting

- Always use `rustfmt` defaults; do not hand-format around it.
- Keep functions and types small and cohesive.
- Prefer one responsibility per module.

### Imports

- Group imports in this order:
  1. Standard library
  2. External crates
  3. Internal crate modules (`crate::...`)
- Avoid wildcard imports (`use x::*`) unless in tests and clearly justified.
- Import only what is used.

### Naming

- Types/traits/enums: `UpperCamelCase`
- Functions/modules/variables: `snake_case`
- Constants/statics: `SCREAMING_SNAKE_CASE`
- Test names should describe behavior, not implementation details.
- Prefer domain terms from Kubernetes (`service`, `selector`, `ingress_rule`).

### Types and Ownership

- Prefer explicit domain types over loose maps/tuples.
- Use `struct`/`enum` to model validation inputs and findings.
- Borrow (`&T`, `&str`) where possible; clone intentionally and sparingly.
- Prefer iterators and slices over allocating intermediate vectors when unnecessary.
- Keep public APIs stable and documented.

### Error Handling

- Do not use `unwrap()`/`expect()` in production paths.
- Return `Result<T, E>` from fallible functions.
- Use structured error types (`thiserror` is recommended when dependencies grow).
- Add context to propagated errors so users know which file/resource failed.
- Surface human-readable CLI errors; reserve debug details for logs.

### Logging and CLI Output

- Keep user-facing output concise and actionable.
- Print validation findings in deterministic order.
- Use severity levels consistently (`error`, `warning`, `info`).
- Include resource identity in messages (`kind/name namespace`).

### Validation Rule Style

- Each rule should:
  - have a single clear purpose,
  - accept typed inputs,
  - emit deterministic findings,
  - avoid side effects.
- Keep rule evaluation independent; aggregate in a coordinator.
- Prefer pure functions for cross-resource checks.

### Testing Conventions

- Unit tests near implementation (`mod tests` in file) for small logic.
- Integration tests in `tests/` for end-to-end manifest scenarios.
- Use fixture directories with descriptive names:
  - `tests/fixtures/valid/...`
  - `tests/fixtures/invalid/...`
- Assert on both finding code and key message content.
- Cover edge cases: missing namespace, mismatched labels, absent service backend.

### Documentation

- Add doc comments for public modules/types/functions.
- Keep README/CLI help aligned with actual flags and behavior.
- When adding a rule, document:
  - what it checks,
  - why it matters,
  - a failing example,
  - expected output.

## Performance and Determinism

- Prefer deterministic maps/ordering when printing results.
- Avoid unnecessary filesystem rescans.
- Parse once, validate many rules over shared in-memory state.
- Keep startup latency low for local CLI use.

## Safety and Change Management

- Do not introduce destructive file operations without explicit need.
- Avoid unrelated refactors in feature/fix PRs.
- Preserve backward-compatible CLI behavior unless change is requested.
- If you must break behavior, update tests and docs in same change.

## Quick Pre-PR Checklist

- Code formatted (`cargo fmt --all`)
- No clippy warnings (`cargo clippy --all-targets --all-features -- -D warnings`)
- Tests pass (`cargo test`)
- New behavior covered by tests
- Error messages actionable
- Docs/help text updated for user-visible changes
