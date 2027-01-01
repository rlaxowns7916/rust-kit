# Adopted Pragmatic Rust Guidelines

> `kit-version: 0.7.0`

`rust-kit`은 [Microsoft Pragmatic Rust Guidelines (`microsoft/rust-guidelines`)](https://github.com/microsoft/rust-guidelines) 중 WebApp·네트워크 서비스·에이전트 도구·공용 라이브러리 품질에 직결되는 **Tier 1 항목**을 선별 차용합니다.
충돌하는 항목에서는 **`rust-kit`의 zero-review / no-panic 기준이 항상 우선**합니다.

## 1. 차용 항목 (Tier 1 — 적용)

### 검증·위생·문서 (`Universal` / `Project`)

| ID | 원칙 | `rust-kit` 적용 방식 |
| :--- | :--- | :--- |
| **`M-STATIC-VERIFICATION`** | 정적 검증(컴파일러·린트·보안 스캔)으로 결함 조기 차단 | `just check` + CI 4개 job |
| **`M-LINT-OVERRIDE-EXPECT`** | `#[allow]` 대신 `#[expect(..., reason = "...")]` 사용 | Semgrep `rust-prefer-expect-over-allow` (`ERROR`) + 프로덕션 Clippy `-F` |
| **`M-PUBLIC-DEBUG`** | 공개 타입은 `Debug` 구현 (비밀값·토큰 포함 타입은 커스텀 `Debug`로 마스킹) | `missing_debug_implementations = "warn"` + 시크릿 마스킹 |
| **`M-LOG-STRUCTURED`** | 로그 매크로 내부 `format!()` 대신 `tracing` 구조화 필드(`key = %val`) 사용 | `telemetry` 크레이트 (`tracing`) |
| **`M-LOG-NOT-PRINT`** | 프로덕션 라이브러리/서비스는 `println!`/`eprintln!` 대신 텔레메트리 사용 | `clippy::print_stdout` / `print_stderr = "deny"` |
| **`M-DOCUMENTED-MAGIC`** | 매직 넘버/타임아웃/임계값 상수는 이름·주석으로 근거 명시 | 예: `DEFAULT_TIMEOUT`, `DEFAULT_CONNECT_TIMEOUT` |
| **`M-SMALLER-CRATES`** | 책임이 커지면 크레이트 분리. **레이어 의존은 실제 참조가 생길 때 근거와 함께 최소 허용** (미리 열지 않음) | `runtime`, `telemetry`, `http-client`, `web`, `db` (`Cargo.toml` 그래프로 컴파일 타임 강제) |
| **`M-CARGO-WORKSPACE`** / **`M-CRATES-FLAT-FOLDER`** | 공통 설정·버전은 루트 `Cargo.toml` 워크스페이스에서 관리하고 크레이트는 `crates/` 아래 평탄 배치 | 루트 `Cargo.toml` + `crates/*` |
| **`M-LATEST-EDITION`** / **`M-MSRV`** | 신규 크레이트는 최신 edition(`2024`) 사용, MSRV(`1.94`)는 보수적으로 상향 | `[workspace.package]` |

### 에러 처리 (`Errors` / `Panic`)

| ID | 원칙 | `rust-kit` 적용 방식 |
| :--- | :--- | :--- |
| **`M-ERRORS-CANONICAL-STRUCTS`** | 라이브러리 크레이트는 명확한 타입드 에러(`impl std::error::Error`) 제공 | [`rules/error-handling.md`](error-handling.md) |
| **`M-FROM-ERROR`** | 반복되는 `.map_err(...)` 대신 `From` 변환 구현 검토 | [`rules/error-handling.md`](error-handling.md) |
| **`M-APP-ERROR`** | 애플리케이션 바이너리 크레이트에서는 `anyhow` 등 앱 레벨 에러 크레이트 허용 (라이브러리 제외) | [`rules/error-handling.md`](error-handling.md) |
| **`M-PANIC-IS-STOP`** | 패닉은 복구 불가 중단 상태로 취급하고 예상 가능한 실패는 `Result`로 처리 | [`rules/error-handling.md`](error-handling.md) |
| **`M-PANIC-CONTINUATION`** | 임의의 패닉 후 재개(`catch_unwind`) 금지 | `clippy.toml` `-F` 차단 + `runtime::spawn_isolated` |

### 타입·API·빌더 (`Libraries`)

| ID | 원칙 | `rust-kit` 적용 방식 |
| :--- | :--- | :--- |
| **`M-STRONG-TYPES`** / **`M-STRONG-TYPES-GUARD`** | 원시 타입(`String`/`u64`) 남발 대신 newtype과 생성자 검증으로 불변성 보장 | 도메인 타입 설계 기준 |
| **`M-INIT-BUILDER`** / **`M-BUILD-RESULT`** | 복잡한 설정·클라이언트는 빌더 패턴을 쓰고 최종 `.build()`에서 `Result`로 검증 | `http-client::build_client`, `web::base_router` |
| **`M-DONT-LEAK-TYPES`** | 내부/외부 의존성 타입을 불필요하게 공개 API에 노출하지 않음 | 공용 크레이트 경계 기준 |
| **`M-NO-GLOB-REEXPORTS`** / **`M-NO-PRELUDE`** | glob re-export(`pub use foo::*`) 및 커스텀 prelude 지양 | 공개 API 위생 기준 (`wildcard_imports = "warn"`) |
| **`M-AVOID-STATICS`** | 숨은 전역 가변 상태 회피 (설정·의존성은 명시 전달) | `rust-no-env-mutation` + DI 우선 |
| **`M-FEATURES-ADDITIVE`** | Cargo feature는 additive하게 유지 (feature 추가가 기존 동작을 깨뜨리지 않음) | 예: `telemetry`의 선택 `otlp` feature |

### 비동기·서비스·테스트 (`Async` / `Resilience`)

| ID | 원칙 | `rust-kit` 적용 방식 |
| :--- | :--- | :--- |
| **`M-ASYNC-FN`** | 특별한 이유가 없으면 `fn -> impl Future` 대신 `async fn` 사용 | [`rules/async.md`](async.md) |
| **`M-ASYNC-STACK-SIZE`** | 핫 패스 비동기 함수의 future/스택 크기 최소화 | [`rules/async.md`](async.md) |
| **`M-YIELD-POINTS`** | 장시간 실행되는 비동기 루프에 yield 지점을 두어 워커 기아(starvation) 방지 | [`rules/async.md`](async.md) |
| **`M-TYPES-SEND`** | 비동기 서비스/에러/공유 타입은 `Send`(+ 필요 시 `Sync + 'static`) 유지 | Tokio `spawn` 호환성 |
| **`M-SERVICES-CLONE`** | 서비스/클라이언트는 `Arc<Inner>` 등 저렴한 `Clone` 구현 | `axum::State` 주입 등 |
| **`M-MOCKABLE-SYSCALLS`** | I/O·시계·외부 호출은 경계를 분리해 실제 네트워크 없이 테스트 가능하게 유지 | 테스트 가능성 기준 |
| **`M-INTEGRATION-TESTS`** / **`M-TEST-UTIL`** | 통합 테스트는 `tests/` 아래 배치, 테스트 유틸은 feature-gate 처리 | 테스트 구조 기준 |

## 2. 필요 시 참고 (Tier 2 — 선택 적용)

- **API 인자/문서**: `M-DI-HIERARCHY`(구체 타입 > 제네릭 > `dyn Trait`), `M-IMPL-ASREF`, `M-IMPL-RANGEBOUNDS`, `M-FIRST-DOC-SENTENCE`, `M-CANONICAL-DOCS`, `M-DOC-INLINE`
- **성능 튜닝 (프로파일링 후 적용)**: `M-HOTPATH`, `M-INITIAL-CAPACITY`, `M-MEM-REUSE`, `M-FAST-HASHER`, `M-BOX-DST`, `M-SHRINK-TO-FIT`, `M-MIMALLOC-APPS`, `M-TARGET-CPU`

## 3. `rust-kit` 오버라이드 및 제외 항목 (Tier 3)

| Microsoft 기본 지침 | `rust-kit` 정책 (우선) | 이유 |
| :--- | :--- | :--- |
| `M-UNSAFE` (문서화 후 제한적 허용) | **`unsafe_code = "forbid"`** | 사람 리뷰 0회 환경에서 안전성 경계를 컴파일 타임에 완전 고정 |
| `M-PANIC-ON-BUG` (버그는 panic 허용) | **프로덕션 `unwrap`/`expect`/`panic`/`assert*` `-F` 차단** | 에이전트가 버그/검증을 패닉으로 흘려보내지 못하고 `Result`/`Option`으로 명시 처리하도록 강제 |
| `M-PANIC-CONTINUATION` (최후의 수단으로 허용) | **애플리케이션 `catch_unwind`·`AssertUnwindSafe` `-F` 차단** | 외부 라이브러리 패닉 격리는 `runtime::spawn_isolated` / `spawn_blocking_isolated`(`JoinError::is_panic()`)로 단일화 |
| `M-MACRO-*`, `M-FFI-*`, `M-SYS-CRATES` | **기본 규칙에서 제외** | 일반 WebApp·네트워크·에이전트 도구 범위 밖 |

## 4. 애플리케이션 설정 원칙 (별도 `config` 크레이트 미제공)

- `config.get("key")` 같은 문자열 조회 대신 `serde::Deserialize` 기반 **강타입 구조체**로 한 번에 역직렬화합니다.
- 누락·파싱·범위 오류는 **`unwrap()` 없이 부팅 시점에 즉시 실패(Fail-Fast)** 합니다.
- 비밀번호·토큰·API 키·DB URL 등 비밀값은 **`secrecy::SecretString`** (또는 마스킹된 `Debug`)으로 감싸 로그/트레이스 노출을 차단합니다.
- 컨테이너 환경은 `envy`/`std::env::var`(+ 로컬 `dotenvy`)로 충분하며, 다중 프로필 파일 병합(`figment`/`config-rs`)이 2~3개 이상 서비스에서 반복될 때 공용 크레이트로 승격합니다.
- Semgrep `rust-no-direct-env-var` 규칙이 `std::env::var` 호출을 `src/main.rs`로만 제한하므로, `src/config.rs`에는 `Config::from_lookup(impl FnMut(&str) -> Result<Option<String>, E>)` 형태의 순수 파서를 두고 `src/main.rs`에서만 `std::env::var`의 `NotPresent`는 `Ok(None)`으로, `NotUnicode`는 `Err`로 구분해 전달합니다(Fail-Fast).
  - 이때 `src/main.rs`에서 수동 `match key { ... _ => Ok(None) }`로 키를 열거하면 신규 설정 키가 조용히 무시될 수 있으므로, **`Config::from_lookup`에 `std::env::var` 래퍼를 직접 전달하는 것을 기본**으로 합니다. (허용 목록 `KNOWN_ENV_KEYS`를 써야 한다면, 조건부 조회 경로까지 실행해 파서가 조회한 모든 키가 목록에 포함되는지 단위 테스트로 검증합니다.)
  - 오류 타입이 `NonUnicodeEnv(&'static str)`처럼 `'static` 수명을 요구하면 `FnMut(&str)` 래퍼를 직접 넘길 수 없으므로(`E0521`), 오류 변형이 owned `String`을 보관하도록(`NonUnicodeEnv(String)`) 설계하거나 모든 조회 키가 리터럴일 때 `Config::from_lookup` **및 조회를 위임받는 모든 헬퍼 함수**(예: `parse_email_config`, `required_email_field`)의 바운드를 `FnMut(&'static str)`로 함께 좁혀(`E0277` 방지) `read_env_var`를 직접 전달합니다.
- 바이너리 크레이트에서 도메인 모듈과 유닛 테스트가 `-D warnings` 하에서 `dead_code`나 `clippy --lib` 미지원 오류를 내지 않도록, 얇은 `src/lib.rs` + `src/main.rs` 구조를 기본으로 권장합니다.
