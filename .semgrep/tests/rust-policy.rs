// Semgrep rule test fixture for `.semgrep/rules/rust-policy.yml`.
// Excluded from normal scans via `.semgrepignore` and `Cargo.toml`.

// ruleid: rust-prefer-expect-over-allow
#[allow(clippy::too_many_arguments)]
fn bad_suppression() {}

// ok: rust-prefer-expect-over-allow
#[expect(clippy::too_many_arguments, reason = "public API compatibility")]
fn good_suppression() {}

fn test_env_mutation() {
    // ruleid: rust-no-env-mutation
    std::env::set_var("KEY", "VALUE");

    // ruleid: rust-no-env-mutation
    std::env::remove_var("KEY");

    // ok: rust-no-env-mutation
    // ruleid: rust-no-direct-env-var
    let _ = std::env::var("KEY");
}

fn test_todo_comments() {
    // ruleid: rust-no-todo-comments
    // TODO: handle this branch

    // ruleid: rust-no-todo-comments
    // FIXME: replace temporary value

    // ruleid: rust-no-todo-comments
    /* HACK: remove once upstream ships fix */

    // ok: rust-no-todo-comments
    // Normal explanatory comment with no placeholder marker.
}

// ruleid: rust-no-bare-ignored-test
#[ignore]
fn bare_ignored_test() {}

// ok: rust-no-bare-ignored-test
#[ignore = "requires live OTel collector"]
fn reasoned_ignored_test() {}

fn test_detached_spawn() {
    // ruleid: rust-no-detached-spawn
    let _ = tokio::spawn(async {});

    // ruleid: rust-no-detached-spawn
    let _ = tokio::task::spawn_blocking(|| 1_u32);

    // ok: rust-no-detached-spawn
    let _handle = tokio::spawn(async {});
}

// ruleid: rust-no-tokio-main
#[tokio::main]
async fn disallowed_tokio_main() {}

// ok: rust-no-tokio-main
// Doc comment mentioning `#[tokio::main]` must not trigger.

async fn test_direct_axum_serve(listener: tokio::net::TcpListener, router: axum::Router) {
    // ruleid: rust-no-direct-axum-serve
    let _ = axum::serve(listener, router).await;
}

fn test_direct_env_var_os() {
    // ruleid: rust-no-direct-env-var
    let _ = std::env::var_os("KEY");
}
