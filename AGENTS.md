# AGENTS.md

This repository is the public **`rust-kit`** monorepo:
standard Rust quality/security rules plus modular starter crates that other
projects and agents pick from on demand.
For detailed policies and exception procedures, see `docs/rules.md`, `rules/guardrails.md`, `rules/error-handling.md`, `rules/async.md`, `rules/guidelines.md`, and `rules/testing.md`.

## Core Workflow

1. Run `just check` before reporting work as complete (use `just build` / `just release` to verify before building).
   - `semgrep` CLI is **required locally** (`brew install semgrep` or `pipx install semgrep`); `verify-guardrails.sh` and `.githooks/pre-push` fail if it is missing (in CI, the dedicated `Semgrep Rules` job enforces it). If `semgrep` is temporarily unavailable locally, verify via Docker: `docker run --rm -v "$(pwd):/src" -w /src semgrep/semgrep semgrep --test --config .semgrep/rules .semgrep/tests` and `semgrep scan --config .semgrep/rules --disable-nosem --error --metrics=off .`.
   - If other optional external CLIs (`cargo-deny`, `gitleaks`) are not installed locally, explicitly note which checks were skipped.
2. Optionally enable local Git hooks with `just install-hooks` (`.githooks/` warns and skips missing external CLIs; CI enforces all checks).
3. When changing rules under `rules/` or `.semgrep/rules/`, add or update matching tests under `.semgrep/tests/` and run `just semgrep-test`.
4. To sync guardrails into another Rust repository, run `just sync-rules <target-repo-dir>` (`./scripts/sync-rules.sh`).
5. Format code with `just fmt` (`cargo fmt --all`).
6. When opening a pull request, follow `.github/pull_request_template.md` sections verbatim (`개요`, `변경 사항`, `영향 범위 / 호환성`, `검증`, `가드레일 체크리스트`) and check only commands actually run.

## Modular Crates (`crates/`)

- `runtime`: No-panic multi-threaded `tokio` runtime builder, graceful shutdown signal (`Ctrl+C` / `SIGTERM`), non-zero deadline helper (`timeout`), and span-propagating isolated task helpers (`join_isolated`, `spawn_isolated`, `spawn_blocking_isolated`).
- `telemetry`: OpenTelemetry (W3C `TraceContextPropagator`) + `tracing` subscriber setup (`RUST_LOG`, `Pretty`/`Json`, optional `otlp` feature).
- `http-client`: `reqwest` client builder backed by `rustls`, mandatory non-zero timeouts, and W3C `traceparent`/`tracestate` outbound injection (`inject_trace_context`, `with_trace_context`).
- `web`: `axum` server starter (`/healthz`, `ApiResponse`/`ApiError`/`SystemCode` `9xxx` envelope, 404 JSON fallback, optional `validation` feature with `ValidatedJson<T>` via `garde`, inbound W3C `traceparent`/`tracestate` extraction, HTTP tracing, request timeout, graceful shutdown).
- `db`: `sqlx` (`0.9.x`, `rustls` with native roots) database pool starter with mandatory non-zero timeouts, credential-free pool logging, optional `postgres`/`sqlite`/`macros` features, migration helpers, and `SELECT 1` readiness pings.
- Keep each starter crate focused, minimal, and free of unrelated dependencies. Inherit workspace metadata and lints (`[lints] workspace = true`).

## Non-Negotiable Rules

- **No silent lint bypass**: Do not edit `Cargo.toml [workspace.lints]`, `clippy.toml`, `rustfmt.toml`, `deny.toml`, `.gitleaks.toml`, or `.semgrep/` to make failing checks pass without explicit user approval. Production Clippy runs with `-F` (`forbid`) and Semgrep runs with `--disable-nosem`, so code-level suppressions cannot bypass them.
- **Clippy suppressions**: Never add `#[allow(clippy::...)]` (enforced as Semgrep `ERROR`). Use `#[expect(clippy::..., reason = "...")]` only where permitted (e.g., `disallowed_macros` in unit tests).
- **Safety / No-panic**: `unsafe_code` is forbidden. Do not use `unwrap()`, `expect()`, `panic!()`, `unreachable!()`, `assert*!()`, `todo!()`, `unimplemented!()`, direct indexing/slicing (`x[i]`, `&s[a..b]`), panicking `From` impls, `dbg!()`, `std::process::exit()`, `std::process::abort()`, `std::panic::catch_unwind()`, or `std::panic::AssertUnwindSafe` in production code. Use `.get(...)`, `Result`/`?`, `TryFrom`, and `runtime::spawn_isolated` / `spawn_blocking_isolated` for third-party panic isolation.
- **No placeholders**: Do not leave `todo!()`, `unimplemented!()`, `dbg!()`, or `TODO`/`FIXME`/`XXX`/`HACK` comments in code. Track follow-ups in issues instead.
- **Output**: Use `tracing`/structured logging in libraries and services. Restrict `println!`/`eprintln!` to CLI entrypoints with explicit `#[expect(..., reason = "...")]`.
- **Errors**: Prefer typed errors (domain enums implementing `std::error::Error`) returning `Result` for expected failures, `Option` for normal absence, inspect `JoinError::is_panic()` at async task boundaries for third-party panics, and log/fix unexpected panics instead of swallowing them. Return `ExitCode` or `Result` from `main`. (See `rules/error-handling.md`.)
- **Dependencies**: Prefer pure-Rust TLS (`rustls` over `openssl`). Pin shared versions under `[workspace.dependencies]`. No wildcard (`*`) versions. Avoid `tokio` `full` feature bundles.
- **Secrets**: Never commit tokens, API keys, `.env`, or credentials.
