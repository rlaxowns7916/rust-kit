---
tracker: github-issues
ready_label: "symphony:ready"
light_labels:
  - "trivial"
  - "docs"
  - "test"
max_retries: 3
verify: "just check"
---

# Repository Workflow

You are working on a single GitHub Issue in an isolated git worktree. Keep context lean and focused on this issue only.

1. Read `AGENTS.md` and only the `rules/*.md` files relevant to this change.
2. Implement the minimal fix or feature required by the issue. Do not weaken `Cargo.toml [workspace.lints]`, `clippy.toml`, `rustfmt.toml`, `deny.toml`, `.gitleaks.toml`, or `.semgrep/`.
3. Follow `rules/error-handling.md` (no panics, `unwrap`, `expect`, `#[allow(clippy::...)]`, or `unsafe` in production code; isolate third-party panics with `runtime::spawn_isolated` / `spawn_blocking_isolated`).
4. Run `just check` (or `./scripts/verify-guardrails.sh`, `cargo fmt --all -- --check`, Clippy `-F`, `cargo test --workspace --all-features`, `cargo deny check`, and `semgrep` scan) before opening a PR.
5. Open a PR linked to the issue (`Closes #<number>`) using `.github/pull_request_template.md`, reporting only commands actually executed.
