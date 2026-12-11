# Task 계획: S4-T3 트랙 관리와 `Tab` 트랙 이동

- 브랜치: `s4/t3-track-management`
- 관련 REQ: SEQ-7, SEQ-8, 5.8(`m` `o` `Cmd+T` `Tab`), 5.8.1(`o` `O` `M` `S` `(` `)`), 5.11(트랙 간 이동의 기준), 7.6(트랙 메뉴)
- 선행 Task: S2-T5b(트랙 목록·트랙 Action), S4-T1(배치 뷰), S4-T2d
- 관련 결정: `docs/decisions/2026-12-11-s4-t3-track-management.md`(이 Task의 에이전트 해석)
- 관련 스파이크: 없음

## 끝의 정의 (내 말로)

트랙 Action 대부분(`track::New/NewAbove/NewBelow/Delete/MoveUp/MoveDown/ToggleMute/ToggleSolo/Next/Prev`, 메뉴 트랙, 기본 `m` `o` `tab` `shift-tab` `cmd-t`, vim `o` `O` `M` `S` `(` `)`)는 S2-T5b에서 이미 있다. 이 Task는 단계 파일 범위 가운데 빠진 것을 채우고 게이트를 시험으로 고정한다.

1. 새 트랙 채널 자동 배정이 10번을 건너뛴다(결정 1절). 새 트랙 10개의 채널이 1–9, 11. 15채널이 다 차면 채널 1 + 다른 포트 권고.
2. `Tab`/`Shift+Tab`(과 vim `(` `)`)이 커서 시간은 그대로 두고, 음높이를 목적지 트랙에서 마지막으로 편집한 음높이로(없으면 C4) 옮긴다(결정 3절). 마지막 편집 음높이는 `ProjectDocument`가 적용에 성공한 편집에서 트랙마다 기억한다.
3. 목적지 시간에 클립이 없으면 뷰를 바꾸지 않고 그 자리에 커서를 둔다. Step 입력은 지금처럼 새 클립을 만든다(결정 4절, 시험으로 고정).
4. `Tab`이 노트·클립 선택을 지우지 않는다. `Cmd+C` → `Tab` → `Cmd+V` 흐름(결정 5절, 시험으로 고정).
5. 기존 동작(뮤트·솔로·순서 바꾸기·삭제, 메뉴·팔레트 이름)을 단계 게이트의 키로 한 번씩 고정한다.

단계 파일과 다른 점: 트랙 복제는 REQ 메뉴에 없어 하지 않는다(결정 6절). 「팔레트 순서 색」은 지금 동작 그대로(결정 2절).

## 공개 인터페이스 초안

~~~rust
// crates/keyscore-app/src/tracks.rs
/// 자동 배정에서 건너뛰는 드럼 채널.
pub const DRUM_CHANNEL: u8 = 10;
/// 1–9, 11–16 가운데 비어 있는 가장 낮은 채널(이름과 동작이 바뀐다).
pub fn lowest_free_channel(project: &Project, port: &OutputPort) -> Option<Channel>;

// crates/keyscore-app/src/document.rs
impl ProjectDocument {
    /// 이 문서가 열린 뒤 그 트랙에 마지막으로 편집한 노트의 음높이.
    pub fn last_edited_pitch(&self, track: TrackId) -> Option<Pitch>;
}
~~~

## 테스트 목록

| # | 테스트 이름 | 종류 | 검사하는 것 |
| --- | --- | --- | --- |
| 1 | `lowest_free_channel_skips_drum_channel` | 단위(`tests/tracks_logic.rs`) | 1–9가 차면 11, 1–9·11–16이 차면 10이 비어도 `None` |
| 2 | `new_tracks_skip_channel_ten` | UI(`tests/track_management.rs`) | 빈 프로젝트에 `cmd-t` 10번 → 1–9, 11 |
| 3 | `new_track_after_fifteen_shares_channel_one_with_warning` | UI | 16번째 새 트랙은 채널 1, 포트 권고 메시지 |
| 4 | `last_edited_pitch_follows_note_edits` | 단위(`tests/track_management.rs`, `ProjectDocument`) | 넣기·바꾸기·여러 노트 바꾸기는 기억, 지우기·실패한 편집은 안 바꿈, 다른 트랙과 섞이지 않음 |
| 5 | `tab_keeps_tick_and_moves_pitch_to_last_edited_or_c4` | UI | `+`로 조옮김 뒤 `tab` → 시간 같고 C4, `shift-tab` → 시간 같고 조옮김한 음 |
| 6 | `tab_at_last_track_changes_nothing` | UI | 끝에서 트랙·커서 그대로 |
| 7 | `other_track_changes_keep_cursor_pitch` | UI | 트랙 목록 클릭·`cmd-down`은 음높이 그대로 |
| 8 | `vim_parens_are_tab_aliases` | UI | vim `)` `(`이 같은 규칙 |
| 9 | `tab_in_arrangement_moves_pitch_too` | UI | 배치 뷰 `tab` 뒤 `v`로 돌아오면 그 음높이 |
| 10 | `tab_to_track_without_clip_stays_in_view_and_step_creates_clip` | UI | 피아노롤 유지, 커서 틱 그대로, `i` + 음 키로 마디 클립 생김 |
| 11 | `copy_tab_paste_lands_at_same_tick_on_next_track` | UI | 선택 유지, 같은 틱에 붙음 |
| 12 | `mute_solo_move_delete_keys` | UI | `m` `o` 토글, 메뉴 위로·아래로, 삭제가 한 undo |
| 13 | `vim_o_and_shift_o_insert_below_and_above` | UI | vim `o` `O` 자리와 채널 규칙 |
| 14 | `tab_scrolls_piano_roll_to_moved_pitch` | UI | 옮긴 음높이 행이 화면 밖이면 뷰포트가 따라감(구현 중 더함) |

기존 시험 `track_list.rs::new_track_takes_lowest_free_channel`·`tracks_logic.rs::lowest_free_channel_fills_gaps_per_port`는 10번을 주던 기대를 결정 1절에 맞춰 고친다(지우지 않는다).

## 불변식

- 채널은 `Channel` 타입이 1–16을 보장한다. 자동 배정은 10을 고르지 않는다.
- 마지막 편집 음높이는 문서 모델(`keyscore-core`)에 들어가지 않는다. 저장 포맷·undo 기록이 바뀌지 않는다.
- `Tab`은 문서를 바꾸지 않는다(undo 길이 불변, 5.11 「값을 바꾸지 않는다」).

## 범위 밖

- 트랙 복제(결정 6절), 트랙 색 배정 규칙 변경(2절).
- Play 모드 `Tab`(`play::NextTrack`, S5), 컨트롤러 레인 `Tab`(S6).
- 트랙 목록 끌어서 순서 바꾸기(마우스, S4-T4 범위 아님. REQ 7.4에도 트랙 끌기는 없음).

## 리스크·결정 요청

결정 문서의 해석이 사람 뜻과 다를 수 있다(특히 10번 건너뛰기 뒤 16번째 트랙, 마지막 편집 음높이를 저장하지 않음). Task를 막지 않고 사람 확인 대기로 둔다.
