# Task 계획: S4-T2c 배치 뷰 클립 키

- 브랜치: `s4/t2c-arrangement-clip-keys`
- 관련 REQ: 5.10(배치 뷰 키 표와 목록), 7.5(`Cmd+X/C/V/D`), SEQ-2
- 선행 Task: S4-T2b(병합 bceb289, core `arrange`)
- 관련 결정: `docs/decisions/2026-12-11-s4-t2-clip-operations.md` 4절(사람 승인)·5절(이 Task의 에이전트 해석), `2026-10-26-duplicate-offset-grid.md` B
- 관련 스파이크: 없음

## 끝의 정의 (내 말로)

배치 뷰에서 5.10 표의 클립 키가 동작한다. 키 처리기는 대상(선택 클립, 없으면 커서 클립)을 고르고 core `arrange` 계획을 한 undo 단위로 적용하며, 실패하면 아무것도 바꾸지 않고 상태줄에 이유를 남긴다.

1. `Alt+h/l` 밀기, `Alt+j/k` 트랙 옮기기(채널·포트가 다르면 상태줄 「채널 n → m」), `Alt+Shift+h/l` 끝 트림, `Alt+Ctrl+h/l` 시작 트림. 커서는 커서 클립을 따라간다(5절 2).
2. `Shift+h/l/j/k`: 기준 칸 ↔ 커서 칸 사각형과 겹치는 클립이 선택(러버밴드와 같은 선택, 5절 1).
3. `Delete`·`x`·`Shift+x`·`Cmd+X`·`Cmd+C`·`Cmd+V`(`p`·`P` 포함)·`Cmd+D`·`r`·`/`·`Cmd+J`가 클립 단위. 클립 클립보드는 노트 클립보드와 따로(앱 전역, 창 간 공유는 S4-T5). 붙인·복제한 클립이 새 선택.
4. 연속한 같은 키(밀기·트림·복제·반복)는 undo 하나로 묶는다(피아노롤과 같은 묶음 규칙).
5. 피아노롤 `duplicate_offset`을 B로(한 스텝 = Step 길이).

## 테스트 목록 (먼저 쓴다)

`crates/keyscore-app/tests/arrangement_clip_keys.rs`(테이블 UI 시험):

1. `alt_l_and_alt_h_nudge_cursor_clip_by_a_bar_and_cursor_follows`
2. `alt_keys_move_every_selected_clip_and_reject_overlap_with_message`
3. `alt_j_moves_clip_down_and_warns_on_channel_change`
4. `alt_shift_trims_end_and_restores_hidden_notes`, `ctrl_alt_trims_start`
5. `shift_l_and_shift_j_extend_selection_as_rubber_band`
6. `delete_and_x_remove_selected_or_cursor_clip_without_pulling`
7. `copy_paste_places_clips_at_cursor_and_ripples_overlaps`, `cut_then_paste_moves_clips`, `paste_without_clip_clipboard_says_so`
8. `cmd_d_and_r_duplicate_after_selection_and_select_copies`
9. `slash_splits_cursor_clip_and_cmd_j_joins_back`
10. `repeated_alt_l_is_one_undo`
11. `note_and_clip_clipboards_are_separate`
12. 피아노롤: `tests/clipboard_notes.rs`의 복제 간격 기대값을 B로(2820 → 2880 등).

## 위험

- `edit::*` 처리기는 피아노롤과 공유한다. 배치 분기를 `edit_allowed` 앞에 두어 피아노롤 경로를 바꾸지 않는다.
- `MoveClipToTrack`은 선택의 트랙 키를 바꾼다. 선택을 다시 만든다.
