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

    assert!(res.is_err());
    // ok: rust-test-silent-let-else-return
    let Err(_err) = res else {
        return;
    };

    assert!(value.as_ref().is_some());
    // ok: rust-test-silent-let-else-return
    let Some(_v) = value.as_ref() else {
        return;
    };

    assert!(holder.0.is_some(), "missing tuple field");
    // ok: rust-test-silent-let-else-return
    let Some(_f) = holder.0 else {
        return;
    };

    let ok_res = holder.get_res();
    assert!(ok_res.is_ok());
    // ok: rust-test-silent-let-else-return
    let Ok(_o) = ok_res else {
        return;
    };

    let err_res = holder.get_res();
    assert!(err_res.is_err(), "expected error");
    // ok: rust-test-silent-let-else-return
    let Err(_e) = err_res else {
        return;
    };
}

#[test]
fn catches_let_else_after_unrelated_assert() {
    assert!(true);
    // ruleid: rust-test-silent-let-else-return
    let Some(_val) = opt else {
        return;
    };

    assert!(other.is_ok());
    // ruleid: rust-test-silent-let-else-return
    let Some(_val2) = opt else {
        return;
    };

    let mut values = [1].into_iter();
    assert!(values.next().is_some());
    // ruleid: rust-test-silent-let-else-return
    let Some(_) = values.next() else {
        return;
    };

    assert!(holder.get_res().is_ok());
    // ruleid: rust-test-silent-let-else-return
    let Ok(_o) = holder.get_res() else {
        return;
    };

    assert!(holder.get_res().is_err(), "expected error");
    // ruleid: rust-test-silent-let-else-return
    let Err(_e) = holder.get_res() else {
        return;
    };
}

#[tokio::test(flavor = "multi_thread")]
async fn catches_silent_let_else_in_configured_tokio_test() {
    // ruleid: rust-test-silent-let-else-return
    let Ok(_val) = res else {
        return;
    };
}
