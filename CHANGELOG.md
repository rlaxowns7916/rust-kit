# Changelog

## Unreleased (PR #10)

- Enforce compile-time coding conventions in `Cargo.toml [workspace.lints.clippy]`:
  - `wildcard_enum_match_arm = "deny"` (exhaustive enum matching; external `#[non_exhaustive]` enums may use `#[expect]`)
  - `match_wildcard_for_single_variants`, `match_same_arms`, `enum_glob_use`, `fn_params_excessive_bools`, `trivially_copy_pass_by_ref`, `redundant_closure_for_method_calls`, `clone_on_ref_ptr`, `use_self`, `unnecessary_wraps` (`warn`, failed by `-D warnings` in CI).
- Bump `.rust-kit-version` to `0.6.0`.

## v0.5.0 (PR #9)

- Consolidate GitHub Actions CI (`ci.yml` and `reusable-ci.yml`) from 8 jobs into 4 grouped jobs (`rust`, `deny`, `semgrep`, `gitleaks`).
- Deepen `scripts/verify-guardrails.sh` to verify core `[workspace.lints]` rules, `-F` Clippy forbid flags, and `--disable-nosem`.
- Add `scripts/sync-rules.sh --check` dry-run drift detection mode.
- Add Semgrep rules and tests: `rust-no-detached-spawn`, `dockerfile-avoid-latest-tag`, `dockerfile-avoid-root-user`, and dedicated `gha-pull-request-target-checkout` test coverage.
- Add `cargo-machete` unused-dependency check (`just unused-deps` + CI `rust` job).
- Add end-to-end `web -> http-client` W3C `trace_id` propagation integration test (`crates/web/tests/trace_propagation.rs`).

## v0.4.0

- Add `rules/async.md` (Tokio concurrency patterns, cancellation safety, `M-ASYNC-FN`, `M-ASYNC-STACK-SIZE`, `M-YIELD-POINTS`, `M-TYPES-SEND`, `M-SERVICES-CLONE`).
- Add `rules/guidelines.md` (curated Tier 1 Microsoft Pragmatic Rust Guidelines matrix and explicit `rust-kit` overrides).
- Align `rules/error-handling.md` with `M-ERRORS-CANONICAL-STRUCTS`, `M-FROM-ERROR`, and `M-APP-ERROR`.
- Dependabot bumps: `actions/checkout@v7` (#6) and `gitleaks/gitleaks-action@v3` (#7).

## v0.3.0

- Enforce zero-review production Clippy `-F` (`forbid`) gate and Semgrep `--disable-nosem`.
- Ban `std::panic::AssertUnwindSafe` and upgrade `rust-prefer-expect-over-allow` to `ERROR`.
- Add `runtime::TaskError`, `join_isolated`, `spawn_isolated`, and `spawn_blocking_isolated`.

## v0.2.0

- Add `.rust-kit-version`, `rules/guardrails.md`, `rules/error-handling.md`, `scripts/sync-rules.sh`, and `scripts/verify-guardrails.sh`.
- Add `.github/workflows/reusable-ci.yml`, `.github/dependabot.yml`, and Semgrep CI rules.
- Ban `assert*!`, `debug_assert*!`, `abort`, `exit`, and `catch_unwind` via Clippy.

## v0.1.0 (initial)

- Convert repository into modular `rust-kit` starter crates (`runtime`, `telemetry`, `http-client`, `web`) with OpenTelemetry W3C Trace Context propagation.
- Baseline strict Clippy no-panic lints, Semgrep CE rules, `cargo-deny` v2, `gitleaks`, `justfile`, `.githooks/`, and CI.
