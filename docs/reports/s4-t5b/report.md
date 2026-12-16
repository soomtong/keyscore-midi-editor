# Task 보고: S4-T5b 클립의 시스템 클립보드와 창 간 붙여넣기

- PR: 브랜치 `s4/t5b-clip-system-clipboard`
- 계획 파일: docs/reports/s4-t5b/plan.md
- 계획 대비 달라진 점:
  - 계획 #3을 `clip_cut_writes_system_clipboard`와 `vim_yank_writes_system_clipboard` 둘로 나눴다(vim 프리셋은 창을 열기 전에 정한다).
  - 계획 #15(창 간 노트)는 새로 쓰지 않았다. S3-T3a의 `note_edit::paste_in_other_window_uses_internal_structure`가 이미 같은 것(가사·피치 오프셋까지 구조 그대로)을 지킨다.
  - 읽어 온 클립에 노트가 하나도 없으면 「클립보드에 노트가 없다」로 거부한다(노트 붙여넣기와 같은 뜻).

## 구현 요약

- `keyscore-app/src/clipboard.rs`:
  - `store_clips(cx, clips, text, midi)`: 클립 클립보드에 두고 시스템 클립보드에 쓴 뒤, 쓴 `changeCount`를 노트 복사와 같은 자리(`ClipboardState.written`)에 기억한다.
  - `export_clips`·`export_clip_project`: 복사한 클립이 있는 트랙마다 트랙 하나(이름·채널·프로그램·뱅크), 가장 이른 시작 = 틱 0, 들리는 노트만, 템포·박자표·조성은 그 자리의 값. SMF Type 0과 텍스트(`Loss::Mismatch`면 뺌).
  - `clip_paste_contents`: 우리가 쓴 그대로면 클립 클립보드, 아니면 SMF → 텍스트 순으로 읽어 클립이 있는 트랙을 행 0, 1, …로(`clips_by_row`). 읽을 형식이 없으면 빈 목록(지금 문구).
  - `paste_contents`(노트): 우리가 쓴 그대로인데 노트 클립보드가 비었으면 Err(클립 복사의 SMF를 노트로 읽지 않는다).
  - `text_project`·`smf_project`로 노트와 클립의 읽기를 함께 쓴다(머리 없는 MML 규칙 그대로).
  - `use_named_pasteboard`가 그 pasteboard와 내부 상태를 비운다(이름 붙은 pasteboard는 프로세스를 넘어 남는다).
- `keyscore-app/src/arrangement_edit.rs`: `copy_clip_refs`가 (트랙, 클립)을 위 트랙·시작 순으로 모아 내보내고, 빠진 형식을 상태줄에 알린다. `clip_paste`가 `clip_paste_contents`를 쓰고 읽기 오류를 「붙여넣기: 이유」로 알린다. 그 뒤의 놓기(`plan_place`, 트랙 모자람 거부, 밀기)는 그대로다.

## 테스트 결과

| 계획의 테스트 # | 실제 테스트 이름 | 상태 |
| --- | --- | --- |
| 1 | `clip_copy_writes_smf_and_text_to_system_clipboard` | 통과 |
| 2 | `clip_copy_leaves_hidden_notes_out_of_system_clipboard` | 통과 |
| 3 | `clip_cut_writes_system_clipboard`, `vim_yank_writes_system_clipboard` | 통과 |
| 4 | `own_clip_copy_pastes_internal_structure_in_arrangement` | 통과 |
| 5 | `clip_copy_then_piano_roll_paste_uses_note_clipboard` | 통과 |
| 6 | `clip_copy_without_note_copy_piano_roll_paste_says_empty` | 통과 |
| 7 | `external_smf_pastes_as_clips_from_current_track` | 통과 |
| 8 | `external_text_with_tracks_pastes_as_clips` | 통과 |
| 9 | `external_headerless_mml_pastes_one_clip` | 통과 |
| 10 | `external_paste_with_too_few_tracks_is_refused` | 통과 |
| 11 | `external_paste_pushes_overlapping_clips` | 통과 |
| 12 | `external_unreadable_text_reports_reason` | 통과 |
| 13 | `external_empty_board_says_clip_clipboard_empty` | 통과 |
| 14 | `clips_copied_in_one_window_paste_in_another` | 통과 |
| 15 | (기존) `note_edit::paste_in_other_window_uses_internal_structure` | 통과 |
| 16 | `named_pasteboard_starts_empty` | 통과 |

모두 `tests/clip_system_clipboard.rs`. 뼈대(`todo!()`)에서 15개 모두 실패를 확인한 뒤 구현했다. 클립보드·복사 키를 쓰는 기존 시험 바이너리 48개(606개)는 고치지 않고 통과한다.

## 자동 게이트

- [x] fmt
- [x] clippy -D warnings
- [x] test: `cargo test --workspace --no-fail-fast` 3297 통과, 24 실패. 실패는 모두 `MIDIClientCreate` `-304`·`-2`(mouse_drag_preview, port_mapping, review_s2_t5c_r2, review_s2_t6e_r2, transport_bar, keyscore-midi os_ports). 따로 다시 돌리면 모두 통과(review_s2_t5c_r2·review_s2_t6e_r2는 따로 돌려도 `-304`가 한 번 더 나서 `--test-threads=1`로 15/15·6/6)
- [x] deny
- [x] `scripts/check-deps.sh`

## 알려진 한계

- 피아노롤은 클립 복사 내용을 노트로 붙이지 않는다(승인된 4절 9). 클립만 복사한 뒤 피아노롤에서 붙이면 「노트 클립보드가 비어 있다」.
- 클립 이름·색, 숨긴 노트는 다른 앱(그리고 다른 KeyScore 프로세스)으로 가지 않는다. SMF·텍스트로 나를 수 없다.
- 다른 앱 SMF의 클립 나눔은 SMF 가져오기(IO-2)가 정한 그대로다. 트랙마다 클립 하나가 아닐 수 있다.

## 리뷰어에게

- `changeCount` 하나를 노트·클립 복사가 함께 쓴다. 노트 복사 → 클립 복사 → 피아노롤 붙여넣기가 앞서 복사한 노트를 붙이는지, 클립 복사 → 다른 앱 → 배치 뷰가 다른 앱 내용을 읽는지 본다.
- `use_named_pasteboard`가 비우는 것이 기존 시험의 가정을 바꾸지 않는지(같은 이름을 한 시험 안에서 두 번 부르는 곳).
- 다른 앱 텍스트에 노트 없는 트랙(빈 `@track`)이 섞일 때 행 번호가 클립 있는 트랙만 세는 규칙(4절 3)이 맞는지.
