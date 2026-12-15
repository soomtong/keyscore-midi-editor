# 결정 요청: 공식 GPUI 저장소(zed-industries/gpui) 0.3으로 옮기기

- 날짜: 2026-12-15
- 상태: 결정됨(2026-12-15, YoungTaek). 이전 방향, 남은 결정 1은 B, 남은 결정 2는 A
- 관련: REQ 1절(GPUI), 8.4(라이선스·NOTICE), 9.1(UI 프레임워크 표), 9.4(컴포넌트), 12절(확인 필요 항목), 참고 문헌, `plan/00-conventions.md` 툴체인 절, `deny.toml`, 결정 `2026-10-16-gpui-kit-licenses-and-advisories.md`
- 관련 Task: `maint/gpui-kit-1.0`(계획 `docs/reports/maint/gpui-kit-1.0/plan.md`)

## 상황

GPUI가 Zed 저장소에서 독립 저장소 https://github.com/zed-industries/gpui 로 나왔고 문서는 https://gpui.rs/docs/ 에 있다. crates.io의 `gpui` 0.3.0(2026-12-09)부터 저장소가 이쪽을 가리킨다. 함께 `gpui_platform`, `gpui-macros` 등이 같은 판(0.3.0)으로 따로 나온다.

REQ 9.1·9.4는 「gpui-kit 0.7이 고정한 `gpui-pre-*` 스냅샷을 따르고, crates.io `gpui`와 GPUI 본가를 따로 추적하지 않는다」로 정해 두었다. 그런데 gpui-kit 1.0.0(2026-12-14)이 `gpui-pre`를 버리고 공식 `gpui =0.3.0`·`gpui_platform =0.3.0` 위로 옮겼다. 즉 gpui-kit을 올리는 것만으로 공식 GPUI를 쓰게 된다.

확인한 사실(2026-12-15, 정비 브랜치 `maint/gpui-kit-1.0`)

| 항목 | 0.7.1(지금) | 1.0.0 |
| --- | --- | --- |
| GPUI | `gpui-pre` 0.3.8(Zed 저장소 스냅샷) | 공식 `gpui` 0.3.0 + `gpui_platform` 0.3.0 |
| import 경로 | `gpui_kit::…`(GPUI 재수출) | 같다(`pub use ::gpui::*`). 코드의 import는 그대로 둔다 |
| `gpui-fast`(Longbridge 포크) | 없음 | 선택 기능이고 기본값은 꺼짐. lockfile·`cargo deny`(all-features)에만 보이고 빌드에는 들지 않는다(`cargo tree -i gpui-fast` 비어 있음) |
| 무시 중인 권고 5건 | `instant`·`paste`·`rustybuzz`·`ttf-parser`·`chrono` | 모두 의존 트리에서 사라짐. 무시 목록을 비울 수 있다 |
| 새 라이선스 | — | BSL-1.0 하나(`xxhash-rust` ← `notify` 9 ← `gpui-component`) |
| `keyscore-app` 컴파일 오류 | — | 라이브러리 18개, 테스트 7개(대부분 기계적) |

깨지는 API(요약, 상세는 Task 계획)

- `App::open_window`와 `gpui_kit::open_window`가 `Task`를 돌려준다. 창이 다음 틱에 열린다. 동기판(`open_window_sync`)은 crate 내부 전용이다. 창이 「즉시 생긴다」고 가정한 흐름(파일 열기의 같은 파일 두 창 막기, 자동 저장 복구, 가져오기, 시작 시 첫 창 → 복구 시트)을 다시 짜야 한다.
- `Element`이면 `IntoElement`가 자동 구현된다. `Window::paint_layer`가 bounds 인수를 없앴다(SP-2가 의지한 그리기 경로라 벤치 재측정 필요).
- `Keystroke::parse`가 `&'static str`만 받는다(동적 문자열은 `parse_with_os`). `unparse`·`KeyContext::new_with_defaults`가 `OperatingSystem`을 받는다. `KeyBinding::load`가 `&App`을 받는다.
- `ScrollWheelEvent` → `ScrollEvent`(`source` 필드 추가).

## 결정된 것(2026-12-15)

gpui-kit을 `=1.0.0`으로 올려 공식 GPUI 0.3.0을 쓴다. import 경로(`gpui_kit::`)는 유지하고 `gpui`를 따로 의존에 적지 않는다. GPUI 문서 기준은 https://gpui.rs/docs/ 와 docs.rs의 `gpui` 0.3이다. 이전은 정비 Task 하나(`maint/gpui-kit-1.0`)로 하고, 프로토콜(계획 → 테스트 → 구현 → 게이트 → 보고 → 적대적 리뷰 → 병합)을 그대로 따른다.

## 남은 결정 1: BSL-1.0

`xxhash-rust`(BSL-1.0, Boost Software License)가 들어온다. OSI·FSF 승인 허용적 라이선스이고, 바이너리 배포에는 고지 의무도 없다(소스 배포 때만 사본 유지).

- A. 허용 목록에 `BSL-1.0`을 더한다.
- B. `deny.toml`의 crate별 예외(`[[licenses.exceptions]]`)로 `xxhash-rust`만 허용한다. 다른 BSL crate는 계속 `cargo deny`가 잡는다.
- C. 받지 않는다. gpui-kit 1.0을 쓸 수 없으므로 이전을 미룬다.

결정: B(2026-12-15, YoungTaek). `deny.toml` `[[licenses.exceptions]]`에 `xxhash-rust`만 연다.

권고: B. MPL-2.0 때와 같은 「좁게 열기」 방침이다(결정 `2026-10-11-license-allowlist.md`). REQ 8.4의 허용 목록 문구에는 「crate별 예외: xxhash-rust(BSL-1.0)」를 덧붙이는 안을 제안한다.

## 남은 결정 2: Ely GPUI Components

REQ 9.4·참고 문헌은 Ely를 「gpui-kit과 같은 `gpui-pre` 스냅샷이라 함께 쓸 수 있다」는 근거로 둔다. Ely는 `gpui-pre 0.3.8`에 고정돼 있어 공식 `gpui` 0.3.0과 같은 창에서 쓸 수 없다. 지금 코드는 Ely를 의존하지 않는다(디자인 참고로만 썼다).

- A. Ely를 「디자인 참고(팔레트·대비)」로만 남기고 의존 후보에서 뺀다.
- B. Ely가 공식 GPUI로 옮길 때까지 보충 컴포넌트가 필요하면 gpui-kit 컴포넌트로 대신한다(A와 같되 REQ에 그 방침을 적는다).

결정: A(2026-12-15, YoungTaek).

권고: A. `NOTICE`의 Ely 항목은 코드에 들지 않으므로 이 Task에서 뺀다.

## REQ 문구 제안(2026-12-15 사람의 요청으로 에이전트가 반영)

| 위치 | 지금 | 제안 |
| --- | --- | --- |
| 1절 | `[GPUI](https://www.gpui.rs/)` | `[GPUI](https://gpui.rs/)`(저장소 https://github.com/zed-industries/gpui) |
| 9.1 표 「UI 프레임워크 + 컴포넌트」 | gpui-kit 0.7, `gpui-pre-*` 0.3.x 묶음, crates.io `gpui` 0.2와 다른 스냅샷 | gpui-kit 1.0(Longbridge, Apache-2.0). 공식 GPUI(`gpui`·`gpui_platform` 0.3, zed-industries/gpui)를 gpui-kit이 고정한 판으로 쓴다. `gpui`를 따로 적지 않는다 |
| 9.1 표 「컴포넌트 참고 2」·9.4 끝 문단 | Ely는 같은 스냅샷이라 함께 쓸 수 있다, GPUI 본가 버전을 따로 추적하지 않는다 | 남은 결정 2의 선택. 「자체 Element는 gpui-kit이 고정한 `gpui` 판의 `Element` API로 작성한다」 |
| 12절 SP-2 항목 | gpui-kit이 고정한 스냅샷 | gpui-kit이 고정한 공식 `gpui` 판 |
| 8.4 | gpui-kit·Ely NOTICE 고지 | gpui-kit·GPUI NOTICE 고지(+ 남은 결정 1의 문구) |
| 참고 문헌 | crates.io gpui 0.2, Zed 저장소 README, gpui-kit v0.7.1, Ely(gpui-pre 0.3.8 고정) | GPUI 저장소 https://github.com/zed-industries/gpui , 문서 https://gpui.rs/docs/ , crates.io gpui 0.3, gpui-kit v1.0.0 |
