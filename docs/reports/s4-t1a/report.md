# Task 보고: S4-T1a 배치 뷰 Element

- PR: 브랜치 `s4/t1a-arrangement-element`
- 계획 파일: `docs/reports/s4-t1a/plan.md`
- 결정: `docs/decisions/2026-12-09-s4-t1-arrangement-view.md`(에이전트 해석)
- 계획 대비 달라진 점
  - `ClipSelection::in_track`을 더했다(계획 파일 고침). 처음 구현(`(트랙, 클립)` `BTreeSet`)은 전부 선택한 벤치에서 556 µs라 트랙마다 정렬한 목록으로 바꿨다(83 µs).
  - 시험 16의 「미리듣기 없음」은 시험하지 않았다(아래 「계획에 있었지만 쓰지 않은 테스트」).

## 구현 요약

- `src/arrangement/mod.rs`: `Viewport`(x·y·`cell_at`), `ClipSelection`(트랙마다 정렬 `ClipId` 목록, `all`·`retain_existing`), `ArrangementMove`·`moved_tick`(클립 경계·마디), `click_tick`(마디 시작, 클립 안이면 클립 시작까지), `first_bar_lyrics`, `ArrangementState`(`Rc<RefCell>`: 뷰포트, 선택, 장면, 크기 모를 때 미뤄 둔 따라가기, 시험용 그린 수·글).
- `src/arrangement/scene.rs`: 순수 `build` — 보이는 트랙 줄, 마디선(박 간격 8 px 이상이면 박 선), 클립 블록(색 = 클립 색 또는 트랙 색, 선택·커서 클립 표시), 글 자리(보이는 폭 24 px 이상, 줄 32 px 이상이면 가사 줄), 커서 줄·2 px 막대, 재생 헤드.
- `src/arrangement/element.rs`: `paint_layer` 하나 안에서 그린다. 글은 prepaint에서 `shape_line`, paint에서 블록 사각형으로 잘라 그린다. 누름·휠(`Shift` 가로, `Cmd` 줌)·핀치.
- `src/arrangement_window.rs`: 커서 = (현재 트랙 줄, 피아노롤 커서 틱). `cursor::PrevClipBoundary/NextClipBoundary/TrackUp/TrackDown` 처리기(카운트 반복), `arrangement_cursor_moved`(묶음 끊기, 오퍼레이터 비움, 따라가기), 클릭, `Cmd+A`, 문서 변경 때 선택 정리, 그리기.
- 기존 파일: `pianoroll_window.rs` — 배치 뷰 처리기 연결, `cursor::PrevBar/NextBar`와 `view::Zoom*`·`CenterCursor`를 뷰에 따라 나눔. `selection.rs` — `select::All` 배치 뷰 분기, `select::Clear`가 클립 선택도 지움, FSM 선택 = 노트 선택 또는 클립 선택, 배치 뷰에서 시간 커서가 움직이면 배치 뷰가 따라가고 노트 미리듣기 안 함. `window.rs` — 자리표시자를 Element로, 뷰 전환이 클립 선택도 비움, 배치 뷰에서 현재 트랙이 바뀌면 따라감.
- `benches/arrangement.rs`(`arrangement/scene_64x200`), `benches/baseline.json`.
- 기존 시험 셋의 전제를 고쳤다(커밋 a260baf 본문): `review_s3_t2`(배치 뷰 `Cmd+A`), `review_s3_t1_r2`(배치 뷰 `cmd-=`가 피아노롤을 줌하던 것), `review_s2_t6f_r3`(`main-view` 둘레 여백).

## 테스트 결과

~~~
cargo test -p keyscore-app --test arrangement: 13 passed
cargo test -p keyscore-app --test arrangement_ui: 8 passed
cargo bench -p keyscore-app --bench arrangement: arrangement/scene_64x200 83.4 µs(전부 선택, 1600 × 1024 px에 64 × 200 블록 모두 보임). 선택이 비면 47.6 µs
전체 시험(정비 병합 전, 기준 a260baf 이전 수정 상태): 2854 passed, 4 failed, 2 ignored
  - 셋은 전제가 바뀐 기존 시험(고쳐 a260baf), 하나는 keyscore-midi review_s3_t8_r3 타이밍 시험(혼자 두 번 중 한 번 통과, 이 Task는 midi를 건드리지 않음)
전체 시험(정비 병합 후): 아래 「자동 게이트」
~~~

| 계획의 테스트 # | 실제 테스트 이름 | 상태 |
| --- | --- | --- |
| 1 | `scene_rows_follow_tracks_and_viewport` | 통과 |
| 2 | `scene_clip_rects_match_ticks_and_rows` | 통과 |
| 3 | `scene_clip_color_falls_back_to_track_color` | 통과 |
| 4 | `scene_marks_selected_and_current_clip` | 통과 |
| 5 | `scene_bar_lines_and_beats_when_wide` | 통과 |
| 6 | `scene_cursor_and_playhead_positions` | 통과 |
| 7 | `scene_labels_only_for_wide_clips` | 통과 |
| 8 | `scene_degenerate_viewport_is_empty` | 통과 |
| 9 | `first_bar_lyrics_joins_first_bar_only` | 통과 |
| 10 | `moved_tick_steps_over_clip_boundaries` | 통과 |
| 11 | `click_tick_snaps_to_bar_within_clip` | 통과 |
| 12 | `clip_selection_all_and_retain_existing` | 통과 |
| 13 | `viewport_cell_at_maps_rows_and_ticks` | 통과 |
| 14 | `arrangement_v_enter_esc_transitions` | 통과 |
| 15 | `arrangement_paints_clips_with_names_and_lyrics` | 통과 |
| 16 | `arrangement_keys_move_cursor_and_follow` | 통과 |
| 17 | `arrangement_zoom_keys_do_not_touch_piano_roll` | 통과 |
| 18 | `arrangement_select_all_and_escape` | 통과 |
| 19 | `arrangement_wheel_scrolls_and_pinch_zooms` | 통과 |
| 20 | `arrangement_click_moves_cursor` | 통과 |
| 21 | `arrangement_playhead_follows_transport` | 통과 |
| 22 | `arrangement/scene_64x200` | 83.4 µs, 기준값 등록 |

계획에 있었지만 쓰지 않은 테스트와 이유: 시험 16의 「배치 뷰 커서 이동은 미리듣기 없음」. 미리듣기를 보려면 CoreMIDI 수신기가 필요해 이 파일의 다른 시험보다 무겁다. 코드로는 `preview_cursor_note`가 배치 뷰에서 바로 돌아가고, 배치 뷰 처리기(`arrangement_move`, `arrangement_track_by`)는 미리듣기 길을 부르지 않는다.

## 자동 게이트

- [x] fmt
- [x] clippy -D warnings
- [x] test: 리뷰 3 수정 뒤(`1b5b69f`) `cargo test --workspace --no-fail-fast` 2876 passed, 0 failed, 2 ignored
- [x] deny(정비 브랜치 `maint/advisories-2026-12-09`를 `main`에 병합한 뒤 통과. 권고 DB가 새로 받은 권고라 이 Task와 따로 고쳤다: `docs/reports/maint/advisories-2026-12-09.md`)
- [x] check-deps, check-deps.test, bench-check.test
- [ ] 단계별 추가 게이트: 벤치(트랙 64 × 클립 200) 기준값 83402 ns 등록. `scripts/bench-check.py` 전체 비교는 리뷰 뒤 병합 전에 돌린다

## 알려진 한계

- 배치 뷰 Step 모드는 지금의 글 표시 그대로다(S4-T1b).
- 우클릭 마크 메뉴, `transport::PlayFromCursor`의 배치 뷰 커서는 S4-T1b.
- 트랙 머리(이름 칸)는 없다. 왼쪽 트랙 목록 패널과 줄 높이가 맞지 않는다(목록은 줄마다 높이가 다르다). 맞추기는 이후 UI 손질 Task 후보.
- 블록 글은 `TextRun` 하나로 잡아 이름이 길면 블록 끝에서 잘린다(말줄임 없음). 줄바꿈은 공백으로 바꿔 한 줄로 그린다.
- 첫 소절 가사 64자 자르기는 `char` 단위라 결합 문자·이모지 ZWJ 열을 가운데서 자를 수 있다(리뷰 1 제안 7). 한글 완성형은 문제없다.
- `Cmd+A`는 Step 모드 배치 뷰에서도 클립을 고른다(피아노롤 Step에서 노트를 고르던 것과 같은 태도).

## 리뷰어에게

- 커서 틱을 피아노롤과 공유하는 해석(결정 2절 1)이 맞는지, 그 결과 피아노롤의 `Cmd+←→`·마크 같은 시간 이동 키가 배치 뷰에서 그대로 쓰이는 것이 문제를 만드는지 본다(`selection.rs` `cursor_moved_quietly`의 배치 뷰 분기).
- FSM 선택 = 노트 선택 또는 클립 선택(`sync_selection_mode`). 한쪽만 남는 경로가 있는지(뷰 전환, `select::Clear`, 문서 변경).
- `ArrangementState`의 크기 모를 때 미뤄 둔 따라가기(`pending`)와 `set_size` 순서.
- 글 그리기를 `paint_layer` 안에서 블록마다 `with_content_mask`로 감싼다. 레이어 안의 마스크가 실제로 자르는지는 헤드리스 시험이 보지 못한다(실제 창 확인 필요).

## 리뷰 대응

- 리뷰 1(수정 후 재리뷰): 지적 1 `6afdebd`, 지적 2 `ff5e440`, 지적 3 `f2e1b50`, 제안 4–7 `00a7021`.
- 리뷰 2(수정 후 재리뷰): 지적 1–3을 `783f9a3` 하나로 고쳤다. 길마다 따라가기를 부르던 것을 그리는 자리(`Inner::observe_cursor`)로 모았다. 그릴 때 커서(줄, 틱)가 마지막 그리기와 다르면 지금 크기로 따라가고, 배치 뷰에 다시 들어오면(`follow_on_next_paint`) 커서가 같아도 다음 그리기의 크기로 따라간다.

따라가기 경로 목록(리뷰 2 제안 4)과 그 시험

| 경로 | 무엇이 바뀌나 | 시험 |
| --- | --- | --- |
| 배치 뷰 키(`h l j k`, `Ctrl+…`, `Tab`) | 줄·틱 | `arrangement_keys_move_cursor_and_follow` |
| 클릭 | 줄·틱 | `arrangement_click_moves_cursor` |
| 피아노롤에서 움직이고 `v`/`Enter` 복귀 | 줄·틱 | `review_s4_t1a::brk_cursor_moved_in_piano_roll_is_visible_after_v` |
| 숨어 있는 동안 주 뷰 폭이 바뀜 | 크기 | `review_s4_t1a_r2::brk2_follow_on_v_uses_current_width` |
| 배치 뷰 Step 입력 뒤 Normal | 틱 | `review_s4_t1a_r2::brk2_cursor_after_step_input_in_arrangement_is_visible` |
| 새 트랙(`track::New`) | 줄·트랙 수 | `review_s4_t1a::brk_new_track_below_last_row_is_followed` |
| 트랙 순서 바꾸기·위 트랙 삽입·undo | 줄(같은 트랙 id) | `review_s4_t1a_r2::brk2_moving_current_track_down_is_followed`, `arrangement_follows_cursor_changes_but_not_unrelated_edits` |
| 커서와 상관없는 편집·휠 스크롤 | 없음(되돌리지 않음) | `arrangement_follows_cursor_changes_but_not_unrelated_edits` |
| 줌·가운데 맞추기 키 | 배율 | `arrangement_zoom_keys_do_not_touch_piano_roll` |
- 리뷰 3(수정 후 재리뷰, 상한): 지적 2 `01d5d38`, 제안 1 `1b5b69f`. 결정 요청 `docs/decisions/2026-12-09-s4-t1a-review-limit.md`(추천 A: 좁은 확인 1회).
- 벤치(`scripts/bench-check.py`, 리뷰 3 수정 뒤): `arrangement/scene_64x200` 82.8 µs(기준 83.4, -0.7%), `pianoroll/scene_10k_notes` -10.5%, 나머지 ±5% 안. `ksq/read_100k_notes`만 +11.2%로 걸렸으나 이 브랜치는 `keyscore-core`를 바꾸지 않았고, 따로 두 번 돌리면 14.84·14.79 ms(기준 15.50, -4%)라 잡음으로 본다.
