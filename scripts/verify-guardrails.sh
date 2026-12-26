#!/usr/bin/env bash
set -euo pipefail

# Verify that required rust-kit guardrail files and Cargo lint declarations
# are present and intact in the current repository.

failures=0

check_file() {
    local path="$1"
    if [[ ! -f "$path" ]]; then
        echo "[guardrails] MISSING file: $path" >&2
        failures=$((failures + 1))
    fi
}

check_exec() {
    local path="$1"
    if [[ ! -x "$path" ]]; then
        echo "[guardrails] NOT executable: $path" >&2
        failures=$((failures + 1))
    fi
}

check_dir_nonempty() {
    local path="$1"
    if [[ ! -d "$path" ]]; then
        echo "[guardrails] MISSING directory: $path" >&2
        failures=$((failures + 1))
    elif [[ -z "$(ls -A "$path" 2>/dev/null)" ]]; then
        echo "[guardrails] EMPTY directory: $path" >&2
        failures=$((failures + 1))
    fi
}

REQUIRED_FILES=(
    ".rust-kit-version"
    "rust-toolchain.toml"
    "rustfmt.toml"
    "clippy.toml"
    "deny.toml"
    ".gitleaks.toml"
    ".semgrepignore"
    "justfile"
    "AGENTS.md"
    "docs/rules.md"
    "scripts/verify-guardrails.sh"
)

for f in "${REQUIRED_FILES[@]}"; do
    check_file "$f"
done

check_file ".githooks/pre-commit"
check_exec ".githooks/pre-commit"
check_file ".githooks/pre-push"
check_exec ".githooks/pre-push"

check_dir_nonempty ".semgrep/rules"
check_dir_nonempty "rules"

if [[ -f "Cargo.toml" ]]; then
    if ! grep -q '^\[workspace\.lints\.rust\]' Cargo.toml; then
        echo "[guardrails] MISSING [workspace.lints.rust] in Cargo.toml" >&2
        failures=$((failures + 1))
    fi
    if ! grep -q '^\[workspace\.lints\.clippy\]' Cargo.toml; then
        echo "[guardrails] MISSING [workspace.lints.clippy] in Cargo.toml" >&2
        failures=$((failures + 1))
    fi
    if ! grep -q 'unsafe_code[[:space:]]*=[[:space:]]*"forbid"' Cargo.toml; then
        echo "[guardrails] Cargo.toml must keep unsafe_code = \"forbid\"" >&2
        failures=$((failures + 1))
    fi
else
    echo "[guardrails] MISSING Cargo.toml" >&2
    failures=$((failures + 1))
fi

if [[ "$failures" -gt 0 ]]; then
    echo "[guardrails] FAILED with $failures issue(s)." >&2
    exit 1
fi

echo "[guardrails] OK (rust-kit version: $(cat .rust-kit-version))"
