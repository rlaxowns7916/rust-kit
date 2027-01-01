#!/usr/bin/env bash
set -euo pipefail

# Sync (or verify drift of) managed rust-kit guardrails into a target Rust repo.
#
# Preserves consumer-added local rules (e.g., `.semgrep/rules/local-*.yml`) and
# skips overwriting customizable policy files (`deny.toml`, `.gitleaks.toml`,
# `.semgrepignore`) unless `--force` is passed (writes `<file>.rust-kit-new`).
#
# Usage:
#   ./scripts/sync-rules.sh <target-repo-dir>
#   ./scripts/sync-rules.sh --force <target-repo-dir>
#   ./scripts/sync-rules.sh --check <target-repo-dir>

CHECK_ONLY=0
FORCE=0
if [[ $# -eq 2 && "$1" == "--check" ]]; then
    CHECK_ONLY=1
    TARGET_ARG="$2"
elif [[ $# -eq 2 && "$1" == "--force" ]]; then
    FORCE=1
    TARGET_ARG="$2"
elif [[ $# -eq 1 && "$1" != "--check" && "$1" != "--force" ]]; then
    TARGET_ARG="$1"
else
    echo "Usage: $0 [--check|--force] <target-repo-dir>" >&2
    exit 1
fi

KIT_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET_DIR="$(cd "$TARGET_ARG" && pwd)"

if [[ "$KIT_ROOT" == "$TARGET_DIR" ]]; then
    echo "Error: target directory must be different from rust-kit source ($KIT_ROOT)." >&2
    exit 1
fi

MANAGED_FILES=(
    ".rust-kit-version"
    "rust-toolchain.toml"
    "rustfmt.toml"
    "docs/rules.md"
    "scripts/verify-guardrails.sh"
)

CUSTOMIZABLE_FILES=(
    "clippy.toml"
    "justfile"
    "deny.toml"
    ".gitleaks.toml"
    ".semgrepignore"
    ".github/pull_request_template.md"
    ".github/zizmor.yml"
)

MANAGED_DIRS=(
    ".githooks"
    ".semgrep"
    "rules"
)

if [[ "$CHECK_ONLY" -eq 1 ]]; then
    drifted=0
    for rel in "${MANAGED_FILES[@]}"; do
        if [[ ! -f "$TARGET_DIR/$rel" ]]; then
            echo "[sync-rules --check] MISSING: $rel" >&2
            drifted=$((drifted + 1))
        elif ! cmp -s "$KIT_ROOT/$rel" "$TARGET_DIR/$rel"; then
            echo "[sync-rules --check] DRIFTED: $rel" >&2
            drifted=$((drifted + 1))
        fi
    done

    for rel in "${CUSTOMIZABLE_FILES[@]}"; do
        if [[ ! -f "$TARGET_DIR/$rel" ]]; then
            echo "[sync-rules --check] MISSING: $rel" >&2
            drifted=$((drifted + 1))
        elif ! cmp -s "$KIT_ROOT/$rel" "$TARGET_DIR/$rel"; then
            echo "[sync-rules --check] NOTE (customized): $rel differs from rust-kit template" >&2
        fi
    done

    # Check only files shipped by rust-kit so consumer-added local rules pass cleanly.
    for dir in "${MANAGED_DIRS[@]}"; do
        if [[ ! -d "$TARGET_DIR/$dir" ]]; then
            echo "[sync-rules --check] MISSING dir: $dir" >&2
            drifted=$((drifted + 1))
            continue
        fi
        while IFS= read -r -d '' src_file; do
            rel="${src_file#"$KIT_ROOT/"}"
            if [[ ! -f "$TARGET_DIR/$rel" ]]; then
                echo "[sync-rules --check] MISSING: $rel" >&2
                drifted=$((drifted + 1))
            elif ! cmp -s "$src_file" "$TARGET_DIR/$rel"; then
                echo "[sync-rules --check] DRIFTED: $rel" >&2
                drifted=$((drifted + 1))
            fi
        done < <(find "$KIT_ROOT/$dir" -type f -print0 | sort -z)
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

for rel in "${MANAGED_FILES[@]}"; do
    mkdir -p "$TARGET_DIR/$(dirname "$rel")"
    cp -f "$KIT_ROOT/$rel" "$TARGET_DIR/$rel"
done

for rel in "${CUSTOMIZABLE_FILES[@]}"; do
    mkdir -p "$TARGET_DIR/$(dirname "$rel")"
    if [[ ! -f "$TARGET_DIR/$rel" || "$FORCE" -eq 1 ]]; then
        cp -f "$KIT_ROOT/$rel" "$TARGET_DIR/$rel"
    elif ! cmp -s "$KIT_ROOT/$rel" "$TARGET_DIR/$rel"; then
        cp -f "$KIT_ROOT/$rel" "$TARGET_DIR/$rel.rust-kit-new"
        echo "NOTE: Preserved existing $rel (wrote $rel.rust-kit-new for manual merge; use --force to overwrite)." >&2
    fi
done

# Copy managed directory contents file-by-file without deleting consumer-added files.
for dir in "${MANAGED_DIRS[@]}"; do
    while IFS= read -r -d '' src_file; do
        rel="${src_file#"$KIT_ROOT/"}"
        mkdir -p "$TARGET_DIR/$(dirname "$rel")"
        cp -f "$src_file" "$TARGET_DIR/$rel"
    done < <(find "$KIT_ROOT/$dir" -type f -print0 | sort -z)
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
