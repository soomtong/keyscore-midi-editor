# 적대적 리뷰: S4-T1a 배치 뷰 Element (리뷰 1회차)

- 리뷰어 세션: 구현 세션과 다른 새 서브 에이전트 세션. 구현 컨텍스트를 물려받지 않았다.
- 대상 커밋: `36207a7`(브랜치 `s4/t1a-arrangement-element`, `main...HEAD`의 `crates/` 변경)
- 빌드: `CARGO_TARGET_DIR=target/review`. 깨뜨리기 시험은 `crates/keyscore-app/tests/review_s4_t1a.rs`

## 1. 코드만 읽고 적은 「내가 검사할 것」

`arrangement/{mod,scene,element}.rs`, `arrangement_window.rs`, `pianoroll_window.rs`·`selection.rs`·`window.rs` 변경분을 읽고 시험 파일을 열기 전에 적었다.

1. 뷰를 오갈 때 따라가기가 대칭인가. 피아노롤은 `entered_piano_roll`로 들어올 때 커서를 보이게 한다. 배치 뷰로 들어올 때(피아노롤에서 커서·현재 트랙이 바뀐 뒤 `v`)는 같은 처리가 있는가.
2. `ensure_visible`·`center`의 줄 한계(`clamp_rows`)는 마지막으로 그린 트랙 수(`Inner::rows`)를 쓴다. 트랙이 늘어난 직후(새 트랙, undo) 따라가기가 낡은 수로 잘리지 않는가. `set_size`는 첫 크기에서만 미뤄 둔 요청을 다시 적용한다.
3. 크기를 알기 전 따라가기(`pending`)가 첫 `set_size`에서 트랙 수를 먼저 적은 뒤 적용되는가.
4. 블록 글: 이름·가사가 `shape_line`으로 간다. 파일·SMF에서 온 임의 문자열(줄바꿈)을 받는가. 가사 64자 자르기가 다바이트에서 글자 경계를 지키는가. 숨김 꼬리 노트가 빠지는가.
5. FSM 선택 = 노트 선택 또는 클립 선택. `Cmd+A` → 트랙 삭제·undo, `select::Clear`, 뷰 전환, 모드 전환(`w`처럼 피아노롤로 옮기는 모드)에서 한쪽만 남지 않는가.
6. 트랙이 없는 프로젝트에서 `h l j k ctrl-*`·줌·`Cmd+A`·`Esc`가 패닉 없이 아무것도 하지 않는가.
7. 아주 큰 틱(뷰포트 첫 틱이 u64 끝 근처)에서 `scene::build`의 마디선 반복이 끝나는가.
8. 줌 처리기 나눔: 배치 뷰의 `view::Zoom*`·`CenterCursor`가 피아노롤을 건드리지 않고, 피아노롤에서는 배치 뷰를 건드리지 않는가.
9. 키맵: `Normal > Arrangement`의 `h l j k ctrl-j ctrl-k enter`, `Normal`의 `ctrl-h/l`, `Normal > Selection`의 `escape`가 기본·vim 프리셋 모두에서 배치 뷰 처리기로 가는가.
10. 제품 코드의 `unwrap`/`expect`, 삼킨 에러, `RefCell` 재진입.

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 배치 뷰로 들어올 때 따라가기 | 없음 | 시험 17은 배치 뷰 안에서 움직인 뒤만 본다. 깨짐(시도 1) |
| 2 트랙 수가 바뀐 직후 따라가기 | 없음 | 깨짐(시도 2) |
| 3 첫 그리기 전 `pending` | 일부 | 단위 시험에 없음. 창은 열자마자 배치 뷰를 그려 UI 경로로는 닿기 어렵다 |
| 4 줄바꿈 든 이름·가사 | 없음 | 깨짐(시도 3) |
| 4 다바이트 자르기·숨김 꼬리 | 있음 | `first_bar_lyrics_joins_first_bar_only`. 다바이트는 시도 6에서 따로 확인 |
| 5 선택·FSM 일관성 | 일부 | 시험 18은 트랙 하나 삭제만. 모든 클립이 사라질 때와 undo는 시도 5 |
| 6 트랙 없음 | 단위만 | `moved_tick` 트랙 없음. 창 경로는 시도 4 |
| 7 큰 틱 | 없음 | 시도 7 |
| 8 줌 나눔 | 있음 | 시험 17 |
| 9 vim 프리셋 | 없음 | 코드로 확인: vim.json은 `Normal > Arrangement`에 `shift-*`만 다시 걸고 `h j k l ctrl-*`·`escape`를 건드리지 않는다. 기본 프리셋 바인딩을 상속한다 |
| 10 unwrap/expect | 해당 없음 | 6절 |

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | 배치 뷰 → `v` → 피아노롤에서 `ctrl-l` 40번(커서 40마디) → `v`. 배치 뷰 장면에 커서 막대가 있는가 | 깨짐. 뷰포트 `first_tick` 0, 폭 1048 px(약 11마디). `scene.cursor`가 `None` | `brk_cursor_moved_in_piano_roll_is_visible_after_v` |
| 2 | 트랙 60개, `ctrl-j`로 맨 아래(줄 59) → `track::New`(맨 끝에 넣고 현재 트랙으로). 새 줄 60이 보이는가 | 깨짐. `first_row` 38.91(= 60 − 보이는 21.09줄)에 멈춤. `scene.cursor_row`가 `None` | `brk_new_track_below_last_row_is_followed` |
| 3 | 클립 이름 `"Verse\nTwo"`, 가사 `"반\n짝"`인 프로젝트를 열어 그림 | 깨짐. prepaint의 `shape_line`이 패닉: `text argument should not contain newlines`(gpui-pre `text_system.rs:645` `debug_assert!`) | `brk_newline_in_clip_name_or_lyric_paints` |
| 4 | 트랙 없는 프로젝트에서 `h l j k ctrl-h ctrl-l ctrl-j ctrl-k cmd-a escape`, `ZoomIn`·`CenterCursor`·`ZoomReset` | 못 깨뜨림 | `brk_no_tracks_keys_zoom_click_do_not_panic` |
| 5 | `Cmd+A` → 클립이 든 유일한 트랙 `track::Delete` → `cmd-z`. FSM 선택과 실제 클립 선택이 같은가 | 못 깨뜨림 | `brk_select_all_then_delete_only_clip_track_clears_fsm` |
| 6 | 「가」 70자 가사 + 다음 노트. 64자에서 글자 경계로 자르는가 | 못 깨뜨림 | `brk_first_bar_lyrics_multibyte_truncates_on_char_boundary` |
| 7 | `first_tick` = u64::MAX − 10마디, 커서 u64::MAX − 1마디로 `scene::build` | 못 깨뜨림(끝나고 선 수 유한) | `brk_scene_at_huge_first_tick_terminates` |

실행: `CARGO_TARGET_DIR=target/review cargo test -p keyscore-app --test review_s4_t1a` → 4 통과, 3 실패(시도 1·2·3). 기존 `--test arrangement`(13)·`--test arrangement_ui`(8)는 이 브랜치에서 모두 통과.

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 클립 겹침 없음·노트는 클립 안·채널 1–16 | 아니오 | 이 Task는 문서를 읽기만 한다. 새 `Edit` 경로 없음 |
| 선택은 문서에 있는 클립만 | 아니오 | `selection_document_changed` → `arrangement_document_changed` → `retain_existing`, 뒤이어 `sync_selection_mode`(시도 5) |
| FSM 선택 유무 = 노트 선택 ∨ 클립 선택 | 찾지 못함 | 뷰 전환(`with_view`가 FSM 선택을 비우고 `apply_mode_event`가 클립 선택을 비움), `select::Clear`, 문서 변경 |
| 커서가 움직이면 배치 뷰가 커서를 보인다(계획 「끝의 정의」) | 예 | 시도 1(피아노롤에서 움직이고 `v`), 시도 2(트랙 추가) |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 5.10 배치 뷰 격자, 클립 블록 색(클립 색, 없으면 트랙 색) | 충족 | `arrangement/scene.rs:220` |
| 5.10 클립 이름·첫 소절 가사 | 부분 충족 | `arrangement/element.rs:223-254`. 줄바꿈 든 이름·가사에서 패닉(지적 3) |
| 5.10 `v` 전환, `Enter` 진입, 나올 때 `v` | 충족 | 시험 14 |
| 5.10 표 (없음) 행 `h/l` 클립 경계, `j/k` 트랙, `Ctrl+h/l` 마디, `Ctrl+j/k` 끝 트랙 | 충족 | `arrangement/mod.rs:175-210`, `arrangement_window.rs:76-131`, `pianoroll_window.rs:198-216`. 5.10 표의 `j`/`k` 「위/아래」 순서는 5.7(`j`/`↓`)과 카탈로그(S2-T2)를 따랐다 |
| 5.11 `Tab`은 배치 뷰에서 다음 트랙, 시간 유지 | 충족 | 시험 16 끝 |
| 5.11·결정 2절 커서(트랙, 틱)가 보이게 따라감 | 부분 충족 | 배치 뷰로 들어올 때·트랙이 늘어날 때 따라가지 않음(지적 1·2) |
| 7.4 휠/`Shift+휠` 스크롤, `Cmd+휠`·핀치 가로 줌 | 충족 | `arrangement/element.rs:418-459`, 시험 19 |
| 7.4 클릭 = 그 클립만 선택 | 범위 밖 | S4-T4(7.4 클립 열). 이 Task는 커서만 옮긴다 |
| MS-5 클릭하면 키보드 커서가 그 자리로 | 부분 충족(결정 대기) | `arrangement/mod.rs:215-227`. 「그 자리」를 마디 시작(클립 안이면 클립 시작)으로 스냅한다. 결정 5절 1은 에이전트 해석이고 사람 확인 전이다(지적 5) |
| MS-7 두 손가락 스크롤, 핀치 줌 | 충족 | 시험 19 |
| A13 `Esc`: 선택 있으면 해제, 없으면 아무것도, 뷰 유지 | 충족 | `selection.rs` `select_clear`, 시험 14·18 |
| UI-4 재생 중 재생 헤드 | 충족 | `arrangement/element.rs:289-291`, 시험 21 |
| 단계 게이트: 벤치 트랙 64 × 클립 200 | 충족(보고) | `benches/arrangement.rs`, 기준값 83 µs. 리뷰에서 다시 재지 않았다 |

부분 충족 셋(5.10 글, 5.11 따라가기, MS-5)은 미충족으로 센다. MS-5는 결정 대기라 판정 근거에서 뺀다.

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음. 이 Task는 `keyscore-midi`·엔진 스케줄러를 건드리지 않는다(`git diff main...HEAD -- crates/`로 확인).
- 제품 코드의 `unwrap`/`expect`: 없음.
- 에러가 삼켜지는 곳: `arrangement/element.rs:364` `let _ = label.line.paint(...)`. 주석으로 이유(글꼴 없음이면 블록만)를 적었다. 받아들인다.
- `RefCell` 재진입: prepaint·paint·마우스 처리기 모두 콜백 부르기 전에 빌림을 놓는다. 문제 찾지 못함.
- 패닉 경로: `shape_line`의 `debug_assert!`(지적 3). 디버그 빌드(시험, 개발 실행)에서 창 그리기가 패닉한다.

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 수정 | 피아노롤에서 커서(틱)나 현재 트랙을 바꾼 뒤 `v`로 배치 뷰에 오면 뷰포트가 따라가지 않는다. 재현: 시도 1. 기대: 커서 막대가 보인다(피아노롤의 `entered_piano_roll`과 대칭). 실제: `first_tick` 0 그대로, `scene.cursor` `None`. `apply_mode_event`에 배치 뷰 진입 처리가 없다 | `window.rs:335-338`(진입 처리는 피아노롤뿐), `arrangement_window.rs:69-73` |
| 2 | 수정 | 트랙이 늘어난 직후 따라가기가 마지막으로 그린 트랙 수로 잘려 새 현재 트랙 줄이 화면 밖에 남는다. 재현: 시도 2(트랙 60, `ctrl-j`, `track::New`). 기대: 줄 60이 보인다. 실제: `first_row` 38.91, `cursor_row` `None`. `set_size`는 첫 크기에서만 미뤄 둔 요청을 적용하고 트랙 수가 바뀌어도 다시 따라가지 않는다. vim `o`(`track::NewBelow`)·undo로 트랙이 돌아올 때도 같은 길 | `arrangement/mod.rs:327-349`(`ensure_visible` → `clamp_rows`), `:364-384` |
| 3 | 수정 | 줄바꿈이 든 클립 이름·가사로 창 그리기가 패닉한다(디버그). 이름·가사는 `.ksq`(`ksq.rs:578`, `:649`)와 SMF 가사 메타(`smf/song.rs:427`)에서 검사 없이 들어온다. 재현: 시도 3. 기대: 줄바꿈을 공백 등으로 바꿔 한 줄로 그린다. 실제: `text argument should not contain newlines` 패닉. 릴리스에서는 패닉이 없지만 계약 위반이다 | `arrangement/element.rs:137-152`, `:231-251` |
| 4 | 제안 | 계획 파일의 공개 인터페이스가 구현과 다르다: 계획 `zoom(factor, cursor: Tick)`·`scroll_by(dx, dy, rows)`, 구현 `zoom(factor, (usize, Tick))`·`scroll_by(dx, dy)`. 프로토콜 [1]은 바꿀 때 계획 파일도 고치라고 한다 | `docs/reports/s4-t1a/plan.md` 공개 인터페이스 초안, `arrangement/mod.rs:429`, `:465` |
| 5 | 제안 | MS-5 「클릭하면 키보드 커서가 그 자리로」를 마디 시작으로 스냅하는 해석(결정 5절 1)은 REQ 문구보다 좁다. 결정 문서가 사람 확인 대기이므로 확인을 받을 때 이 항목을 명시해 묻는다 | `arrangement/mod.rs:215-227`, `docs/decisions/2026-12-09-s4-t1-arrangement-view.md` 5절 |
| 6 | 제안 | `preview_cursor_note`의 배치 뷰 분기(`in_arrangement()`)는 Normal이 아닌 모드(Step 등)가 배치 뷰 위에 있을 때도 미리듣기를 끈다. 결정 2절 4는 배치 뷰 커서 이동만 말한다. 그 모드들이 `cursor_moved`를 거치는지 확인하고 의도면 결정에 적는다(리뷰어는 실행으로 확인하지 않았다) | `selection.rs` `preview_cursor_note` |
| 7 | 제안 | 가사 자르기는 `char` 단위라 결합 문자·이모지 ZWJ 열을 가운데서 자를 수 있다. 한글 완성형은 문제없다(시도 6) | `arrangement/mod.rs:255-261` |

## 8. 판정

- [ ] 병합 가능
- [x] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

지적 1·2·3(수정)을 고치고 시도 1·2·3 시험을 PR에 넣어 통과시킨 뒤 재리뷰한다.

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다
- [x] 깨뜨리는 테스트를 실제로 실행했다
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다(`Cargo.lock`·`deny.toml`은 `main`의 정비 병합분. 기존 시험 셋의 전제 수정은 커밋 `a260baf` 본문에 이유가 있다)
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음. `[[bench]]`만 더함)
- [x] 스타일 지적을 적지 않았다
