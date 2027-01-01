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

## 에러 타입 설계 기준 (`M-ERRORS-CANONICAL-STRUCTS`, `M-FROM-ERROR`, `M-APP-ERROR`)

- **라이브러리 크레이트 (`crates/*`)**:
  - `std::error::Error + fmt::Display + fmt::Debug + Send + Sync + 'static`을 구현하는 명확한 타입드 에러(enum 또는 상황별 struct)를 반환합니다. (`M-ERRORS-CANONICAL-STRUCTS` / `M-TYPES-SEND`)
  - 같은 하위 에러 변환(`.map_err(...)`)이 반복되면 `From<SubError> for Error` 구현으로 `?` 전파를 단순화합니다. (`M-FROM-ERROR`)
  - 실패 원인은 `std::error::Error::source()`로 체이닝해 추적성을 유지합니다.
- **애플리케이션 바이너리 (`main.rs` 등 최종 실행체)**:
  - 도메인 경계 밖의 최상위 조립 계층에서는 `anyhow` 등 앱 레벨 에러 크레이트를 사용할 수 있습니다. (`M-APP-ERROR`)
  - `main`은 `Result` 또는 `ExitCode`를 반환해 소멸자 및 텔레메트리 flush가 정상 실행되게 합니다.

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
