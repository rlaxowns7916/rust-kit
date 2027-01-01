# Error Handling & Panic Policy

> `kit-version: 0.4.0`

이 문서는 **사람 코드 리뷰 없이 컴파일·CI 피드백만으로 강제되는** 에러/패닉 처리 원칙을 정의합니다.

## 4원칙

| 상황 | 처리 원칙 | 강제 수단 |
| :--- | :--- | :--- |
| **1. 예상 가능한 업무 실패** | **`Result<T, E>`** 사용 (도메인 에러 enum/struct, `impl std::error::Error`) | 프로덕션 Clippy `-F` (`unwrap_used`, `expect_used`, `panic`, `assert*` 등 우회 불가) |
| **2. 정상적인 부재** | **`Option<T>`** 사용 (매직값·빈 문자열·임의 에러로 대체 금지) | 프로덕션 Clippy `-F` (`indexing_slicing`, `string_slice` → `.get(...)` 유도) |
| **3. 의존 라이브러리에서 발생한 panic** | **`runtime::spawn_isolated` / `spawn_blocking_isolated`** (또는 `JoinError::is_panic()`)로 격리·기록 | 프로덕션 Clippy `-F` (`catch_unwind`, `AssertUnwindSafe` 영구 차단) |
| **4. 예상하지 못한 panic** | 삼키거나 우회하지 않고 **장애 기록(구조화 로그/추적) 및 근본 원인 수정** | 프로덕션 Clippy `-F` (`catch_unwind`, `abort`, `exit` 차단) |

> **누락된 필수 데이터에 가짜 기본값 금지**: no-panic 린트(`unwrap_used`, `expect_used`)를 피하려고 누락된 필수 값(예: 금액, 용량, 수신자 등)을 `.unwrap_or(0)` / `.unwrap_or_default()` 같은 가짜 기본값으로 채우지 않습니다. 정상 부재라면 명시적 미확인 상태(`"확인 불가"`, `Option::None`)로 표현하고, 검증·정책상 필수 값이라면 즉시 실패(`Result::Err` 또는 실패 결과)로 반환합니다.

## 에러 타입 설계 기준 (`M-ERRORS-CANONICAL-STRUCTS`, `M-FROM-ERROR`, `M-APP-ERROR`)

- **라이브러리 크레이트 (`crates/*`)**:
  - `std::error::Error + fmt::Display + fmt::Debug + Send + Sync + 'static`을 구현하는 명확한 타입드 에러(enum 또는 상황별 struct)를 반환합니다. (`M-ERRORS-CANONICAL-STRUCTS` / `M-TYPES-SEND`)
  - 같은 하위 에러 변환(`.map_err(...)`)이 반복되면 `From<SubError> for Error` 구현으로 `?` 전파를 단순화합니다. (`M-FROM-ERROR`)
  - 실패 원인은 `std::error::Error::source()`로 체이닝해 추적성을 유지합니다.
- **애플리케이션 바이너리 (`main.rs` 등 최종 실행체)**:
  - 도메인 경계 밖의 최상위 조립 계층에서는 `anyhow` 등 앱 레벨 에러 크레이트를 사용할 수 있습니다. (`M-APP-ERROR`)
  - `main`은 `Result` 또는 `ExitCode`를 반환해 소멸자 및 텔레메트리 flush가 정상 실행되게 합니다.

## HTTP 경계 노출·응답 원칙 (`web::ApiResponse` / `web::ApiError` / `SystemCode`)

- **단일 변환 지점**: 핸들러는 도메인 흐름만 담고, HTTP 응답 변환은 `IntoResponse` 구현 한 곳(`web::ApiError`)으로 수렴시킵니다.
- **실패 등급 분리**:
  - **`ApiError::Business`** (호출자가 고칠 수 있는 실패): 스택 없이 `WARN` 로그 + `code`/`message` 그대로 노출 (`4xx`)
  - **`ApiError::System`** / 미처리 예외 (인프라·내부 결함): 상세는 `ERROR` 로그에만 기록하고, 응답은 HTTP `500` + `9999` (`SystemCode::SystemError`)로 은닉
- **응답 봉투 & 코드 대역 규약**:
  - 성공·실패 모두 `{ code, message, data }` 단일 봉투 사용 (`data: None` on error)
  - `0000`: 성공, `1xxx`~`8xxx`: 서비스별 도메인 코드(빈 껍데기 도메인 코드는 킷에 선점하지 않음), `9xxx`: `rust-kit` 공통 시스템/프로토콜 코드(`SystemCode`)
- **표준 `4xx` 보존**: `404`/`405`/`415` 등 프레임워크 표준 `4xx`를 catch-all `500`으로 삼키지 않고, 원래 상태 코드를 유지한 채 `ApiResponse` 봉투로 감쌉니다.

## 외부 라이브러리 panic 격리 패턴 (권장)

애플리케이션 코드에서 `std::panic::catch_unwind`를 직접 쓰지 않고, `runtime` 크레이트의 Tokio 태스크 경계 헬퍼를 사용합니다.

```rust
// 비동기 작업 격리
match runtime::spawn_isolated(external_async_call()).await {
    Ok(value) => handle_ok(value),
    Err(task_err) if task_err.is_panic() => {
        tracing::error!(error = %task_err, "external async dependency panicked");
    }
    Err(task_err) => {
        tracing::warn!(error = %task_err, "task cancelled");
    }
}

// 동기/블로킹 외부 라이브러리 격리
match runtime::spawn_blocking_isolated(move || external_lib::parse(input)).await {
    Ok(parsed) => handle_ok(parsed),
    Err(task_err) => {
        tracing::error!(error = %task_err, "external sync dependency panicked or cancelled");
    }
}
```

## 금지 사항 (Zero-Review 강제)

- 프로덕션(`--lib --bins`)에서 `#[allow]`나 `#[expect]`로 `disallowed_methods`, `disallowed_macros`, `disallowed_types`, `unwrap_used`, `expect_used`, `panic`, `unreachable`, `todo`, `unimplemented`, `indexing_slicing`, `string_slice`, `fallible_impl_from`, `get_unwrap`, `dbg_macro`, `exit`를 우회할 수 없습니다 (`-F` / `forbid` 적용).
- Semgrep 스캔은 `--disable-nosem`으로 실행되어 `// nosemgrep` 주석으로 규칙을 우회할 수 없습니다.
- `std::panic::AssertUnwindSafe` 사용을 금지합니다.
- CLI 등 비네트워크 도구는 복구 불가능한 패닉을 은폐하지 않고 fail-fast로 종료합니다.
