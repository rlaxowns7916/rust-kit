# Rust Private Template

개인/내부용 private Rust 템플릿 저장소입니다. 새 Rust 프로젝트 시작 시 GitHub **Use this template**으로 복제해 사용합니다.

## 포함된 표준 구성

- **Toolchain 고정**: `rust-toolchain.toml` (`stable`, `rustfmt`, `clippy`)
- **포매팅**: `cargo fmt` (`rustfmt.toml`)
- **정적 분석/안전성**: `Clippy` (`Cargo.toml [workspace.lints]`, `clippy.toml`)
- **커스텀 보안/정책**: `Semgrep CE` (`.semgrep/rules/`, `.semgrep/tests/`, `.semgrepignore`)
- **공급망 보안**: `cargo-deny` (`deny.toml`, v2)
- **시크릿 탐지**: `gitleaks` (`.gitleaks.toml`)
- **통합 실행 / CI**: `justfile` + `.github/workflows/ci.yml`
- **에이전트/팀 규칙**: `AGENTS.md`, `docs/rules.md`
- **최소 워크스페이스 골격**: `crates/core` (도메인 라이브러리), `crates/app` (CLI 엔트리포인트)

## 빠른 시작

### 1. 로컬 도구 확인/설치

필수(Rust 기본 포함): `rustc`, `cargo`, `rustfmt`, `clippy`
권장 외부 CLI:

```bash
brew install just cargo-deny semgrep gitleaks
# 또는 cargo-deny는: cargo install --locked cargo-deny
```

설치 상태 확인:

```bash
just setup
```

### 2. 검증 명령

```bash
just check          # 전체 검증 게이트 (fmt + clippy + test + deny + semgrep + semgrep-test + secrets)
just check-rust     # Rust 기본 도구만 검증 (fmt + clippy + test)
just build          # 전체 검증 통과 후 debug 빌드
just release        # 전체 검증 통과 후 release 빌드
just fix            # 포맷 및 자동 수정 가능한 Clippy 항목 적용
just install-hooks  # .githooks/ (pre-commit / pre-push) 활성화
```

> `.githooks/` 훅은 로컬에 미설치된 외부 CLI(`cargo-deny`, `semgrep`, `gitleaks`)를 경고 후 건너뛰며, 최종 강제는 GitHub Actions CI(`.github/workflows/ci.yml`)의 모든 job 통과 후 `build` job으로 수행합니다.

## 새 프로젝트 생성 후 체크리스트

1. `Cargo.toml`, `crates/core/Cargo.toml`, `crates/app/Cargo.toml`의 패키지명(`template-core`, `template-app`) 변경
2. `crates/core/src/lib.rs`, `crates/app/src/main.rs`의 샘플 코드를 실제 프로젝트 코드로 교체
3. 필요 시 `deny.toml`의 라이선스·금지 크레이트 정책 및 `docs/rules.md` 프로젝트 특화 규칙 보강
4. `just check` 통과 확인 및 GitHub CI 활성화
