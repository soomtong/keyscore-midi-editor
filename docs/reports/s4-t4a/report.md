# Task 보고: S4-T4a 배치 뷰 마우스 선택

- PR: 브랜치 `s4/t4a-clip-mouse-select`
- 계획 파일: docs/reports/s4-t4a/plan.md
- 계획 대비 달라진 점:
  - 더블클릭(클립 위)은 선택을 바꾸지 않고 `clip::Open`만 낸다. 뷰 전환은 키 `Enter`처럼 모드 FSM이 클립 선택을 비우므로, 선택을 먼저 바꾸는 것은 뜻이 없다. 결정 3절 6의 문구를 이에 맞춰 고쳤다(시험 18의 기대도).
  - 계획 시험 20의 「선택 뒤 `shift-l`은 새 기준」은 쓰지 않았다. 마우스 선택은 `set_clip_selection`을 거쳐 기준 칸을 지우는데, 이는 `Cmd+A` 뒤와 같은 기존 경로라 S4-T2c 시험이 이미 고정한다.
  - `ClipSelection::remove`(공개)를 더했다(`Cmd+클릭` 빼기).

## 구현 요약

- `crates/keyscore-app/src/arrangement/mouse.rs`(새 파일): GPUI와 무관한 순수 계산. `anchor_at`(뷰 점 → 내용 위치, 트랙 행 안으로 자름), `band_between`(트랙 행 양끝 포함 × 틱 `[내림, 올림)`), `band_selection`(= `ClipSelection::rubber_band`), `clip_at`, `clips_in_range`, `new_clip_span`(더블클릭 클립 범위), 진행 중 조작 `Gesture`(`Clip`·`Empty`·`Band`·`Cancelled`)와 러버밴드 직사각형.
- `crates/keyscore-app/src/arrangement_mouse.rs`(새 파일): 창 처리기. 누름(클릭·`Cmd`·`Shift`·더블클릭·트랙 아래 빈 자리), 끌기(문턱 3 px 뒤 러버밴드), 뗌(줄이기·해제·밴드 확정), 뷰 변경(누른 채 휠·핀치 뒤 밴드 다시 계산), 취소(`cancel_arrangement_gesture`), 더블클릭 빈 곳의 클립 만들기(`Edit::InsertClip` 하나).
- `crates/keyscore-app/src/arrangement/element.rs`: `on_drag`·`on_release` 콜백과 등록(피아노롤과 같은 방식), prepaint에서 `scene.band`를 채우고 paint에서 그린다.
- `crates/keyscore-app/src/arrangement/mod.rs`: `Inner`에 `gesture`·`last_clicked`, `ArrangementState::drop_gesture`, `ClipSelection::remove`.
- `crates/keyscore-app/src/arrangement/scene.rs`: `Scene::band`.
- `crates/keyscore-app/src/arrangement_window.rs`: 옛 `arrangement_press`(커서만 옮김)를 `arrangement_mouse.rs`의 `arrangement_move_to_cell`로 옮기고, 렌더가 끌기·뗌·뷰 변경을 넘긴다.
- 취소 경로: `edit::CancelDrag` 키 가로채기·Action(`pianoroll_mouse.rs`), 문서 변경(`selection.rs`), 모드·뷰 전환(`window.rs`)이 배치 뷰 조작도 끝낸다.
- 결정 `docs/decisions/2026-12-15-s4-t4-clip-mouse.md`(S4-T4 전체, 에이전트 해석).

## 테스트 결과

~~~
전체 시험(609991f, --no-fail-fast): 3143 통과, 16 실패.
실패 16은 모두 CoreMIDI -304가 나는 MIDI 바이너리다(알려진 동시 실행 실패, HANDOFF):
  keyscore-app review_s2_t5a_r5(6), keyscore-app transport_bar(2), keyscore-midi review_s1_t2_r2(7 + 다시 돈 1)
따로 다시 돌리면 review_s2_t5a_r5 6/6, transport_bar 6/6, review_s1_t2_r2 9/9 통과.
리뷰 1 대응 뒤(f5b20bb): arrangement_mouse_select 17/17, arrangement_mouse_pure 6/6, review_s4_t4a_r1 13/13.
관련 시험(arrangement·arrangement_clip_keys·arrangement_vim·mouse_select 등 S4·S3-T6 묶음)은 609991f에서 통과.
~~~

| 계획의 테스트 # | 실제 테스트 이름 | 상태 |
| --- | --- | --- |
| 1 | `arrangement_mouse_pure::anchor_at_clamps_to_viewport_and_track_rows` | 통과 |
| 2 | `arrangement_mouse_pure::band_between_covers_rows_and_widens_zero_width` | 통과 |
| 3 | `arrangement_mouse_pure::band_selection_takes_every_overlapping_clip_across_tracks` | 통과 |
| 4 | `arrangement_mouse_pure::clips_in_range_and_clip_at` | 통과 |
| 5 | `arrangement_mouse_pure::new_clip_span_is_the_bar_or_the_free_gap_in_it` | 통과 |
| 6 | `arrangement_mouse_pure::band_rect_and_selection_are_independent_of_gpui`(proptest) | 통과 |
| 7 | `arrangement_mouse_select::click_selects_only_that_clip_and_moves_cursor` | 통과 |
| 8 | `click_on_selected_clip_collapses_on_release` | 통과 |
| 9 | `click_on_empty_clears_selection` | 통과 |
| 10 | `cmd_click_toggles_across_tracks` | 통과 |
| 11 | `shift_click_extends_on_the_same_track` | 통과 |
| 12 | `rubber_band_selects_tracks_by_time_live_and_draws_rect` | 통과 |
| 13 | `cmd_rubber_band_adds_to_selection` | 통과 |
| 14 | `rubber_band_from_below_tracks` | 통과 |
| 15 | `escape_cancels_rubber_band_and_restores_selection` | 통과 |
| 16 | `rubber_band_follows_scroll_and_zoom` | 통과 |
| 17 | `document_change_or_view_switch_cancels_band` | 통과 |
| 18 | `double_click_clip_opens_it_in_piano_roll` | 통과 |
| 19 | `double_click_empty_creates_bar_clip_with_one_undo` | 통과 |
| 20 | `mouse_selection_drives_clip_keys` | 통과 |
| 21 | `step_mode_press_only_moves_cursor` | 통과 |
| 22 | `vim_visual_ends_on_press` | 통과 |
| 23 | `wheel_pinch_and_cmd_wheel_zoom_keep_pointer_tick` | 통과 |

실패 확인: 순수 계산 6개는 몸체를 `todo!()`로 둔 판에서 6/6 실패를 본 뒤 채웠다(그때 proptest가 `arrangement_mouse_pure.proptest-regressions`를 남겼다, 지우지 않는다). 창 시험은 구현 전 16/17 실패(`step_mode_press_only_moves_cursor`는 기존 동작이라 통과, 23은 시험 쪽 핀치 폭을 고친 뒤 기존 동작으로 통과).

## 자동 게이트

- [x] fmt
- [x] clippy -D warnings
- [x] test(위 MIDI -304 실패는 따로 통과)
- [x] deny
- [x] 단계별 추가 게이트: `scripts/check-deps.sh` ok, `check-deps.test.sh` 16/16, `bench-check.test.sh` 8/8. 배치 뷰 장면 계산은 `Scene::band` 대입 하나만 늘어 벤치는 다시 재지 않았다

## 알려진 한계

- 드래그 이동·끝 조절·`Alt` 복제는 S4-T4b다. 지금은 클립을 누르고 끌면 아무 일도 없다(이미 선택된 클립을 끌면 뗄 때 줄이지 않는다).
- 러버밴드 자동 스크롤은 없다(피아노롤과 같다).
- 더블클릭 빈 곳의 새 클립은 노트가 없다. 이름·색은 기본값(없음 → 트랙 색)이다.

## 리뷰어에게

- 결정 2절 7(트랙 아래 빈 자리 누름은 커서를 옮기지 않고 러버밴드를 시작)과 3절 4(`Shift+클릭`의 기준)는 에이전트 해석이다.
- `arrangement_press`가 칸을 누를 때 `put_cursor`(`arrangement_cursor_moved`)를 거친다. 예전 S4-T1 경로와 같은 뒤처리인지 본다.
- `cancel_arrangement_gesture`는 피아노롤의 것과 나란히 불린다. 두 뷰 가운데 하나만 조작이 있을 수 있다(조작은 보이는 뷰에서만 시작한다).
- 러버밴드 중 `set_clip_selection`이 모드 FSM `Select`를 내는데, 이것이 `apply_mode_event`에서 조작을 버리지 않는지(모드·뷰가 그대로면 버리지 않는다).

## 리뷰 1 대응

| # | 심각도 | 대응 | 커밋 |
| --- | --- | --- | --- |
| 1 | 차단 | 고침. 클립 위 누름의 칸이 클립 시작보다 앞이면 커서를 클립 시작으로(결정 2절 3 보완). 리뷰 관찰 시험 `obs_click_on_unaligned_clip_leaves_cursor_in_previous_clip`을 `click_on_unaligned_clip_moves_cursor_into_it`로 바꿔 새 동작을 고정 | 423fe07 |
| 2 | 수정 | 고침. `anchor_at`이 행을 트랙 수로 자르지 않는다(인자 `rows` 없앰). 트랙 행 자르기는 `band_between`만 한다. 순수 시험 1의 기대를 고침 | 90aee8d |
| 3 | 수정 | 고침. 이 보고서의 시험 결과·게이트 칸을 채웠다 | 이 커밋 |
| 4 | 제안 | 받아들임. `Cmd`·`Shift`를 쥔 두 번째 누름은 넣기·빼기·넓히기(결정 3절 6 보완). 관찰 시험을 `cmd_double_click_toggles_twice`로 | f5b20bb |
| 5 | 제안 | 받아들임. 기준 없는 빈 곳 `Shift+누름`은 보통 빈 곳 누름(결정 3절 4 보완). 관찰 시험을 `shift_press_on_empty_without_base_is_a_plain_empty_press`로 | f5b20bb |

## 리뷰 2 대응

| # | 심각도 | 대응 | 커밋 |
| --- | --- | --- | --- |
| 1 | 차단 | 고침. 마우스 누름은 배치 뷰 뷰포트를 움직이지 않는다(누름 처리 전 스크롤 자리를 되돌림, `ArrangementState::scroll_position`). 결정 2절 3 보완 | 9f269c5 |
| 2 | 수정 | 고침. 배치 뷰 `view::ZoomIn/ZoomOut/ZoomReset/CenterCursor`와 커서 따라가기(`cursor_moved_quietly`)가 `arrangement_view_changed`를 부른다. 결정 3절 5 문구 보완 | 17e9b3c |
| 3 | 수정 | 고침. 두 점이 모두 트랙 아래면 `band_between`이 `None`(아무것도 고르지 않음). 순수 시험 1과 속성 시험이 이 경우를 본다. 결정 3절 5 보완 | 6ac346f |

리뷰 2 대응 뒤: review_s4_t4a_r2 11/11, review_s4_t4a_r1 13/13, arrangement_mouse_select 17/17, arrangement_mouse_pure 6/6, arrangement 23/23, arrangement_clip_keys 14/14, arrangement_vim 17/17, mouse_select 26/26. clippy·fmt 통과.

## 리뷰 3 대응

| # | 심각도 | 대응 | 커밋 |
| --- | --- | --- | --- |
| 1 | 수정 | 고침. 누를 때의 문서 `revision`을 기억하고, 러버밴드를 다시 계산하려는 때 문서가 바뀌었으면 다시 계산하지 않고 취소한다(선택은 바뀐 문서에 맞춘 그대로). 키 처리기 안의 `put_cursor`가 문서 관찰자보다 먼저 와도 같다 | d94ca98 |
| 2 | 수정 | 고침. `set_current_track`이 배치 뷰를 세로로 따라가게 한 뒤 `arrangement_view_changed`를 부른다(`Tab`, `cursor::FirstTrack/LastTrack`, 트랙 목록 클릭) | e838f09 |

리뷰 3 대응 뒤: review_s4_t4a_r3 10/10, r2 11/11, r1 13/13, arrangement_mouse_select 17/17, arrangement_mouse_pure 6/6, arrangement 23/23, arrangement_clip_keys 14/14, arrangement_vim 17/17, mouse_select 26/26, track_management 14/14. clippy·fmt 통과.

재리뷰가 3회에 닿아 결정 요청 `docs/decisions/2026-12-15-s4-t4a-review-limit.md`를 썼다.

## 리뷰 4(좁은 확인, 결정 `2026-12-15-s4-t4a-review-limit.md` A) 대응

판정 「병합 가능」. 제안 1(`arrangement_view_changed` 주석이 새 호출 경로를 적지 않음)은 받아들여 주석을 고쳤다. review_s4_t4a_r4 8/8.
