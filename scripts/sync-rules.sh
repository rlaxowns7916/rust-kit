#!/usr/bin/env bash
set -euo pipefail

# Sync (or verify drift of) managed rust-kit guardrails into a target Rust repo.
#
# Usage:
#   ./scripts/sync-rules.sh <target-repo-dir>
#   ./scripts/sync-rules.sh --check <target-repo-dir>

CHECK_ONLY=0
if [[ $# -eq 2 && "$1" == "--check" ]]; then
    CHECK_ONLY=1
    TARGET_ARG="$2"
elif [[ $# -eq 1 && "$1" != "--check" ]]; then
    TARGET_ARG="$1"
else
    echo "Usage: $0 [--check] <target-repo-dir>" >&2
    exit 1
fi

KIT_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET_DIR="$(cd "$TARGET_ARG" && pwd)"

if [[ "$KIT_ROOT" == "$TARGET_DIR" ]]; then
    echo "Error: target directory must be different from rust-kit source ($KIT_ROOT)." >&2
    exit 1
fi

COPY_FILES=(
    ".rust-kit-version"
    "rust-toolchain.toml"
    "rustfmt.toml"
    "clippy.toml"
    "deny.toml"
    ".gitleaks.toml"
    ".semgrepignore"
    "justfile"
    "docs/rules.md"
    "scripts/verify-guardrails.sh"
)

COPY_DIRS=(
    ".githooks"
    ".semgrep"
    "rules"
)

if [[ "$CHECK_ONLY" -eq 1 ]]; then
    drifted=0
    for rel in "${COPY_FILES[@]}"; do
        if [[ ! -f "$TARGET_DIR/$rel" ]]; then
            echo "[sync-rules --check] MISSING: $rel" >&2
            drifted=$((drifted + 1))
        elif ! cmp -s "$KIT_ROOT/$rel" "$TARGET_DIR/$rel"; then
            echo "[sync-rules --check] DRIFTED: $rel" >&2
            drifted=$((drifted + 1))
        fi
    done
    for rel in "${COPY_DIRS[@]}"; do
        if [[ ! -d "$TARGET_DIR/$rel" ]]; then
            echo "[sync-rules --check] MISSING dir: $rel" >&2
            drifted=$((drifted + 1))
        elif ! diff -rq "$KIT_ROOT/$rel" "$TARGET_DIR/$rel" >/dev/null 2>&1; then
            echo "[sync-rules --check] DRIFTED dir: $rel" >&2
            diff -rq "$KIT_ROOT/$rel" "$TARGET_DIR/$rel" >&2 || true
            drifted=$((drifted + 1))
        fi
    done

    if [[ "$drifted" -gt 0 ]]; then
        echo "[sync-rules --check] FAILED with $drifted drifted/missing entry(ies)." >&2
        exit 1
    fi

    echo "[sync-rules --check] OK (in sync with rust-kit $(cat "$KIT_ROOT/.rust-kit-version"))"
    exit 0
fi

echo "Syncing rust-kit guardrails ($(cat "$KIT_ROOT/.rust-kit-version"))"
echo "  source: $KIT_ROOT"
echo "  target: $TARGET_DIR"

for rel in "${COPY_FILES[@]}"; do
    mkdir -p "$TARGET_DIR/$(dirname "$rel")"
    cp -f "$KIT_ROOT/$rel" "$TARGET_DIR/$rel"
done

for rel in "${COPY_DIRS[@]}"; do
    rm -rf "${TARGET_DIR:?}/$rel"
    mkdir -p "$TARGET_DIR/$(dirname "$rel")"
    cp -R "$KIT_ROOT/$rel" "$TARGET_DIR/$rel"
done

chmod +x "$TARGET_DIR/.githooks/pre-commit" "$TARGET_DIR/.githooks/pre-push" "$TARGET_DIR/scripts/verify-guardrails.sh"

echo "Synced guardrail files successfully."

if [[ ! -f "$TARGET_DIR/AGENTS.md" ]]; then
    echo "NOTE: $TARGET_DIR/AGENTS.md is missing. Copy or adapt $KIT_ROOT/AGENTS.md." >&2
fi

if [[ ! -f "$TARGET_DIR/Cargo.toml" ]] || ! grep -q '^\[workspace\.lints\.clippy\]' "$TARGET_DIR/Cargo.toml"; then
    echo "NOTE: Ensure $TARGET_DIR/Cargo.toml defines [workspace.lints.rust] and [workspace.lints.clippy] from $KIT_ROOT/Cargo.toml." >&2
fi

echo "Next steps:"
echo "  1. cd $TARGET_DIR && just install-hooks"
echo "  2. Run: ./scripts/verify-guardrails.sh && just check"
