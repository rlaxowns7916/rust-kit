# rust-kit

개인/내부용 private **모듈형 Rust Starter Kit** 저장소입니다.
Spring의 starter 구조처럼 공통 **규칙·보안·CI 표준**과 재사용 가능한 **공용 크레이트**를 한 곳에 모아두고, 새 프로젝트를 시작할 때 필요한 모듈만 골라 사용합니다.

## 포함된 크레이트 (`crates/`)

| 크레이트 | 용도 | 주요 의존성 |
| :--- | :--- | :--- |
| **`runtime`** | no-panic `tokio` 멀티스레드 런타임 빌더 (`#[tokio::main]` 미사용) + graceful shutdown (`Ctrl+C`, Unix `SIGTERM`) | `tokio` (최소 feature) |
| **`telemetry`** | OpenTelemetry (`W3C TraceContextPropagator`) + `tracing` 구조화 로깅 (`RUST_LOG`, `Pretty`/`Json`, `current_trace_id()`, 선택 `otlp` feature) | `opentelemetry`, `opentelemetry_sdk`, `tracing-opentelemetry`, `tracing-subscriber`, (`opentelemetry-otlp`) |
| **`http-client`** | `rustls` 기반, 0이 아닌 timeout 필수 `reqwest::Client` 빌더 + 아웃바운드 `traceparent`/`tracestate` 주입 | `reqwest`, `opentelemetry`, `tracing-opentelemetry` |
| **`web`** | `axum` 서버 스타터 (`/healthz`, 인바운드 `traceparent`/`tracestate` 추출, HTTP tracing, request timeout, graceful shutdown) | `axum`, `tower-http`, `opentelemetry`, `tracing-opentelemetry`, `runtime`, `tokio` |

## 포함된 표준 규칙·도구

- **Toolchain 고정**: `rust-toolchain.toml` (`stable`, `rustfmt`, `clippy`)
- **포매팅**: `cargo fmt` (`rustfmt.toml`)
- **정적 분석 / no-panic**: `Clippy` (`Cargo.toml [workspace.lints]`, `clippy.toml`)
- **커스텀 보안 / 정책**: `Semgrep CE` (`.semgrep/rules/`, `.semgrep/tests/`, `.semgrepignore`)
- **공급망 보안**: `cargo-deny` (`deny.toml`, v2)
- **시크릿 탐지**: `gitleaks` (`.gitleaks.toml`)
- **통합 실행 / 훅 / CI**: `justfile`, `.githooks/`, `.github/workflows/ci.yml`
- **에이전트 / 팀 규칙**: `AGENTS.md`, `docs/rules.md`

## 새 프로젝트에서 필요한 것만 가져다 쓰기

### 1. 규칙·CI 파일 선택 복사
프로젝트 성격에 맞게 아래 파일들을 새 저장소로 복사합니다:
`rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`, `deny.toml`, `.gitleaks.toml`, `.semgrepignore`, `.semgrep/`, `justfile`, `.githooks/`, `.github/workflows/ci.yml`, `AGENTS.md`

### 2. 필요한 크레이트만 의존성 추가
예시 (WebApp):

```toml
[dependencies]
runtime = { git = "https://github.com/rlaxowns7916/rust-kit", tag = "v0.1.0" }
telemetry = { git = "https://github.com/rlaxowns7916/rust-kit", tag = "v0.1.0" }
web = { git = "https://github.com/rlaxowns7916/rust-kit", tag = "v0.1.0" }
```

> private Git 의존성을 사용할 때는 소비자 저장소의 `deny.toml` `[sources].allow-git`에 `https://github.com/rlaxowns7916/rust-kit`을 추가하고, CI에서 private repo 접근 토큰/Deploy Key를 설정하세요.

## 로컬 검증

```bash
just setup          # 외부 CLI 설치 여부 확인
just check          # 전체 검증 (fmt + clippy + test + deny + semgrep + semgrep-test + secrets)
just check-rust     # Rust 기본 도구만 검증 (fmt + clippy + test)
just build          # 전체 검증 통과 후 debug 빌드
just release        # 전체 검증 통과 후 release 빌드
just fix            # 포맷 및 자동 수정 가능한 Clippy 항목 적용
just install-hooks  # .githooks/ (pre-commit / pre-push) 활성화
```

> `.githooks/` 훅은 로컬에 미설치된 외부 CLI(`cargo-deny`, `semgrep`, `gitleaks`)를 경고 후 건너뛰며, 최종 강제는 GitHub Actions CI(`.github/workflows/ci.yml`)의 모든 job 통과 후 `build` job으로 수행합니다.
