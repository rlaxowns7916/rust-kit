# Adopted Pragmatic Rust Guidelines

> `kit-version: 0.4.0`

`rust-kit`은 [Microsoft Pragmatic Rust Guidelines (`microsoft/rust-guidelines`)](https://github.com/microsoft/rust-guidelines) 중 이 저장소 목적에 맞는 항목을 선별 차용합니다. 충돌하는 항목에서는 **`rust-kit`의 zero-review / no-panic 기준이 항상 우선**합니다.

## 차용 항목 (적용)

| ID | 원칙 | `rust-kit` 적용 위치 |
| :--- | :--- | :--- |
| **`M-ASYNC-FN`** | 특별한 이유가 없으면 `fn -> impl Future` 대신 `async fn` 사용 | [`rules/async.md`](async.md) |
| **`M-ASYNC-STACK-SIZE`** | 핫 패스 비동기 함수의 future/스택 크기 최소화 | [`rules/async.md`](async.md) |
| **`M-ERRORS-CANONICAL-STRUCTS`** / **`M-FROM-ERROR`** | 라이브러리는 명확한 타입드 에러를 사용하고, 반복되는 `.map_err(...)` 대신 `From` 변환 검토 | [`rules/error-handling.md`](error-handling.md) |
| **`M-APP-ERROR`** | 애플리케이션 바이너리에서는 `anyhow` 등 앱 레벨 에러 크레이트 사용 허용 (라이브러리 크레이트 제외) | [`rules/error-handling.md`](error-handling.md) |
| **`M-PANIC-IS-STOP`** | 패닉은 "프로그램 중단" 수준의 복구 불가 상태임을 인지하고, 정상 업무 실패는 `Result`로 처리 | [`rules/error-handling.md`](error-handling.md) |
| **`M-PANIC-CONTINUATION`** | 패닉 후 재개(`catch_unwind`)는 임의로 사용하지 않음 | `clippy.toml` (`catch_unwind` / `AssertUnwindSafe` `-F` 차단) + `runtime::spawn_isolated` |
| **LLM / Agent 친화 문서** | 짧은 `AGENTS.md` + 분리된 `rules/` 문서로 컨텍스트 효율 유지 | `AGENTS.md`, `rules/` |

## `rust-kit`이 의도적으로 더 엄격한 항목 (오버라이드)

| Microsoft 기본 지침 | `rust-kit` 정책 (우선) | 이유 |
| :--- | :--- | :--- |
| `M-UNSAFE` (문서화 후 제한적 허용) | **`unsafe_code = "forbid"`** | 사람 리뷰 0회 환경에서 안전성 경계를 컴파일 타임에 완전 고정 |
| `M-PANIC-ON-BUG` (버그는 panic 허용) | **프로덕션 `unwrap`/`expect`/`panic`/`assert*` `-F` 차단** | 에이전트가 버그/검증을 패닉으로 흘려보내지 못하고 `Result`/`Option`으로 명시 처리하도록 강제 |
| `M-PANIC-CONTINUATION` (최후의 수단으로 허용) | **애플리케이션 `catch_unwind`·`AssertUnwindSafe` `-F` 차단** | 외부 라이브러리 패닉 격리는 `runtime::spawn_isolated` / `spawn_blocking_isolated`(`JoinError::is_panic()`)로 단일화 |
