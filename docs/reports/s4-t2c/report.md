# Task 보고: S4-T2c 배치 뷰 클립 키

- PR: 로컬 브랜치 `s4/t2c-arrangement-clip-keys`
- 계획 파일: docs/reports/s4-t2c/plan.md
- 계획 대비 달라진 점
  - 기존 시험 둘의 기대값을 바꿨다(지우지 않음).
    - `tests/clipboard_notes.rs`의 `plan_duplicate_offset_is_exact_span`은 `plan_duplicate_offset_rounds_up_to_steps`가 됐다. 결정 B가 계획에 적힌 변경이다(2820 → 2880, 함수에 `step` 인자).
    - `tests/note_edit.rs`의 `arrangement_view_edit_keys_do_not_change_document`은 `arrangement_view_edit_keys_edit_clips_not_notes`가 됐다. 옛 시험은 「배치 뷰 편집은 아직 없다」는 한계를 고정했고, 이 Task가 그 한계를 푼다. 새 시험은 노트 클립보드를 건드리지 않고 커서 클립을 지우는지 본다.
  - 연속 키 묶음: 클립 키 여덟 가지(`clip::*`)를 `is_coalescing_action`에 더했다. 키 관찰이 다른 키마다 히스토리를 끊기 때문이다.
  - 시험 파일은 `use_named_pasteboard`로 사람의 클립보드를 덮지 않는다.

## 구현 요약

- `src/arrangement_edit.rs`(새 파일): 대상 고르기(선택, 없으면 커서 클립), core `arrange` 계획 적용, 실패하면 상태줄.
  - `clip::*` 처리기 여덟. 밀기는 커서가 따라가고, 트랙 옮기기는 선택과 현재 트랙이 따라가며 「채널 n → m」·「포트 a → b」를 알린다. 트림 뒤 커서가 클립 밖이면 클립 시작으로.
  - `select::Extend*` 넷: 기준 칸 ↔ 커서 칸 사각형의 러버밴드 선택(`ClipSelection::rubber_band`). 기준 칸은 `ArrangementState`의 `extend`에 두고, 커서가 마지막 확장 칸을 벗어났거나 밖에서 선택을 바꾸면(`set_clip_selection`, `select::Clear`) 끊는다.
  - `ClipKey`: `edit::Delete/Cut/Copy/Paste(Before/After)/Duplicate/Repeat/Split/Join` 처리기 첫 줄이 `clip_key`를 불러 배치 뷰면 클립 단위로 처리한다(입력란 포커스·피아노롤은 원래 경로).
  - 붙여넣기·복제는 `plan_place`·`plan_duplicate` 뒤 놓인 자리(트랙, 시작)로 새 클립을 찾아 선택한다.
  - 합치기는 선택이 둘 이상이면 선택, 아니면 커서 클립. 트랙마다 하나씩 고른 경우의 문구(결정 5절 8).
- `src/clipboard.rs`: 클립 클립보드 `ClipBoardState`(앱 전역, 시스템 클립보드에 쓰지 않음) `store_clips`·`clip_contents`.
- `src/pianoroll/edit.rs`: `duplicate_offset(notes, step)`·`plan_duplicate(..., step)` B. 처리기는 피아노롤 Step 길이를 넘긴다.
- 결정 `2026-12-11-s4-t2-clip-operations.md` 5절(앱 세부, 에이전트 해석, 사람 확인 대기).

## 테스트 결과

~~~
cargo test -p keyscore-app --test arrangement_clip_keys: 14 passed
cargo test -p keyscore-app --test clipboard_notes: 7 passed
cargo test -p keyscore-app --test note_edit: 10 passed
cargo test -p keyscore-app --no-fail-fast(fb96539, note_edit 고치기 전): 1911 passed, 3 failed
  (note_edit 1은 위에서 고침, review_s2_t6d_r3 2는 MIDI -304로 따로 6 통과)
~~~

구현 전 실패 확인: 시험 커밋 6ad9c4b에서 14개 모두 실패(처리기가 없어 문서가 그대로이거나 「아직 없다」 문구).

| 계획의 테스트 # | 실제 테스트 이름 | 상태 |
| --- | --- | --- |
| 1 | `alt_l_and_alt_h_nudge_cursor_clip_by_a_bar_and_cursor_follows` | 통과 |
| 2 | `alt_keys_move_every_selected_clip_and_reject_overlap_with_message` | 통과 |
| 3 | `alt_j_moves_clip_down_and_warns_on_channel_change` | 통과 |
| 4 | `alt_shift_trims_end_and_restores_hidden_notes`, `ctrl_alt_trims_start` | 통과 |
| 5 | `shift_l_and_shift_j_extend_selection_as_rubber_band` | 통과 |
| 6 | `delete_and_x_remove_selected_or_cursor_clip_without_pulling` | 통과 |
| 7 | `copy_paste_places_clips_at_cursor_and_ripples_overlaps`, `cut_then_paste_moves_clips`, `paste_without_clip_clipboard_says_so` | 통과 |
| 8 | `cmd_d_and_r_duplicate_after_selection_and_select_copies` | 통과 |
| 9 | `slash_splits_cursor_clip_and_cmd_j_joins_back` | 통과 |
| 10 | `repeated_alt_l_is_one_undo` | 통과 |
| 11 | `note_and_clip_clipboards_are_separate` | 통과 |
| 12 | `plan_duplicate_offset_rounds_up_to_steps` | 통과 |

## 자동 게이트

- [x] `cargo fmt --all -- --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo test --workspace --no-fail-fast`(f1e86ad): 2966 passed, 12 failed, 2 ignored. 실패 12는 모두 MIDI `-304`(`review_s2_t6d_r3` 2 + 자식, `os_ports` 6, `virtual_port_shared` 1)와 부하 아래 루프 끝 시험 1(`review_s3_t8_r3`). 따로 다시 돌리니 `review_s2_t6d_r3` 6·`os_ports` 6·`review_s3_t8_r3` 3·`virtual_port_shared` 1 통과
- [x] `cargo deny check` ok, `check-deps.sh` ok, `check-deps.test.sh` 16, `bench-check.test.sh` 8
- [x] 벤치 10% 회귀: 통과(모두 +6.2% 이하)

## 알려진 한계

- `.`(`edit::RepeatLast`)은 배치 뷰 클립 키를 되풀이하지 않는다(`remember_edit`을 부르지 않음). 배치 뷰 vim 세부와 함께 S4-T2d.
- vim `p`·`P`는 배치 뷰에서 같은 붙여넣기(커서 자리)다(결정 5절 4).
- `Shift+이동`이 움직일 경계가 없으면(마지막 클립 끝 뒤) 커서도 선택도 그대로다.
- 클립 클립보드는 앱 안 전역이고 시스템 클립보드·다른 앱으로는 나가지 않는다(S4-T5).
- 실제 창의 키 감각(키 반복 속도에서의 undo 묶음, 경고 문구 길이)은 사람이 볼 항목.

## 리뷰어에게

- `clip_key`가 `edit_allowed`보다 먼저 돌기 때문에 입력란 포커스 처리(`text_input_focused`)가 두 곳에 있다. 메뉴로 온 동작도 같은 경로인지.
- `extend_selection`의 기준 칸 끊기 조건(커서가 마지막 확장 칸과 같은가)과 선택을 바꾸는 다른 길(마우스 클릭, 문서 변경의 `retain_existing`, undo).
- 트랙 옮기기 뒤 선택 다시 만들기와 현재 트랙 따라가기(커서 클립이 대상일 때만).
- `apply_placement`가 놓인 클립을 (트랙, 시작)으로 찾는 것.
- 피아노롤 `duplicate_offset`의 `step == 0` 분기.

## 리뷰 1 대응(판정 「수정 후 재리뷰」)

| # | 구분 | 내용 | 대응 |
| --- | --- | --- | --- |
| 1 | 지적 | 나갔다 같은 칸에 돌아오면 옛 기준 칸이 살아남 | 수식키 없는 모든 커서 이동(`cursor_moved_quietly(false)`)이 배치 뷰 기준 칸도 지운다. `brk_plain_move_away_and_back_keeps_old_extend_anchor`, `brk_plain_track_move_and_back_keeps_old_extend_anchor` 통과 |
| 2 | 지적 | 뷰 전환으로 선택은 비어도 기준 칸이 남음 | 모드 전환에서 선택이 비면 기준 칸도 끊는다. `brk_view_round_trip_clears_selection_but_keeps_extend_anchor` 통과 |
| 3 | 지적 | 배치 뷰의 남은 편집에 「아직 없다」 문구 | 「배치 뷰에서는 이 편집을 쓸 수 없다(클립은 x·Cmd+X/C/V/D·r·/·Cmd+J·Alt 조합으로, 노트는 v로 피아노롤에서 편집한다)」로. `brk_unrouted_edit_in_arrangement_says_clip_editing_is_missing` 통과 |
| 4 | 제안 | `Cmd+D` 뒤 `r`의 묶음이 뷰마다 다름 | 의도. 결정 5절 6에 이유를 적음 |
| 5 | 제안 | 같은 채널 쌍 경고가 되풀이됨 | 같은 문구는 한 번만. 리뷰 시험 `rev_move_warning_repeats_same_channel_pair`의 기대값을 새 동작으로 고침(주석에 적음) |
| 6 | 제안 | Step·Play 모드에서도 클립 키가 동작 | 유지. 피아노롤의 노트 편집도 모드를 보지 않고(`edit_allowed`는 뷰만 본다) 재생 중 편집은 DAW 관례다. Step 중 편집 키는 Step 입력의 키맵이 먼저 받는다 |
| - | 범위 밖 | vim 프리셋의 `shift-h/l/k`가 배치 뷰에서 `note::*` | S4-T2d |

## 리뷰 2 대응(판정 「수정 후 재리뷰」)

| # | 구분 | 내용 | 대응 |
| --- | --- | --- | --- |
| 1 | 지적 | 커서 이동을 거치지 않는 트랙 바꾸기(`Tab`, `Ctrl+j/k`, 트랙 목록 클릭)가 기준 칸을 남김 | `set_current_track`에서 트랙이 바뀌면 기준 칸을 끊는다. `brk_tab_round_trip_keeps_old_extend_anchor`, `brk_last_first_track_round_trip_keeps_old_extend_anchor` 통과 |
| 2 | 제안 | 결정 5절 7 문구가 「다른 쌍마다」 | 「다른 문구마다 한 번씩」으로 고침 |
| - | 관찰 | 리뷰 1 시험의 원래 기대값이 이력에 없음 | 맞다. 리뷰 1 시험을 커밋하기 전에 기대값을 고쳤다. 원래 기대값(「채널 1 → 2; 채널 1 → 2」)은 `review-1.md`와 이 보고서 리뷰 1 대응 표에 남아 있다. 다음부터는 리뷰 시험을 받은 그대로 먼저 커밋한다 |

## 리뷰 3 대응(판정 「수정 후 재리뷰」, 재리뷰 상한 도달)

| # | 구분 | 내용 | 대응 |
| --- | --- | --- | --- |
| 1 | 지적 | undo가 기준 칸의 트랙을 없애도 기준 칸이 남아 다음 넓히기가 선택을 갱신하지 않음 | `extend_selection`이 기준 칸의 트랙이 없으면 낡은 기준으로 보고 지금 칸에서 다시 시작한다. `brk_undo_removing_anchor_track_freezes_next_extend`, `brk_undo_removing_anchor_track_drops_first_extend_step` 통과 |
| - | 관찰 | 커서가 실제로 움직이지 않는 이동(마지막 트랙의 `Ctrl+j`·`Tab`, 경계 없는 `l`)의 기준 칸 처리가 키마다 다름 | 결정 위반 아님(리뷰어 판단과 같음). 기록만 |
| - | 관찰 | vim 프리셋 `shift-h/l/k` | S4-T2d |

재리뷰가 3회에 닿아 결정 요청 `docs/decisions/2026-12-11-s4-t2c-review-limit.md`를 썼다.

## 좁은 확인 리뷰(결정 `2026-12-11-s4-t2c-review-limit.md` A)

판정 「병합 가능」(`review-4.md`, 시험 `review_s4_t2c_r4.rs` 9개 모두 `rev_`). 범위 밖 관찰: 결정 5절 1은 문서 변경(undo/redo, 트랙 순서 바꾸기)이 기준 칸을 끊는지 정하지 않는다. 지금은 기준 트랙이 남아 있으면 이어지고 사각형은 지금 행 순서로 계산한다. 사람 확인 항목으로 HANDOFF에 적는다.

1회차 수정 뒤 앱 시험 전체(662c666): 1929 passed, 1 failed(`review_s2_t5a_r3` 메트로놈 타이밍, 리뷰어 빌드와 겹친 부하. 따로 10 통과).
