# Task runner for the Rust template repository.
# Run `just` to list all available recipes.

set shell := ["bash", "-euo", "pipefail", "-c"]

# List available recipes
default:
    @just --list

# Install recommended external verification tools (macOS/Homebrew or cargo)
setup:
    @echo "Checking required tools..."
    @command -v semgrep >/dev/null 2>&1 || { echo "ERROR: semgrep is required. Install: brew install semgrep (or pipx install semgrep)" >&2; exit 1; }
    @command -v cargo-deny >/dev/null 2>&1 || echo "Install cargo-deny: cargo install --locked cargo-deny (or brew install cargo-deny)"
    @command -v cargo-machete >/dev/null 2>&1 || echo "Install cargo-machete: cargo install --locked cargo-machete (or brew install cargo-machete)"
    @command -v cargo-mutants >/dev/null 2>&1 || echo "Install cargo-mutants: cargo install --locked cargo-mutants"
    @command -v gitleaks >/dev/null 2>&1 || echo "Install gitleaks: brew install gitleaks"

# Format all workspace Rust code
fmt:
    cargo fmt --all

# Check formatting without modifying files
fmt-check:
    cargo fmt --all -- --check

# Run strict zero-review Clippy gate:
# - Production (--lib --bins): -F (forbid) prevents #[allow]/#[expect] bypasses
# - Tests (--tests): -D warnings (test modules may #[expect(clippy::disallowed_macros)])
lint:
    cargo clippy --workspace --lib --bins --all-features -- -D warnings \
        -F clippy::disallowed_methods \
        -F clippy::disallowed_macros \
        -F clippy::disallowed_types \
        -F clippy::unwrap_used \
        -F clippy::expect_used \
        -F clippy::panic \
        -F clippy::panic_in_result_fn \
        -F clippy::unwrap_in_result \
        -F clippy::unreachable \
        -F clippy::todo \
        -F clippy::unimplemented \
        -F clippy::indexing_slicing \
        -F clippy::string_slice \
        -F clippy::fallible_impl_from \
        -F clippy::get_unwrap \
        -F clippy::dbg_macro \
        -F clippy::exit \
        -F clippy::await_holding_lock \
        -F clippy::await_holding_refcell_ref \
        -F clippy::let_underscore_must_use \
        -F clippy::mem_forget
    cargo clippy --workspace --tests --all-features -- -D warnings

# Run all workspace tests
test:
    cargo test --workspace --all-features --locked

# Measure line coverage via cargo-llvm-cov
cov:
    cargo llvm-cov --workspace --all-features --locked --summary-only

# Run mutation testing to measure test effectiveness
mutants:
    cargo mutants --workspace --all-features

# Check dependency advisories, licenses, bans, and sources
deny:
    cargo deny check

# Check for unused Cargo dependencies
unused-deps:
    cargo machete

# Run local Semgrep security and policy rules (no cloud upload, nosemgrep disabled)
semgrep:
    semgrep scan --config .semgrep/rules --disable-nosem --error --metrics=off .

# Run Semgrep unit tests for custom rules
semgrep-test:
    semgrep --test --config .semgrep/rules .semgrep/tests

# Scan repository for leaked secrets
secrets:
    gitleaks git --redact --config .gitleaks.toml --no-banner .

# Auto-fix formatting and applicable Clippy suggestions
fix:
    cargo fmt --all
    cargo clippy --workspace --all-targets --all-features --fix --allow-dirty --allow-staged

# Verify required rust-kit guardrail files and Cargo lint declarations
guardrails:
    ./scripts/verify-guardrails.sh

# Sync managed guardrails (rules/, .semgrep/, configs, hooks, justfile) to another repo
sync-rules target:
    ./scripts/sync-rules.sh "{{target}}"

# Check whether another repo's guardrails have drifted from rust-kit
sync-rules-check target:
    ./scripts/sync-rules.sh --check "{{target}}"

# Run the full canonical verification gate (same standard as CI)
check: guardrails fmt-check lint test deny semgrep semgrep-test secrets

# Fast local Rust-only check (does not require external CLIs)
check-rust: guardrails fmt-check lint test

# Verify everything, then build workspace (debug)
build: check
    cargo build --workspace

# Verify everything, then build workspace (release)
release: check
    cargo build --workspace --release

# Enable repository-managed Git hooks (.githooks/)
install-hooks:
    git config core.hooksPath .githooks
    @echo "Git hooks enabled (core.hooksPath = .githooks)"

# Remove build artifacts
clean:
    cargo clean
