// Semgrep rule test fixture for `.semgrep/rules/rust-security.yml`.
// Excluded from normal scans via `.semgrepignore` and `Cargo.toml`.

fn test_shell_injection(user_input: &str) {
    // ruleid: rust-shell-command-injection
    let _ = std::process::Command::new("sh").arg("-c").arg(user_input);

    // ruleid: rust-shell-command-injection
    let _ = Command::new("/bin/bash").args(["-c", user_input]);

    // ok: rust-shell-command-injection
    let _ = std::process::Command::new("ls").arg(user_input);
}

fn test_sql_injection(conn: &Db, table: &str) {
    // ruleid: rust-sql-format-string
    let _ = sqlx::query(&format!("SELECT * FROM {table}"));

    // ruleid: rust-sql-format-string
    let _ = conn.execute(&format!("DELETE FROM {table}"));

    // ok: rust-sql-format-string
    let _ = sqlx::query("SELECT * FROM users WHERE id = $1");
}

fn test_tls(builder: ClientBuilder) {
    // ruleid: rust-tls-danger-accept-invalid
    let _ = builder.danger_accept_invalid_certs(true);

    // ruleid: rust-tls-danger-accept-invalid
    let _ = builder.danger_accept_invalid_hostnames(true);

    // ok: rust-tls-danger-accept-invalid
    let _ = builder.danger_accept_invalid_certs(false);
}

fn test_transmute(x: u32) -> i32 {
    // ruleid: rust-no-mem-transmute
    std::mem::transmute(x)
}

fn test_weak_hash(data: &[u8]) {
    // ruleid: rust-weak-hash
    let _ = Md5::digest(data);

    // ruleid: rust-weak-hash
    let _ = Sha1::new();

    // ok: rust-weak-hash
    let _ = Sha256::digest(data);
}

fn test_http_client() {
    // ruleid: rust-http-client-no-timeout
    let _ = reqwest::Client::new();

    // ok: rust-http-client-no-timeout
    let _ = reqwest::Client::builder().timeout(timeout).build();
}
