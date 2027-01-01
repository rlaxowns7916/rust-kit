# Semgrep rule test fixture for `.semgrep/rules/dockerfile-security.yml`.
# Excluded from normal scans via `.semgrepignore`.

# ruleid: dockerfile-avoid-latest-tag
FROM rust:latest AS builder

# ok: dockerfile-avoid-latest-tag
FROM rust:1.88-slim AS builder-pinned

# ruleid: dockerfile-avoid-root-user
USER root

# ruleid: dockerfile-avoid-root-user
USER 0

# ok: dockerfile-avoid-root-user
USER appuser
