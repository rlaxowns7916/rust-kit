# Async & Concurrency Policy

> `kit-version: 0.4.0`

Tokio 공식 튜토리얼 패턴과 [Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/)의 비동기 원칙(`M-ASYNC-FN`, `M-ASYNC-STACK-SIZE`, `M-YIELD-POINTS`, `M-TYPES-SEND`, `M-SERVICES-CLONE`)을 `rust-kit`의 no-panic 기준에 맞춰 정리한 규칙입니다.

## 비동기 패턴 선택 기준

| 상황 | 사용 패턴 | 핵심 주의사항 |
| :--- | :--- | :--- |
| 호출한 쪽에 결과가 필요 | `.await?` | 가장 단순한 순차 대기 우선 |
| 두 비동기 작업 중 먼저 끝난 것만 필요 | `tokio::select!` | **취소 안전성(cancellation safety)** 확인 — 진 branch의 future는 즉시 drop됨 |
| 독립 I/O 2개 모두 필요 | `tokio::join!` / `tokio::try_join!` | 모두 `Result`를 반환하면 `try_join!` 우선 (하나라도 실패 시 조기 반환) |
| CPU 연산 / 블로킹 라이브러리 병렬 실행 | `tokio::task::spawn_blocking` + `join!` | Tokio 워커 스레드 블로킹 금지 + `runtime::spawn_blocking_isolated` / `JoinError::is_panic()` 사용 |
| 여러 자식 task 생성 및 결과 수집 | `tokio::task::JoinSet` + `join_next().await` | `Vec<JoinHandle>` 대신 `JoinSet` 사용 (drop 시 남은 자식 태스크 자동 abort) + 각 결과의 `is_panic()` 확인 |

## 핵심 원칙

1. **`M-ASYNC-FN`**: 공개 비동기 API는 트레이트 제약이나 스택 크기 최적화가 필요한 경우를 제외하면 `fn -> impl Future`보다 `async fn`을 우선합니다.
2. **`M-ASYNC-STACK-SIZE`**: 핫 패스의 큰 future는 `Box::pin` 또는 하위 함수 분리로 스택/task 크기를 줄입니다.
3. **`M-YIELD-POINTS`**: 오래 도는 비동기 루프는 `tokio::task::yield_now().await` 등 협력적 양보 지점을 두어 다른 태스크의 기아(starvation)를 방지합니다.
4. **워커 스레드 블로킹 금지**: 무거운 CPU 계산, `std::fs`, 동기 네트워크/파서 호출은 `runtime::spawn_blocking_isolated`로 분리합니다. 병렬 CPU 계산 2개는 `tokio::join!(runtime::spawn_blocking_isolated(a), runtime::spawn_blocking_isolated(b))`로 기다립니다.
5. **락 경계**: `.await`를 넘어 동기 락(`std::sync::MutexGuard` 등)을 보유하지 않습니다 (`clippy::await_holding_lock = "deny"`).
6. **`M-TYPES-SEND` / `M-SERVICES-CLONE`**: 태스크로 넘기는 타입은 `Send`(+ 필요 시 `Sync + 'static`)를 유지하고, 공유 서비스/클라이언트는 `Arc<Inner>` 등 저렴한 `Clone`을 제공합니다.
7. **태스크 패닉 격리 및 스팬 전파**: `runtime::spawn_isolated` / `spawn_blocking_isolated`는 호출자의 `tracing` 스팬(OTel `trace_id` 포함)을 자동 전파하고 `JoinError::is_panic()`으로 패닉을 격리합니다. 직접 `spawn` / `JoinSet`을 쓸 때도 스팬 전파와 `is_panic()` 확인을 유지합니다. ([`error-handling.md`](error-handling.md) 참조)
8. **런타임 비의존 재시도·지연 유틸리티**: 공통 재시도/백오프 로직은 `tokio::time::sleep`에 직접 의존하는 대신 `sleep: impl FnMut(Duration) -> Fut` 클로저를 주입받도록 설계합니다. 소비자 크레이트가 `tokio`를 직접 의존성에 추가하지 않아도 되며, 테스트에서 실제 대기 없이 결정론적으로 검증할 수 있습니다.
