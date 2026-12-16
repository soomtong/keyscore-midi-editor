# Task 계획: S4-T5b 클립의 시스템 클립보드와 창 간 붙여넣기

- 브랜치: `s4/t5b-clip-system-clipboard`
- 관련 REQ: 7.5 「클립보드 규칙」, KM-15, IO-2·IO-3(같은 변환), 5.10(붙여넣기 밀기)
- 선행 Task: S3-T3a(노트 클립보드), S4-T2c(클립 클립보드·붙여넣기 밀기), S4-T5a
- 관련 결정: `docs/decisions/2026-12-16-s4-t5-new-project-and-clipboard.md` 4절, `2026-12-11-s4-t2-clip-operations.md` 4절 9·5절 4(사람 승인, 유지)
- 관련 스파이크: 없음

## 끝의 정의 (내 말로)

1. 배치 뷰에서 클립을 복사하면(`Cmd+C`·`Cmd+X`·vim `y` 등 `copy_clip_refs`를 지나는 모든 길) 앱 안 클립 클립보드에 더해 시스템 클립보드에 SMF Type 0과 계이름 텍스트가 올라간다. 복사한 클립이 있는 트랙마다 트랙 하나, 가장 이른 시작이 틱 0, 숨긴 노트는 없음. 텍스트가 다시 읽어 달라지면 텍스트는 뺀다(상태줄에 알림, 노트 복사와 같음).
2. 시스템 클립보드의 `changeCount`가 앱이 마지막으로 쓴 값(노트·클립 어느 복사든)이면 앱 안 클립보드를 쓴다. 배치 뷰는 클립, 피아노롤은 노트. 해당 클립보드가 비었으면 지금 문구로 알린다(피아노롤이 클립 복사의 SMF를 노트로 읽지 않는다).
3. 다른 앱이 바꿨으면 배치 뷰 붙여넣기는 시스템 클립보드의 SMF(없으면 텍스트)를 IO-2·IO-3과 같은 변환으로 읽어 클립이 있는 트랙을 차례로 현재 트랙부터 아래 트랙에 놓는다. 가장 이른 클립 시작이 커서 틱, 상대 자리 유지, 겹치면 뒤로 밀기, 트랙이 모자라면 전체 거부. 머리 없는 MML 조각은 트랙 하나. 읽을 내용이 없으면 「클립 클립보드가 비어 있다」, 읽기 실패는 이유.
4. 앱 안 클립보드는 앱 전역이라 창 A에서 복사한 노트·클립을 창 B에 붙인다(시험으로 고정).
5. 시험용 `use_named_pasteboard`는 그 pasteboard를 비우고 시작한다. 이름 붙은 pasteboard는 프로세스를 넘어 남으므로, 지난 실행의 내용이 배치 뷰 붙여넣기에 들어오지 않게 한다.

## 공개 인터페이스 초안

~~~rust
// keyscore-app::clipboard
/// 클립 복사: 클립 클립보드에 두고 시스템 클립보드에 `text`·`midi`를 함께 올린다(쓴 changeCount를 기억).
pub fn store_clips(cx: &mut App, clips: Vec<(usize, Clip)>, text: Option<&str>, midi: Option<&[u8]>);
/// 다른 앱에 건넬 (텍스트, SMF). `copies`는 (원래 트랙, 클립) 위에서 아래·시작 순.
pub fn export_clips(source: &Project, copies: &[(&Track, &Clip)]) -> (Option<String>, Option<Vec<u8>>);
/// 배치 뷰 붙여넣기 내용: (첫 트랙에서 센 행, 절대 시작의 클립). 우리가 쓴 그대로면 클립 클립보드(비면 빈 목록),
/// 아니면 시스템 클립보드의 SMF·텍스트를 클립으로.
pub fn clip_paste_contents(cx: &App) -> Result<Vec<(usize, Clip)>, String>;
// paste_contents(노트)는 우리가 쓴 그대로인데 노트 클립보드가 비면 Err.
~~~

## 테스트 목록 (`tests/clip_system_clipboard.rs`)

| # | 테스트 이름 | 종류 | 검사하는 것 |
| --- | --- | --- | --- |
| 1 | `clip_copy_writes_smf_and_text_to_system_clipboard` | UI | SMF·텍스트가 올라감, SMF를 읽으면 트랙 수·채널·상대 시작·노트 |
| 2 | `clip_copy_leaves_hidden_notes_out_of_system_clipboard` | UI | 트림으로 숨긴 노트는 SMF·텍스트에 없음 |
| 3 | `clip_cut_and_vim_yank_write_system_clipboard` | UI | `Cmd+X`·vim `y`도 씀 |
| 4 | `own_clip_copy_pastes_internal_structure_in_arrangement` | UI | 숨긴 노트·빈 트랙 간격 유지 |
| 5 | `clip_copy_then_piano_roll_paste_uses_note_clipboard` | UI | 앞서 복사한 노트가 붙음 |
| 6 | `clip_copy_without_note_copy_piano_roll_paste_says_empty` | UI | 노트 없음, 문구 |
| 7 | `external_smf_pastes_as_clips_from_current_track` | UI | 다른 앱 SMF 두 트랙 → 현재 트랙부터 두 트랙, 커서 기준 상대 자리, undo 하나 |
| 8 | `external_text_with_tracks_pastes_as_clips` | UI | `@track` 둘 |
| 9 | `external_headerless_mml_pastes_one_clip` | UI | `c d e` → 현재 트랙에 클립 하나 |
| 10 | `external_paste_with_too_few_tracks_is_refused` | UI | 전체 거부, 문서 그대로 |
| 11 | `external_paste_pushes_overlapping_clips` | UI | 뒤 클립 밀기 |
| 12 | `external_unreadable_text_reports_reason` | UI | 이유 문구, 문서 그대로 |
| 13 | `external_empty_board_says_clip_clipboard_empty` | UI | 글·SMF 없음 → 지금 문구 |
| 14 | `clips_copied_in_one_window_paste_in_another` | UI | 창 간 클립 |
| 15 | `notes_copied_in_one_window_paste_in_another` | UI | 창 간 노트 |
| 16 | `named_pasteboard_starts_empty` | UI | 시험 pasteboard 비우기 |

## 불변식

- 붙여넣기는 모두 `arrange::plan_place`를 지난다(겹침 없음·노트는 클립 안은 core가 보장).
- 시스템 클립보드 읽기·쓰기는 UI 스레드에서만(실시간 경로와 무관).

## 범위 밖

- 피아노롤에서 클립 복사 내용을 노트로 붙이기(4절 9 유지).
- 클립 이름·색 등 SMF·텍스트로 못 가는 속성의 앱 간 전달.
- 서로 다른 KeyScore 프로세스 사이의 구조 보존(시스템 클립보드 변환만).

## 리스크·결정 요청

- 기존 시험 가운데 이름 붙은 pasteboard의 지난 내용에 기대던 것이 있으면 5로 바뀐다. 결정 요청 없음.
