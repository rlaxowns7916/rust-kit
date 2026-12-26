# AGENTS.md

This repository uses the private Rust Template (`template-version: 0.1.0`).
For detailed policies and exception procedures, see `docs/rules.md`.

## Core Workflow

1. Run `just check` before reporting work as complete (use `just build` / `just release` to verify before building).
   - If external CLIs (`cargo-deny`, `semgrep`, `gitleaks`) are not installed locally, run `just check-rust` and explicitly note which external checks were skipped.
2. Optionally enable local Git hooks with `just install-hooks` (`.githooks/` warns and skips missing external CLIs; CI enforces all checks).
3. When changing Semgrep rules under `.semgrep/rules/`, add or update matching tests under `.semgrep/tests/` and run `just semgrep-test`.
4. Format code with `just fmt` (`cargo fmt --all`).

## Architecture Boundaries

- `crates/core`: pure domain types and business logic. Do not introduce CLI, HTTP, or database I/O here.
- `crates/app`: binary entrypoint and edge adapters (args, stdout/stderr, exit codes).
- Add new crates under `crates/` and inherit workspace metadata and lints (`[lints] workspace = true`).
- Keep dependency direction one-way (edge/adapters -> domain/core).

## Non-Negotiable Rules

- **No silent lint bypass**: Do not edit `Cargo.toml [workspace.lints]`, `clippy.toml`, `rustfmt.toml`, `deny.toml`, `.gitleaks.toml`, or `.semgrep/` to make failing checks pass without explicit user approval.
- **Clippy suppressions**: Never add `#[allow(clippy::...)]`. Use `#[expect(clippy::..., reason = "...")]` on the narrowest scope possible.
- **Semgrep suppressions**: Must include rule ID and reason: `// nosemgrep: <rule-id> -- <reason>`.
- **Safety / No-panic**: `unsafe_code` is forbidden. Do not use `unwrap()`, `expect()`, `panic!()`, `unreachable!()`, `todo!()`, `unimplemented!()`, direct indexing/slicing (`x[i]`, `&s[a..b]`), panicking `From` impls, `dbg!()`, or `std::process::exit()` in production code. Use `.get(...)`, `Result`/`?`, and `TryFrom`. (Tests are relaxed via `clippy.toml` except `todo!()`/`unimplemented!()`.)
- **No placeholders**: Do not leave `todo!()`, `unimplemented!()`, `dbg!()`, or `TODO`/`FIXME`/`XXX`/`HACK` comments in code. Track follow-ups in issues instead.
- **Output**: Use `tracing`/structured logging in libraries and services. Restrict `println!`/`eprintln!` to CLI entrypoints with explicit `#[expect(..., reason = "...")]`.
- **Errors**: Prefer typed errors (e.g., domain enums implementing `std::error::Error`) in library crates and return `ExitCode` or `Result` from `main`.
- **Dependencies**: Prefer pure-Rust TLS (`rustls` over `openssl`). Pin shared versions under `[workspace.dependencies]`. No wildcard (`*`) versions.
- **Secrets**: Never commit tokens, API keys, `.env`, or credentials.
