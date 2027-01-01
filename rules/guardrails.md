# Guardrails & Sync Policy

> `kit-version: 0.8.1`

이 디렉터리(`rules/`)는 `rust-kit`에서 관리하는 **공통 정책 문서**를 담습니다.
새 프로젝트나 기존 소비자 프로젝트는 `scripts/sync-rules.sh`를 실행해 이 디렉터리와 `.semgrep/`을 포함한 가드레일 세트 전체를 동기화할 수 있습니다.

## 관리 대상 가드레일 파일

- **강제 관리 파일 (항상 최신 동기화)**: `.rust-kit-version`, `rust-toolchain.toml`, `rustfmt.toml`, `docs/rules.md`, `scripts/verify-guardrails.sh`
- **커스터마이즈 허용 파일 (기존 파일이 있으면 덮어쓰지 않고 `.rust-kit-new` 생성, `--force` 시 덮어쓰기)**: `clippy.toml`, `justfile`, `deny.toml`, `.gitleaks.toml`, `.semgrepignore`, `.github/pull_request_template.md`, `.github/zizmor.yml`
- **디렉터리 (파일 단위 동기화, 소비자 추가 `local-*` 규칙 보존)**: `.githooks/`, `.semgrep/`, `rules/`

> `Cargo.toml`의 `[workspace.lints]`와 프로젝트별 `AGENTS.md`는 소비자 프로젝트 고유 내용을 덮어쓰지 않도록 자동 덮어쓰기 대신 `scripts/verify-guardrails.sh`(실제 workspace 멤버의 `[lints] workspace = true` 검증 포함)로 강제합니다.
>
> `axum` / `tokio`는 `rust-kit` 스타터 크레이트와 소비자 라우터가 함께 사용하므로 `deny.toml [bans]`에서 차단하지 않고, **우회 진입점**(`#[tokio::main]`, `axum::serve`, `reqwest::Client::new()`, 라이브러리 내부 `std::env::var`)을 Semgrep으로 차단합니다.

## 신규 규칙이 `rules/`나 `.semgrep/`에 추가되었을 때

1. `rust-kit`에서 PR을 `main`에 머지합니다. (별도 태그/CHANGELOG 관리 없음 — 이력 확인은 git/PR 기준)
2. 소비자 프로젝트에서 동기화:
   ```bash
   /path/to/rust-kit/scripts/sync-rules.sh .
   just check
   ```
3. CI에서 중앙 워크플로를 쓰고 있다면 `main`을 그대로 참조합니다:
   ```yaml
   uses: rlaxowns7916/rust-kit/.github/workflows/reusable-ci.yml@main
   ```
4. 누락 방지는 `scripts/verify-guardrails.sh` (`just guardrails` / CI `guardrails` step)가 담당합니다.
