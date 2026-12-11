# 적대적 리뷰: S4-T3 트랙 관리와 `Tab` 트랙 이동 (리뷰 1회차)

- 리뷰어 세션: 구현자와 다른 세션. 구현 맥락을 물려받지 않았다.
- 대상 커밋: `5127f92` (브랜치 `s4/t3-track-management`, `git diff main...s4/t3-track-management`)
- 깨뜨리기 시험: `crates/keyscore-app/tests/review_s4_t3_r1.rs`

## 1. 코드만 읽고 적은 「내가 검사할 것」

`document.rs`의 `edited_pitches`가 `InsertNote`·`ReplaceNote`·`ReplaceNotes`만 보고, `tab_to_track`이 트랙이 바뀐 때만 음높이를 옮기는 것을 읽은 뒤 적었다.

1. 클립 밖 Step 입력은 `clip_for_notes`가 노트를 품은 `InsertClip` 하나를 만든다(`step_input.rs:452-455`). 빈 트랙에 Step으로 넣은 첫 노트가 「마지막 편집 음높이」로 남는가.
2. 클립 밖 붙여넣기도 `plan_paste`가 `InsertClip`을 만든다(`pianoroll/edit.rs:84-95`). 5.11 표의 `Cmd+C` → `Tab` → `Cmd+V`에서 목적지에 클립이 없을 때 붙인 음이 남는가. 클립 안 붙여넣기(`insert_notes` → `InsertNote`)와 결과가 같은가.
3. 한 편집 목록 안의 차례: `splice`는 `RemoveNote` → `ReplaceNotes`(밀린 노트) → `InsertNote` 차례라 넣은 음이 마지막이 되는가. Step 쉼표(`step_rest_room`)처럼 노트를 밀기만 하는 편집이 밀린 노트의 음을 「편집한 음」으로 남기는가.
4. 트랙 0개, 끝 트랙, Step 모드(`Tab` = 확정)에서 `track::Next/Prev`가 트랙·커서·undo 길이를 바꾸지 않는가.
5. 트랙 삭제 뒤 undo, 순서 바꾸기 뒤에도 기억이 자리가 아니라 `TrackId`를 따라가는가.
6. `lowest_free_channel`이 같은 포트의 트랙만 세는가. 다른 포트의 채널 1이 기본 포트 배정을 막지 않는가. 손으로 고른 10번 트랙은 그대로인가.
7. vim 비주얼 모드에서 `)`가 문서를 바꾸지 않고 트랙만 옮기는가.
8. 실패한 편집이 기억을 바꾸지 않는가(적용 전에 고르고 성공 뒤 기억).

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 빈 트랙 Step 첫 노트 기억 | 없음 | `tab_to_track_without_clip_stays_in_view_and_step_creates_clip`은 클립이 생기는 것만 보고 기억은 보지 않는다 |
| 2 클립 밖 붙여넣기 기억 | 없음 | `copy_tab_paste_lands_at_same_tick_on_next_track`은 목적지에 클립이 있다 |
| 3 편집 목록 차례 | 부분 | `last_edited_pitch_follows_note_edits`가 `InsertNote` 둘, `ReplaceNotes` 하나를 본다. `splice` 결과는 보지 않는다 |
| 4 트랙 0개·끝·Step | 끝만 있음 | `tab_at_last_track_changes_nothing`. 0개·Step 없음 |
| 5 삭제 undo·순서 바꾸기 | 없음 | |
| 6 포트별 채널 | 부분 | `tracks_logic::lowest_free_channel_fills_gaps_per_port`가 포트별을 본다. 10번 손 배정과 함께 보는 시험은 없음 |
| 7 vim 비주얼 `)` | 없음 | `vim_parens_are_tab_aliases`는 Normal만 |
| 8 실패한 편집 | 있음 | `last_edited_pitch_follows_note_edits` |

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | 클립 없는 트랙으로 `Tab`, `Enter`, 음 키 `d`(E4), `Esc` → 기억과 `Shift+Tab` `Tab` 왕복 음높이 | 깨짐. 기억 `None`(기대 64), 왕복 뒤 C4 | `brk_step_first_note_on_empty_track_is_remembered` |
| 2 | 다음 트랙에 클립이 없을 때 `b` `Cmd+C` `Tab` `Cmd+V` → 기억 | 깨짐. 기억 `None`(기대 74) | `brk_paste_outside_clip_is_remembered` |
| 3 | 같은 흐름에서 목적지에 클립이 있을 때 | 못 깨뜨림(74). 1·2와 길에 따라 결과가 다름을 보인다 | `rev_paste_into_existing_clip_is_remembered` |
| 4 | 트랙 0개에서 `tab` `shift-tab`, `track::Next/Prev` | 못 깨뜨림. 커서·undo 그대로, 패닉 없음 | `rev_tab_with_no_tracks_changes_nothing` |
| 5 | Step 모드에서 `tab` | 못 깨뜨림. 트랙·음높이 그대로 | `rev_tab_in_step_mode_keeps_track` |
| 6 | `+` 조옮김 → 트랙 삭제 → `Cmd+Z` → 다른 트랙에서 `Shift+Tab` | 못 깨뜨림. 73 | `rev_delete_track_then_undo_keeps_last_pitch` |
| 7 | 조옮김한 트랙을 `MoveDown`으로 옮긴 뒤 `Shift+Tab`/`Tab` | 못 깨뜨림. 기억이 트랙을 따라감 | `rev_move_track_keeps_pitch_with_track` |
| 8 | 다른 포트(`Named`)의 채널 1 트랙 + 손으로 고른 10번 트랙이 있을 때 가상 포트·`Named` 포트 배정 | 못 깨뜨림. 가상 1, `Named` 2 | `rev_lowest_free_channel_counts_only_same_port_and_keeps_manual_ten` |
| 9 | vim `v` 뒤 `)` | 못 깨뜨림. 트랙 이동, C4, undo·노트 그대로 | `rev_vim_paren_in_visual_mode_moves_track_without_edit` |

실행: `CARGO_TARGET_DIR=target/review cargo test -p keyscore-app --test review_s4_t3_r1` → 7 통과, 2 실패(`brk_` 둘). 같은 대상에 `cargo clippy -- -D warnings`, `cargo fmt --all -- --check` 통과.

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 채널 1–16 | 없음 | `Channel` 타입. 자동 배정은 `lowest_free_channel`이 `Channel::new`로만 만든다 |
| 자동 배정이 10을 고르지 않음 | 없음 | `tracks.rs`의 `filter(c != DRUM_CHANNEL)`. 포화 시 1 |
| `Tab`이 문서를 바꾸지 않음(5.11) | 없음 | `tab_to_track`은 `select_track_at`과 커서만 바꾼다. 시험 시도 4·9에서 undo 길이 불변 |
| 마지막 편집 음높이가 저장 포맷·undo에 들지 않음 | 없음 | `ProjectDocument::last_pitch`만. core 변경 없음 |
| 마지막 편집 음높이가 「편집한 음」을 빠짐없이 담음(결정 3절 1) | 있음 | 클립 밖 Step·붙여넣기(`InsertClip`)가 빠진다. 지적 1 |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| SEQ-7 새 트랙 빈 가장 낮은 채널, 10번 드럼 표시 | 충족 | `tracks.rs:19-31`, `track_list.rs:48-80`. 10 건너뛰기는 단계 게이트대로(결정 1절) |
| SEQ-8 16채널 넘으면 다른 포트 권함 | 충족 | `track_list.rs:56-64` 메시지. 10번을 뺀 15에서 권하는 것은 결정 1절 2 |
| 5.8 `m` `o` `Cmd+T` `Tab` | 충족 | 기존 Action, `track_management::mute_solo_move_delete_keys`, `new_tracks_skip_channel_ten` |
| 5.8.1 `o` `O` `M` `S` `(` `)` | 충족 | `vim_o_and_shift_o_insert_below_and_above`, `vim_parens_are_tab_aliases`, `rev_vim_paren_in_visual_mode_moves_track_without_edit` |
| 5.11 표 Normal 피아노롤·배치 뷰 `Tab`/`Shift+Tab` | 충족 | `track_list.rs:230-267` |
| 5.11 선택 유지 `Cmd+C` → `Tab` → `Cmd+V` | 충족 | `copy_tab_paste_lands_at_same_tick_on_next_track` |
| 5.11 「트랙 간 이동의 기준」 시간 유지 | 충족 | `tab_to_track`이 `cursor.tick` 유지 |
| 5.11 「음높이는 그 트랙에서 마지막으로 편집한 음높이」 | 부분 충족(= 미충족) | `document.rs:84-98`이 `InsertClip`으로 들어온 노트를 세지 않는다. 같은 REQ 문장이 말하는 「입력을 시작하면 클립이 생긴다」 흐름의 첫 음과 5.11 표의 붙여넣기 흐름이 빠진다. `brk_step_first_note_on_empty_track_is_remembered`, `brk_paste_outside_clip_is_remembered` |
| 5.11 「목적지 시간에 클립이 없으면 빈 자리에 커서, 입력하면 클립 생김」 | 충족 | `tab_to_track_without_clip_stays_in_view_and_step_creates_clip`(결정 4절의 해석) |
| 7.6 트랙 메뉴 | 충족 | 기존. 복제 없음은 결정 6절 |

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음. 바뀐 파일은 UI·문서 쪽뿐이다.
- 제품 코드의 `unwrap`/`expect`: `track_list.rs` `c4()`의 `Pitch::new(60).expect("C4")`. 상수 60은 늘 유효라 정당하다. `Channel::new(1).unwrap_or(Channel::DRUMS)`는 기존 코드(닿지 않는 대체값).
- 에러가 삼켜지는 곳: `edited_pitches`가 `apply` 실패 때 버려지는 것은 의도(결정 3절). 새로 삼키는 에러 없음.

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 차단 | 「마지막 편집 음높이」가 `InsertClip`으로 들어온 노트를 세지 않는다. 빈 자리의 Step 입력 첫 음(화음이면 그 화음)과 클립 밖 붙여넣기가 빠져, 바로 다음 `Tab` 왕복이 C4로 떨어진다. 클립 안 붙여넣기는 세므로 같은 동작이 자리에 따라 다르다. REQ 5.11 문장 자체가 「입력을 시작하면 클립이 생긴다」고 이 흐름을 말한다(REQ 미충족). 결정 3절 1 「노트 넣기는 그 노트」와도 어긋난다. `InsertClip`의 클립 노트(마지막 노트)를 세거나, 세지 않는다면 결정 문서에 적고 사람 확인을 받는다. 재현: `brk_step_first_note_on_empty_track_is_remembered`, `brk_paste_outside_clip_is_remembered` | `crates/keyscore-app/src/document.rs:84-98` |
| 2 | 수정 | 위 두 길(빈 자리 Step, 클립 밖 붙여넣기)의 기억을 고정하는 시험이 계획 표에 없다. 시험 10·11이 바로 그 흐름인데 기억을 단언하지 않는다. 지적 1을 고칠 때 `brk_` 두 시험을 통과시키는 것으로 충분하다 | `crates/keyscore-app/tests/track_management.rs` |
| 3 | 제안 | Step 쉼표(`step_rest_room`)·당기기처럼 노트를 옮기기만 하는 `ReplaceNotes`가 밀린 노트 가운데 목록 마지막 음을 기억한다. 결정 3절 1의 「옮기기는 바뀐 뒤 노트」 글에는 맞지만, 사용자가 「편집한 음」으로 느끼는 것과 다를 수 있다. 결정 문서에 이 경우를 한 줄 적기를 권한다 | `crates/keyscore-app/src/document.rs:92-94`, `crates/keyscore-app/src/step_input.rs:807-850` |
| 4 | 제안 | 클립 단위 편집(배치 뷰 클립 붙여넣기·복제·`Alt+j/k` 트랙 옮기기)도 노트를 그 트랙에 넣지만 세지 않는다. 지적 1을 `InsertClip` 전체로 고치면 배치 뷰 클립 붙여넣기도 세게 된다. 어디까지 「편집한 음」인지 결정 3절에 적기를 권한다 | `crates/keyscore-app/src/document.rs:84-98` |

## 8. 판정

- [ ] 병합 가능
- [x] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

지적(반드시 고칠 것): 1, 2. 제안(선택): 3, 4.

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다
- [x] 깨뜨리는 테스트를 실제로 실행했다
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음)
- [x] 스타일 지적을 적지 않았다
