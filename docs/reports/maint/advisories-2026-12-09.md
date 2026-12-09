# 정비 보고: 새 보안 권고(2026-12-09)

- 브랜치: `maint/advisories-2026-12-09`
- 계기: S4-T1a 게이트에서 `cargo deny check`가 `main`에서도 실패했다. 코드 변경이 아니라 권고 DB가 새로 받은 권고다.

## 바꾼 것

| 권고 | crate | 조치 |
| --- | --- | --- |
| RUSTSEC-2026-0649, 0650, 0659 | `serde_json` 1.0.154 | 1.0.157로 패치 갱신 |
| RUSTSEC-2026-0592 | `url` 2.5.8(`gpui-pre` 전이) | 2.5.9로 패치 갱신(`gpui-pre`는 `^2.2`) |
| 회수(yanked) | `async-executor`, `pin-project-lite`, `serde`, `serde_core`, `serde_derive` | 같은 메이저 안의 최신 패치 |
| RUSTSEC-2026-0543(유지보수 중단) | `chrono`(`gpui-base`·`gpui-component`·`gpui-pre` 전이) | `deny.toml` 무시 목록. 안전한 업그레이드가 없고 gpui-kit 고정 스냅샷의 전이 의존이라 결정 `2026-10-16-gpui-kit-licenses-and-advisories.md` A의 방침과 같다 |

## 게이트

- `cargo deny check`: advisories ok, bans ok, licenses ok, sources ok
- `cargo clippy --workspace --all-targets -- -D warnings`: 경고 0
- `cargo test -p keyscore-core -p keyscore-text -p ksq-cli`: 580 passed, 0 failed
- 전체 시험은 이 병합을 받은 S4-T1a 브랜치의 전체 시험으로 함께 확인한다(보고 `docs/reports/s4-t1a/report.md`).
