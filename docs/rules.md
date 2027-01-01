# rust-kit Rules

> `kit-version: 0.6.0`

이 문서는 `rust-kit` 저장소 및 여기서 규칙을 가져다 쓰는 모든 Rust 프로젝트의 **공통 품질·보안 규칙과 예외 절차**를 정의합니다.
동기화 대상 및 업데이트 절차는 [`rules/guardrails.md`](../rules/guardrails.md), 에러/패닉 처리 4원칙은 [`rules/error-handling.md`](../rules/error-handling.md), 비동기 패턴은 [`rules/async.md`](../rules/async.md), 테스트 컨벤션은 [`rules/testing.md`](../rules/testing.md), Microsoft Pragmatic Rust Guidelines 차용/오버라이드 기준은 [`rules/guidelines.md`](../rules/guidelines.md)를 참고하세요.
요약본은 루트 [`AGENTS.md`](../AGENTS.md)에 두고, 상세 기준은 이 문서에서 관리합니다.

## 1. 도구별 역할 분리

| 영역 | 도구 | 설정 파일 | 책임 |
| :--- | :--- | :--- | :--- |
| 포매팅 | `cargo fmt` | `rustfmt.toml` | 코드 스타일 통일 (stable 옵션만 사용) |
| 컴파일러·관용구·안전성 | `Clippy` | `Cargo.toml [workspace.lints]`, `clippy.toml` | 타입·소유권·버그·성능·안전성 차단 |
| 커스텀 보안·정책 | `Semgrep CE` | `.semgrep/rules/`, `.semgrep/tests/`, `.semgrepignore` | 컴파일러가 못 잡는 보안·아키텍처·정책 패턴 |
| 공급망 보안 | `cargo-deny` | `deny.toml` | RustSec 취약점, 라이선스, 금지 크레이트, 출처 제한 |
| 시크릿 유출 | `gitleaks` | `.gitleaks.toml` | API 키·토큰·자격 증명 커밋 차단 |
| 실행 통합 | `just` | `justfile` | 로컬 단일 검증 게이트 (`just check`) |
| 자동 검증 | GitHub Actions | `.github/workflows/ci.yml` | 병렬 CI (PR/push 차단 기준) |

## 2. 규칙 강도 및 항목

### 2.1 Rust / Clippy (`Cargo.toml [workspace.lints]`)

- **강제 차단 (`forbid` / `deny`) — no-panic 기준**
  - `unsafe_code = "forbid"`, `non_ascii_idents = "forbid"` (FFI 등 불가피한 경우에만 별도 크레이트 분리 및 합의 후 완화)
  - `clippy::correctness = "deny"`
  - `unwrap_used`, `expect_used`, `unwrap_in_result`, `panic`, `panic_in_result_fn`, `unreachable`, `todo`, `unimplemented`, `dbg_macro`, `exit`
  - `disallowed_methods` (`clippy.toml`): `std::process::abort`, `std::process::exit`, `std::panic::catch_unwind` 금지 (외부 라이브러리 패닉은 `runtime::spawn_isolated` / `spawn_blocking_isolated`로 격리)
  - `disallowed_types` (`clippy.toml`): `std::panic::AssertUnwindSafe` 금지
  - 프로덕션(`--lib --bins`) Clippy 실행 시 `-F`(`forbid`)로 강제하여 `#[allow]`/`#[expect]` 우회를 차단합니다.
  - `disallowed_macros` (`clippy.toml`): 프로덕션 `assert*!` / `debug_assert*!` 금지 (테스트 모듈은 `#[expect(clippy::disallowed_macros, reason = "...")]`로 허용)
  - `indexing_slicing`, `string_slice`, `get_unwrap`, `fallible_impl_from` (`x[i]`, `&s[a..b]` 대신 `.get(...)` / `TryFrom` 강제)
  - `await_holding_lock`, `await_holding_refcell_ref`, `mem_forget`, `let_underscore_must_use`, `unused_must_use`
  - `print_stdout`, `print_stderr` (라이브러리·서비스 오염 방지; CLI 엔트리포인트는 `#[expect]`로 제한 허용)
  - *(선택 강화)*: 금융/암호/안전 핵심 크레이트에서는 `arithmetic_side_effects = "deny"`(주석으로 대기)를 추가 활성화해 오버플로우/0 나눗셈 패닉까지 차단할 수 있습니다.
- **권장 경고 (`warn`, CI에서는 `-D warnings`로 실패 처리)**
  - `missing_docs`, `missing_debug_implementations`, `unreachable_pub`, `unnameable_types`, `missing_panics_doc`
  - `clippy::suspicious`, `clippy::perf`, `clippy::complexity`, `clippy::style`
  - `wildcard_enum_match_arm = "deny"` (내부 `enum`은 `_ =>` 대신 전 variant 명시; 외부 `#[non_exhaustive]` enum만 `#[expect(clippy::wildcard_enum_match_arm, reason = "...")]`로 예외 허용)
  - 선별 `pedantic`/컨벤션: `must_use_candidate`, `cast_possible_truncation`, `cast_possible_wrap`, `cast_sign_loss`, `cast_precision_loss`, `cast_lossless`, `large_futures`, `wildcard_imports`, `match_wildcard_for_single_variants`, `match_same_arms`, `enum_glob_use`, `fn_params_excessive_bools`, `needless_pass_by_value`, `trivially_copy_pass_by_ref`, `manual_let_else`, `redundant_else`, `redundant_closure_for_method_calls`, `inefficient_to_string`, `large_types_passed_by_value`, `rc_buffer`, `clone_on_ref_ptr`, `use_self`, `unnecessary_wraps`
- **테스트 모듈 완화 (`clippy.toml`)**
  - `allow-unwrap-in-tests`, `allow-expect-in-tests`, `allow-panic-in-tests`, `allow-indexing-slicing-in-tests`, `allow-dbg-in-tests`, `allow-print-in-tests`를 `true`로 설정해 테스트 작성 편의성을 유지합니다.

### 2.2 Semgrep (`.semgrep/rules/`)

외부 SaaS로 코드를 전송하지 않도록 로컬 룰만 `--metrics=off --disable-nosem`으로 실행합니다 (`// nosemgrep` 우회 비활성화).

- `rust-security.yml`
  - `rust-shell-command-injection` (`ERROR`): `sh`/`bash`/`zsh -c` 쉘 호출 금지
  - `rust-sql-format-string` (`ERROR`): SQL 쿼리 문자열 `format!` 결합 금지
  - `rust-tls-danger-accept-invalid` (`ERROR`): TLS 인증서/호스트명 검증 비활성화 금지
  - `rust-no-mem-transmute` (`ERROR`): `mem::transmute` 금지 (이중 방어선)
  - `rust-weak-hash` (`WARNING`): `Md5` / `Sha1` 사용 경고
  - `rust-http-client-no-timeout` (`WARNING`): 타임아웃 없는 `reqwest::Client::new()` 경고
- `rust-policy.yml`
  - `rust-prefer-expect-over-allow` (`ERROR`): `#[allow(clippy::...)]` 금지
  - `rust-no-env-mutation` (`ERROR`): `std::env::set_var` / `remove_var` 금지
  - `rust-no-todo-comments` (`ERROR`): `TODO` / `FIXME` / `XXX` / `HACK` 주석 금지 (후속 작업은 이슈로 관리)
  - `rust-no-bare-ignored-test` (`WARNING`): 사유 없는 `#[ignore]` 금지 (`#[ignore = "reason"]` 사용)
  - `rust-no-detached-spawn` (`WARNING`): `let _ = tokio::spawn(...)` / `spawn_blocking(...)`처럼 `JoinHandle`을 버리는 패턴 경고
- `ci-security.yml`
  - `gha-script-injection` (`ERROR`): GitHub Actions `run:` 내 신뢰할 수 없는 `github.event.*` / `head_ref` 직접 보간 금지
  - `gha-pull-request-target-checkout` (`ERROR`): `pull_request_target` 워크플로에서 PR head ref 체크아웃 금지
- `dockerfile-security.yml`
  - `dockerfile-avoid-latest-tag` (`WARNING`): 베이스 이미지 `:latest` 태그 금지
  - `dockerfile-avoid-root-user` (`WARNING`): `USER root` / `USER 0` 실행 경고
- `rust-testing.yml`
  - `rust-test-real-clock` (`WARNING`): 테스트 내 `SystemTime::now`/`Instant::now`/`Utc::now`/`Local::now` 직접 호출 경고 (MockClock 또는 `tokio::time::pause()` 사용)
  - `rust-test-thread-sleep` (`WARNING`): 테스트 내 `std::thread::sleep` 경고

새 룰을 추가하거나 수정할 때는 반드시 `.semgrep/tests/`에 `// ruleid:` / `// ok:` 케이스를 함께 작성합니다.

### 2.3 `cargo-deny` (`deny.toml`, v2)

- **Advisories**: vulnerability, unmaintained, unsound, notice, yanked 기본 차단
- **Licenses**: 허용 목록(allowlist) 외 라이선스 차단 (`LicenseRef-Private` 워크스페이스 크레이트 제외)
- **Bans**: 와일드카드(`*`) 의존성 금지, 중복 버전 경고, 방향성과 상반되는 크레이트 차단 (`openssl`/`openssl-sys`/`native-tls`/`native-tls-sys` → `rustls`, `async-std` → `tokio`, `actix-web`/`rocket`/`warp` → `axum`, `failure`/`error-chain` → typed error/`thiserror`)
- **Sources**: crates.io 공식 인덱스 외 임의 레지스트리/Git 출처 기본 차단

### 2.4 `gitleaks` (`.gitleaks.toml`)

- 기본 탐지 룰을 그대로 확장(`useDefault = true`)하고, `target/`, `.semgrep/tests/`, `Cargo.lock`만 예외 처리합니다.

## 3. 예외(Suppression) 및 변경 절차

규칙 우회는 **최소 범위 + 명시적 사유 + 추적 가능성**을 충족해야 합니다.

- **Clippy**
  ```rust
  #[expect(clippy::print_stdout, reason = "CLI entrypoint outputs greeting to stdout")]
  println!("{message}");
  ```
  - `#[allow(...)]` 대신 `#[expect(...)]`를 써서 원인이 사라졌을 때 컴파일러가 경고하도록 합니다.
- **Semgrep**
  ```rust
  // nosemgrep: rust-http-client-no-timeout -- short-lived health check wraps call in tokio::time::timeout
  ```
  - rule ID와 구체적 사유가 없는 억제는 허용하지 않습니다.
- **`cargo-deny`**
  - `[advisories].ignore` 또는 `[bans].skip`에 ID와 이유(`reason`) 및 제거 계획을 주석으로 함께 기록합니다.
- **룰 설정 파일 수정**
  - `Cargo.toml [workspace.lints]`, `clippy.toml`, `rustfmt.toml`, `deny.toml`, `.gitleaks.toml`, `.semgrep/` 변경은 코드 리뷰/사용자 승인 없이 임의로 완화하지 않습니다.

## 4. 템플릿 동기화 기준

파생 프로젝트에서 규칙을 업데이트할 때는 아래 파일들의 `template-version` 주석을 비교해 선택적으로 반영합니다.

- `Cargo.toml` (`[workspace.lints]`), `clippy.toml`, `rustfmt.toml`, `deny.toml`, `.gitleaks.toml`, `.semgrepignore`, `.semgrep/`, `justfile`, `.github/workflows/ci.yml`, `AGENTS.md`, `docs/rules.md`
