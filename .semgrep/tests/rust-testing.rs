// Semgrep rule test fixture for `.semgrep/rules/rust-testing.yml`.
// Excluded from normal scans via `.semgrepignore`.

#[test]
fn avoids_real_clock_in_tests() {
    // ruleid: rust-test-real-clock
    let _now = std::time::SystemTime::now();

    // ruleid: rust-test-real-clock
    let _instant = Instant::now();

    // ruleid: rust-test-real-clock
    let _utc = chrono::Utc::now();

    // ok: rust-test-real-clock
    let _mocked = clock.now();
}

#[test]
fn avoids_thread_sleep_in_tests() {
    // ruleid: rust-test-thread-sleep
    std::thread::sleep(Duration::from_millis(50));

    // ok: rust-test-thread-sleep
    let _ = rx.try_recv();
}

#[tokio::test]
async fn avoids_real_clock_and_sleep_in_async_tests() {
    // ruleid: rust-test-real-clock
    let _now = std::time::Instant::now();

    // ruleid: rust-test-thread-sleep
    std::thread::sleep(Duration::from_millis(10));

    // ok: rust-test-real-clock
    let _mocked = clock.now();
}

#[test]
fn avoids_silent_let_else_return_in_tests() {
    // ruleid: rust-test-silent-let-else-return
    let Some(_val) = opt else {
        return;
    };

    // ruleid: rust-test-silent-let-else-return
    let Err(_err) = res else {
        return;
    };
}

#[test]
fn allows_asserted_let_else_return_in_tests() {
    let err = res.err();
    assert!(err.is_some(), "expected error, got Ok");
    // ok: rust-test-silent-let-else-return
    let Some(_app_err) = err else {
        return;
    };
}
