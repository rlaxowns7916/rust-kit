# Testing Conventions

> `kit-version: 0.6.0`

테스트가 구현 세부에 휘둘리거나 실행 시점에 따라 깨지는 것(flakiness)을 막기 위한 기준입니다.
Semgrep(`.semgrep/rules/rust-testing.yml`)이 깨지기 쉬운 시간/sleep 패턴을 자동 경고하고, 이 문서는 **어떤 방식으로 테스트를 설계할지**를 규정합니다.

## 1. 결정론적 시간 제어 (실제 시계·`sleep` 지양)

- `SystemTime::now()`, `Instant::now()`, `chrono::Utc::now()`, `Local::now()`를 테스트에서 직접 호출하지 않습니다.
- `std::thread::sleep()`으로 비동기 완료나 타이밍을 기다리지 않습니다.
- **대안**:
  - **동기/도메인 로직**: `Clock` 트레이트(또는 시간 값 인자)를 주입해 고정/가짜 시계(`MockClock`)로 검증합니다 (`M-MOCKABLE-SYSCALLS`).
  - **Tokio 비동기 타임아웃·지연**: `tokio::time::pause()` + `tokio::time::advance(duration)`으로 가상 시간을 즉시 진행합니다 (`tokio` `test-util` feature, `[dev-dependencies]`에만 추가).
  - **태스크 완료 대기**: `sleep` 대신 `oneshot`/채널/`JoinHandle`로 동기화합니다.

## 2. Property-Based Testing 우선 (`proptest`)

고정된 단일 입력 값(예: `"foo" → "bar"`)에만 의존하면 작은 변경에도 테스트가 쉽게 깨지고 엣지 케이스를 놓칩니다.

- **적용 우선순위**:
  - **Property-Based (`proptest`) 우선**: 도메인 불변식, 파싱/직렬화 round-trip, 입력 검증, 경계값, no-panic 성질(`모든 유효/비정상 입력에서 패닉하지 않음`)
  - **핵심 예제 테스트 병행**: 특정 회귀 버그 재현, 외부 프로토콜/HTTP 왕복 통합 테스트(`crates/web/tests/trace_propagation.rs` 등)

```rust
// [dev-dependencies]
// proptest = "1"

proptest! {
    #[test]
    fn round_trip_preserves_value(input in any::<MyValue>()) {
        let encoded = encode(&input);
        let decoded = decode(&encoded);
        prop_assert_eq!(decoded, Ok(input));
    }
}
```

## 3. 테스트 실효성 검증 (`cargo-mutants`)

정적 도구는 `proptest!`가 진짜 불변식을 검증하는지 판단할 수 없으므로, **Mutation Testing(`cargo-mutants`)**으로 테스트가 실제 결함을 잡아내는지 주기적으로 측정합니다.

- 로컬 실행: `just mutants`
- CI 실행: `.github/workflows/mutation.yml` (매주 월요일 03:00 UTC + `workflow_dispatch` 수동 실행 — 일반 PR 시간·쿼터 부담 방지)

## 4. 실패를 보장하는 단언 (`let ... else { return; }` 금지)

프로덕션 no-panic 린트(`unwrap_used`, `expect_used`)를 피하려고 테스트에서 `let Some(x) = opt else { return; };` 패턴을 쓰면, 기대와 달리 `None` / `Ok`가 반환될 때 **조용히 통과(false green)**합니다.

- **권장**:
  - `Option`/`Result` 분해 전 `assert!(err.is_some());` 또는 `assert!(result.is_err());`로 먼저 실패를 보장합니다.
  - 또는 `assert_eq!` / `match`의 반대 분기에서 명시적으로 테스트를 실패시킵니다 (`#[expect(clippy::disallowed_macros, reason = "...")]` 범위 내 `panic!` / `assert!` 사용).

```rust
// 피해야 할 패턴 (Ok가 반환되어도 테스트가 통과함)
let Some(app_err) = result.err() else {
    return;
};

// 권장 패턴
let err = result.err();
assert!(err.is_some(), "expected error, got Ok");
let Some(app_err) = err else {
    return;
};
```
