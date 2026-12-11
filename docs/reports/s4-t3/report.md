# Task 보고: S4-T3 트랙 관리와 `Tab` 트랙 이동

- PR: 브랜치 `s4/t3-track-management`
- 계획 파일: docs/reports/s4-t3/plan.md
- 계획 대비 달라진 점: 시험 14(`tab_scrolls_piano_roll_to_moved_pitch`)를 구현 중 더했다(계획 표에 반영). `DRUM_CHANNEL`을 `track_list.rs`의 사적 상수에서 `tracks.rs`의 공개 상수로 옮겼다. 그 밖의 인터페이스는 계획대로다.

## 구현 요약

- `crates/keyscore-app/src/tracks.rs`: `DRUM_CHANNEL`(10)을 공개하고 `lowest_free_channel`이 10을 고르지 않는다. 10을 뺀 15채널이 다 차면 `None`(호출자가 채널 1 + 포트 권고).
- `crates/keyscore-app/src/track_list.rs`: 15채널 포화 메시지 문구를 「드럼 10번 제외」로. `track::Next/Prev`가 `tab_to_track`을 거친다. 트랙이 실제로 바뀌었을 때만 커서 음높이를 목적지 트랙의 마지막 편집 음높이(없으면 C4)로 옮기고 피아노롤 뷰포트를 커서 행에 맞춘다. 틱은 건드리지 않는다.
- `crates/keyscore-app/src/document.rs`: `ProjectDocument`에 트랙별 `last_pitch`(저장하지 않음). `apply`·`apply_coalesced`가 적용 전에 `InsertNote`·`ReplaceNote`·`ReplaceNotes`(마지막 쌍)에서 (트랙, 음높이)를 고르고, 성공한 뒤에만 기억한다. undo·redo는 건드리지 않는다. 공개 읽기 `last_edited_pitch`.
- 결정 `docs/decisions/2026-12-11-s4-t3-track-management.md`(에이전트 해석, 사람 확인 대기).

이미 있던 것(S2-T5b): 트랙 Action 전부, 메뉴 트랙, 기본 `m` `o` `tab` `shift-tab` `cmd-t`, vim `o` `O` `M` `S` `(` `)`. 이 Task는 그 동작을 시험 5–13으로 고정했다.

## 테스트 결과

~~~
전체 시험(de780d3, --no-fail-fast): 3065 통과, 14 실패.
실패 14는 모두 MIDI 바이너리의 CoreMIDI -304(10건)와 부하 아래 시간 시험이다:
  keyscore-app inspector(1), keyscore-app review_s2_t6d_r3(2),
  keyscore-midi review_s1_t2_r2(7 → 따로 9/9), keyscore-midi review_s3_t8_r3(1, 루프 끝 일시정지)
따로 다시 돌리면 inspector 11/11, review_s2_t6d_r3 6/6, review_s1_t2_r2 9/9 통과.
review_s3_t8_r3는 따로 한 번 더 실패한 뒤 세 번 연달아 3/3 통과, main에서도 같은 시험이 흔들린다
(HANDOFF의 알려진 부하 시간 시험). 이 Task는 keyscore-midi를 건드리지 않는다.
track_management 14/14, track_list 5/5, tracks_logic 7/7.
~~~

| 계획의 테스트 # | 실제 테스트 이름 | 상태 |
| --- | --- | --- |
| 1 | `track_management::lowest_free_channel_skips_drum_channel` | 통과(구현 전 실패 확인) |
| 2 | `track_management::new_tracks_skip_channel_ten` | 통과(구현 전 실패 확인) |
| 3 | `track_management::new_track_after_fifteen_shares_channel_one_with_warning` | 통과(구현 전 실패 확인) |
| 4 | `track_management::last_edited_pitch_follows_note_edits` | 통과(구현 전 `todo!` 실패 확인) |
| 5 | `track_management::tab_keeps_tick_and_moves_pitch_to_last_edited_or_c4` | 통과(구현 전 실패 확인) |
| 6 | `track_management::tab_at_last_track_changes_nothing` | 통과(기존 동작 고정) |
| 7 | `track_management::other_track_changes_keep_cursor_pitch` | 통과(기존 동작 고정) |
| 8 | `track_management::vim_parens_are_tab_aliases` | 통과(구현 전 실패 확인) |
| 9 | `track_management::tab_in_arrangement_moves_pitch_too` | 통과(구현 전 실패 확인) |
| 10 | `track_management::tab_to_track_without_clip_stays_in_view_and_step_creates_clip` | 통과(구현 전 음높이 단언에서 실패) |
| 11 | `track_management::copy_tab_paste_lands_at_same_tick_on_next_track` | 통과(기존 동작 고정) |
| 12 | `track_management::mute_solo_move_delete_keys` | 통과(기존 동작 고정) |
| 13 | `track_management::vim_o_and_shift_o_insert_below_and_above` | 통과(기존 동작 고정) |
| 14 | `track_management::tab_scrolls_piano_roll_to_moved_pitch` | 통과(`ensure_cursor_visible`을 빼면 실패함을 확인) |

기존 시험 `track_list::new_track_takes_lowest_free_channel`의 기대를 결정 1절에 맞춰 고쳤다(지우지 않음). 16번째 새 트랙은 채널 1 + 포트 권고, 드럼 표시는 손으로 10을 고른 트랙으로 확인한다. `tracks_logic::lowest_free_channel_fills_gaps_per_port`는 그대로 통과한다(16채널이 다 차면 여전히 `None`).

계획에 있었지만 쓰지 않은 테스트: 없음.

## 자동 게이트

- [x] fmt
- [x] clippy -D warnings
- [x] test (MIDI -304·시간 시험 실패는 따로 통과, 위)
- [x] deny
- [x] 단계별 추가 게이트: `scripts/check-deps.sh` ok, `scripts/check-deps.test.sh` 16/16, `scripts/bench-check.test.sh` 8/8. 이 Task는 그리기 경로를 바꾸지 않아 벤치는 돌리지 않았다.

## 알려진 한계

- 마지막 편집 음높이는 저장하지 않는다. 파일을 다시 열면 모든 트랙이 C4부터다(결정 3절 2).
- 트랙 복제는 만들지 않았다(결정 6절). 색 배정은 그대로(2절).
- 여러 노트 바꾸기의 「마지막」은 편집 목록 순서다. 호출자가 목록을 어떤 순서로 만드는지(시간순 등)에 따라 「마지막」이 달라진다.

## 리뷰어에게

- `document.rs`의 `edited_pitches`: 노트를 바꾸는 편집이 다른 변형(예: 클립 넣기 `InsertClip`로 노트를 통째로 넣는 붙여넣기·복제)으로도 들어온다. 이들은 세지 않는다. 붙여넣기가 `InsertClip`이면 「편집한 음」에 들지 않는다. 결정 3절 1의 글과 맞는지 본다.
- `tab_to_track`은 트랙이 바뀐 때만 음높이를 옮긴다. Step 모드의 `Tab`은 `step::Confirm`이라 이 길을 지나지 않는다.
- 선택 유지(시험 11)는 기존 동작이다. 노트 선택은 이전 트랙의 것이 남고, 피아노롤은 현재 트랙만 그린다.

## 리뷰 1 대응

- 지적 1(`InsertClip`으로 들어온 노트를 세지 않음): `edited_pitches`가 노트를 담은 새 클립의 시간순 마지막 노트를 기억한다. 재현 시험 `review_s4_t3_r1::brk_step_first_note_on_empty_track_is_remembered`, `brk_paste_outside_clip_is_remembered` 통과. 커밋 「app: Remember the last pitch of notes inserted with a new clip」.
- 지적 2(시험 10·11이 기억을 단언하지 않음): 위 `brk_` 두 시험이 같은 흐름의 기억을 단언하므로 그것으로 해소.
- 제안 3·4: 결정 3절 1에 하위 항목 둘을 더했다(새 클립은 넣기, 클립 옮기기·밀기·트림·분할·합치기는 세지 않음, 옮기기만 하는 여러 노트 바꾸기도 기억에 남음). `InsertClip`을 쓰는 길은 배치 뷰 `plan_place`(붙여넣기·복제·반복), 빈 자리 Step·붙여넣기(`transform`), 가져오기뿐이고 밀기·트랙 옮기기는 `MoveClip`·`MoveClipToTrack`이라 세지 않음을 확인했다.
- 확인: `track_management` 14/14, `review_s4_t3_r1` 9/9, fmt·clippy 통과.

## 리뷰 2 결과와 마무리

- 리뷰 2 판정 「병합 가능」, 지적 없음. `review_s4_t3_r2` 9/9 통과.
- 제안 1(여러 클립 복제 때 `ClipId` 순 마지막이 이김)·제안 2(텍스트 가져오기도 기억을 바꿈): 동작은 바꾸지 않고 결정 3절 1에 지금 동작으로 적었다. 사람 확인 거리.
