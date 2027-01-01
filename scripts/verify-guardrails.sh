#!/usr/bin/env bash
set -euo pipefail

# Verify that required rust-kit guardrail files, Cargo lint declarations, and
# zero-review enforcement flags are present and intact.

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

check_contains() {
    local path="$1"
    local pattern="$2"
    local description="$3"
    if [[ -f "$path" ]] && ! grep -qE -- "$pattern" "$path"; then
        echo "[guardrails] MISSING requirement in $path: $description" >&2
        failures=$((failures + 1))
    fi
}

REQUIRED_FILES=(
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

# Deep integrity checks on Cargo.toml [workspace.lints]
if [[ -f "Cargo.toml" ]]; then
    check_contains "Cargo.toml" '^\[workspace\.lints\.rust\]' "[workspace.lints.rust]"
    check_contains "Cargo.toml" '^\[workspace\.lints\.clippy\]' "[workspace.lints.clippy]"
    check_contains "Cargo.toml" 'unsafe_code[[:space:]]*=[[:space:]]*"forbid"' 'unsafe_code = "forbid"'
    check_contains "Cargo.toml" 'disallowed_methods[[:space:]]*=[[:space:]]*"deny"' 'disallowed_methods = "deny"'
    check_contains "Cargo.toml" 'disallowed_macros[[:space:]]*=[[:space:]]*"deny"' 'disallowed_macros = "deny"'
    check_contains "Cargo.toml" 'disallowed_types[[:space:]]*=[[:space:]]*"deny"' 'disallowed_types = "deny"'
    check_contains "Cargo.toml" 'unwrap_used[[:space:]]*=[[:space:]]*"deny"' 'unwrap_used = "deny"'
    check_contains "Cargo.toml" 'expect_used[[:space:]]*=[[:space:]]*"deny"' 'expect_used = "deny"'
else
    echo "[guardrails] MISSING Cargo.toml" >&2
    failures=$((failures + 1))
fi

# Ensure clippy.toml keeps mandatory no-panic disallow lists (even when customized).
if [[ -f "clippy.toml" ]]; then
    check_contains "clippy.toml" '^disallowed-methods[[:space:]]*=' 'clippy.toml disallowed-methods list'
    check_contains "clippy.toml" '^disallowed-types[[:space:]]*=' 'clippy.toml disallowed-types list'
    check_contains "clippy.toml" '^disallowed-macros[[:space:]]*=' 'clippy.toml disallowed-macros list'
fi

# Deep integrity checks on zero-review enforcement flags
check_contains "justfile" '--disable-nosem' 'Semgrep --disable-nosem flag'
check_contains "justfile" '-F clippy::disallowed_methods' 'Clippy -F disallowed_methods gate'
check_contains "justfile" '-F clippy::disallowed_macros' 'Clippy -F disallowed_macros gate'
check_contains "justfile" '-F clippy::disallowed_types' 'Clippy -F disallowed_types gate'

for wf in ".github/workflows/ci.yml" ".github/workflows/reusable-ci.yml"; do
    if [[ -f "$wf" ]]; then
        if [[ "$wf" == ".github/workflows/ci.yml" ]] && grep -qE '^[[:space:]]*uses:[[:space:]]*rlaxowns7916/rust-kit/\.github/workflows/reusable-ci\.yml@main[[:space:]]*$' "$wf"; then
            continue
        fi
        check_contains "$wf" '--disable-nosem' 'Semgrep --disable-nosem flag'
        check_contains "$wf" '-F clippy::disallowed_methods' 'Clippy -F disallowed_methods gate'
        check_contains "$wf" '-F clippy::disallowed_macros' 'Clippy -F disallowed_macros gate'
        check_contains "$wf" '-F clippy::disallowed_types' 'Clippy -F disallowed_types gate'
    fi
done

# Verify every real Cargo workspace member inherits `[lints] workspace = true`
# and no profile sets `panic = "abort"` (which disables Tokio task panic isolation).
if [[ -f "Cargo.toml" ]] && command -v cargo >/dev/null 2>&1 && command -v python3 >/dev/null 2>&1; then
    if ! python3 - <<'PY'
import json
import os
import subprocess
import sys
import tomllib

raw = subprocess.check_output(
    ["cargo", "metadata", "--no-deps", "--format-version", "1"],
    text=True,
)
metadata = json.loads(raw)
workspace_members = set(metadata.get("workspace_members", []))
root_manifest = os.path.join(metadata.get("workspace_root", "."), "Cargo.toml")
missing = []
abort_profiles = []

def check_profiles(manifest_path, data):
    profiles = data.get("profile")
    if not isinstance(profiles, dict):
        return
    for name, cfg in profiles.items():
        if isinstance(cfg, dict) and cfg.get("panic") == "abort":
            abort_profiles.append(f"[profile.{name}] panic = \"abort\" ({manifest_path})")

with open(root_manifest, "rb") as fh:
    check_profiles(root_manifest, tomllib.load(fh))

for pkg in metadata.get("packages", []):
    if pkg.get("id") not in workspace_members:
        continue
    manifest = pkg["manifest_path"]
    with open(manifest, "rb") as fh:
        data = tomllib.load(fh)
    lints = data.get("lints")
    if not (isinstance(lints, dict) and lints.get("workspace") is True):
        missing.append(f"{pkg['name']} ({manifest})")
    if os.path.abspath(manifest) != os.path.abspath(root_manifest):
        check_profiles(manifest, data)

failed = False
if missing:
    for item in missing:
        print(f"[guardrails] MISSING `[lints] workspace = true` in {item}", file=sys.stderr)
    failed = True
if abort_profiles:
    for item in abort_profiles:
        print(
            f"[guardrails] FORBIDDEN {item}: keep unwind mode so runtime::spawn_isolated works",
            file=sys.stderr,
        )
    failed = True
if failed:
    sys.exit(1)
PY
    then
        failures=$((failures + 1))
    fi
fi

# Require semgrep CLI locally so Semgrep rules/tests are always verified before push.
# In CI (GitHub Actions), the dedicated `Semgrep Rules` container job enforces Semgrep.
if [[ "${CI:-}" != "true" && "${GITHUB_ACTIONS:-}" != "true" ]]; then
    if ! command -v semgrep >/dev/null 2>&1; then
        echo "[guardrails] MISSING required CLI: semgrep (install with: brew install semgrep or pipx install semgrep)" >&2
        failures=$((failures + 1))
    fi
fi

if [[ "$failures" -gt 0 ]]; then
    echo "[guardrails] FAILED with $failures issue(s)." >&2
    exit 1
fi

echo "[guardrails] OK"
