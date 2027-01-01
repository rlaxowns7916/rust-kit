## 개요
<!-- 무엇을, 왜 변경하는지 1~3줄로 작성해 주세요. -->

## 변경 사항
- 

## 영향 범위 / 호환성
- 영향 크레이트 / 영역: <!-- 예: runtime, telemetry, http-client, web, db, rules/, CI -->
- 호환성 / Breaking change: 없음 <!-- 변경이 있다면 마이그레이션 방법 명시 -->

## 검증
<!-- 실제로 실행한 명령과 결과만 기록해 주세요. 미설치 외부 도구는 명시해 주세요. -->
- [ ] `./scripts/verify-guardrails.sh`
- [ ] `cargo fmt --all -- --check`
- [ ] 프로덕션 Clippy `-F` 게이트 & 테스트 Clippy
- [ ] `cargo test --workspace --all-features`
- [ ] Feature 조합 확인 (해당 시)
- [ ] CI 전체 통과 확인 (`rust`, `deny`, `semgrep`, `gitleaks`)

## 가드레일 체크리스트
- [ ] 프로덕션 코드에 `unwrap` / `expect` / `panic!` / `todo!` / `unsafe` / `catch_unwind` 미사용
- [ ] `#[allow(clippy::...)]` 미사용 (필요 시 허용 범위 내에서 `#[expect(..., reason = "...")]`)
- [ ] 외부 라이브러리 패닉 가능 호출은 `runtime::spawn_isolated` / `spawn_blocking_isolated` 경계로 격리
- [ ] `[workspace.lints]`, `clippy.toml`, `deny.toml`, `.semgrep/`를 승인 없이 완화하지 않음
- [ ] `rules/` 또는 `.semgrep/rules/` 변경 시 `.rust-kit-version` 갱신 및 `.semgrep/tests/` 테스트 추가
- [ ] 시크릿·토큰·`.env`·개인정보 미포함
