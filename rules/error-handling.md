# Error Handling & Panic Policy

> `kit-version: 0.2.0`

이 문서는 Clippy만으로 판별하기 어려운 **에러 처리 설계 원칙**을 정의합니다.
Clippy(`Cargo.toml [workspace.lints]`, `clippy.toml`)는 금지 패턴을 차단하고, 이 문서는 **어떤 타입과 경계로 처리할지**를 규정합니다.

## 4원칙

| 상황 | 처리 원칙 | 도구/강제 수단 |
| :--- | :--- | :--- |
| **1. 예상 가능한 업무 실패** | **`Result<T, E>`** 사용 (도메인 에러 enum, `impl std::error::Error`) | 정책 + Clippy (`unwrap_used`, `expect_used`, `panic`, `assert*` 차단) |
| **2. 정상적인 부재** | **`Option<T>`** 사용 (매직값·빈 문자열·임의 에러로 대체 금지) | 정책 + Clippy (`indexing_slicing`, `string_slice` → `.get(...)` 유도) |
| **3. 의존 라이브러리에서 발생한 panic** | `tokio::spawn` 등 **Task 경계에서 `JoinError::is_panic()` 확인** 후 기록·격리 | 정책 / 코드 리뷰 (`std::panic::catch_unwind` 직접 호출 금지) |
| **4. 예상하지 못한 panic** | 삼키거나 우회하지 않고 **장애 기록(구조화 로그/추적) 및 근본 원인 수정** | 정책 + Clippy (`catch_unwind`, `abort`, `exit` 차단) |

## Task 경계 처리 예시 (`JoinError::is_panic()`)

```rust
match handle.await {
    Ok(value) => handle_ok(value),
    Err(join_err) if join_err.is_panic() => {
        tracing::error!(error = %join_err, "background task panicked");
        // 장애 기록 후 격리 또는 상위 실패 응답 반환 (재발 원인 수정 대상)
    }
    Err(join_err) => {
        tracing::warn!(error = %join_err, "background task was cancelled");
    }
}
```

## 동기 경계 예외 허용 (`deny` + `#[expect]`)

비동기(`tokio`) 환경에서는 `tokio::spawn` / `tokio::task::spawn_blocking`과 `JoinError::is_panic()`을 우선 사용합니다.
동기 코드에서 외부 라이브러리 패닉을 반드시 격리·기록해야 하는 경계 한 곳에서는 Clippy의 `disallowed_methods = "deny"`를 **`#[expect(..., reason = "...")]`**로 좁게 열어 처리합니다.

```rust
#[expect(
    clippy::disallowed_methods,
    reason = "isolate panic from third-party parser at sync boundary"
)]
let result = std::panic::catch_unwind(|| external_lib::parse(input));

if let Err(payload) = result {
    tracing::error!(?payload, "external_lib::parse panicked");
    // 격리 처리 또는 상위 실패 응답 반환
}
```

## 금지 사항

- `#[expect]` 없이 `std::panic::catch_unwind()`를 호출하거나, 자기 코드의 버그를 덮어 정상 응답처럼 위장하지 않습니다.
- CLI 등 비네트워크 도구는 복구 불가능한 패닉을 은폐하지 않고 fail-fast로 종료합니다.
- 외부 라이브러리 패닉이 발견되면 경계에서 로그/메트릭으로 가시화하고, 업스트림 이슈/버전 업그레이드 또는 입력 검증으로 원인을 해결합니다.
