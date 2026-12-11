# 적대적 리뷰: S4-T2c 배치 뷰 클립 키 (리뷰 1회차)

- 리뷰어 세션: 구현자와 다른 새 서브 에이전트 세션. 구현 맥락을 물려받지 않았고 계획·보고서·결정·코드만 읽었다
- 대상 커밋: `4bd303a9cf1c3f17f203a54c8b1bfb5b4c84c195`(브랜치 `s4/t2c-arrangement-clip-keys`, diff `git diff main...HEAD`)
- 리뷰 시험: `crates/keyscore-app/tests/review_s4_t2c.rs`(13개: `brk_` 4 실패, `rev_` 9 통과)
- 실행 환경: macOS(Darwin 27.0.0), rustc 1.100.1, `CARGO_TARGET_DIR=target/review`, app 개별 시험 바이너리만 실행(`review_s4_t2c`, `arrangement_clip_keys`, `clipboard_notes`, `note_edit`). 전체·MIDI·재생 시험은 돌리지 않았다

## 1. 코드만 읽고 적은 「내가 검사할 것」

1. 선택 넓히기 기준 칸(`ArrangementState::extend`)이 언제 끊기는가. 끊기는 조건이 「커서 == 마지막 확장 칸」뿐이라, 수식키 없는 이동·뷰 전환·마우스로 나갔다가 같은 칸에 돌아오면 옛 기준이 살아나지 않는가(결정 5절 1 「수식키 없는 이동은 기준 칸을 지운다」)
2. `ClipSelection::rubber_band`의 반열린 구간과 같은 틱(`lo == hi`) 분기. 클립 경계 위 커서에서 `Shift+j`
3. 대상 고르기: 선택이 다른 트랙에 있을 때 커서·현재 트랙은 그대로인가. 문서 변경 뒤 선택에 지워진 클립이 남는가(`retain_existing`)
4. 트랙 옮기기 뒤 선택 재구성(같은 `ClipId`를 새 트랙 키로)과 현재 트랙 따라가기, 연속 `Alt+j`의 undo 묶음. 경고 문구의 중복(5절 7 「다른 쌍마다」)
5. 붙여넣기: 기준 자리가 클립 한가운데라 끝으로 옮겨질 때 `apply_placement`가 (트랙, 시작)으로 새 클립을 맞게 찾는가. 트랙 모자람
6. 클립 클립보드와 노트 클립보드의 분리(양방향), 시스템 클립보드 미사용
7. 입력란 포커스에서 `clip_key`가 가로채지 않는가(`edit_allowed` 앞에 있어 입력란 처리가 둘)
8. undo 묶음: `is_coalescing_action`에 더한 `clip::*`가 피아노롤 묶음에 끼어들지 않는가. 배치 뷰 `Cmd+D`·`r`이 같은 키 `COALESCE_DUPLICATE`를 써서 피아노롤(복제·반복 다른 키)과 묶음 규칙이 달라지는가
9. 이 Task가 「배치 뷰 편집은 아직 없다」는 한계를 풀었는데, 클립 키로 오지 않는 편집(`.`, `q`, `~` 등)이 여전히 그 문구를 내는가
10. `in_arrangement`가 모드를 보지 않아 Step·Play 모드(뷰는 배치)에서도 `clip_key`가 도는가
11. 피아노롤 `duplicate_offset(notes, step)` B와 `step == 0`, 처리기가 넘기는 Step 길이

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 기준 칸 끊기 | 부분(`shift_l_and_shift_j_extend_selection_as_rubber_band`의 `j j shift-l`) | 같은 칸으로 돌아오는 이동·뷰 전환은 없음 |
| 2 반열린·같은 틱 | 부분(위 시험의 「BAR에서 시작해 겹치지 않는다」) | 경계 위 같은 틱 `Shift+j` 없음 |
| 3 다른 트랙 선택 | 없음 | |
| 4 트랙 옮기기 | 있음(`alt_j_moves_clip_down_and_warns_on_channel_change`) | 두 트랙 선택·undo 묶음·경고 중복 없음 |
| 5 붙여넣기 선택 찾기 | 있음(`copy_paste_places_clips_at_cursor_and_ripples_overlaps`) | 기준이 클립 끝으로 옮겨지는 경우 없음 |
| 6 두 클립보드 | 한 방향(`note_and_clip_clipboards_are_separate`) | 클립 복사 → 노트 붙여넣기 방향 없음 |
| 7 입력란 포커스 | 없음 | |
| 8 묶음 | 있음(`repeated_alt_l_is_one_undo`, `cmd_d_and_r_...`) | 피아노롤과의 차이는 시험 없음 |
| 9 남은 문구 | 없음 | |
| 10 모드 | 없음 | |
| 11 B | 있음(`plan_duplicate_offset_rounds_up_to_steps`) | `step == 0`은 처리기에서 오지 않음 |

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | `shift-l`(기준 0, 커서 BAR) 뒤 `l h`로 같은 칸에 돌아와 `shift-l` | 깨짐: 선택 `[(0,0),(0,BAR)]`, 기대 `[(0,BAR)]` | `brk_plain_move_away_and_back_keeps_old_extend_anchor` |
| 2 | 같은 것을 `j k`(트랙 갔다 오기)로 | 깨짐: 같은 결과 | `brk_plain_track_move_and_back_keeps_old_extend_anchor` |
| 3 | `shift-l` 뒤 `v v`(FSM이 클립 선택을 비움, 커서 그대로) 뒤 `shift-l` | 깨짐: 비워진 선택의 옛 기준에서 `[(0,0),(0,BAR)]` | `brk_view_round_trip_clears_selection_but_keeps_extend_anchor` |
| 4 | 배치 뷰에서 `.`(클립 키로 오지 않는 편집) | 깨짐: 「배치 뷰의 클립 편집(삭제·복사·붙여넣기·복제·분할·길이 등)은 아직 없다. v로 피아노롤에서 한다」 | `brk_unrouted_edit_in_arrangement_says_clip_editing_is_missing` |
| 5 | 두 클립 경계(BAR) 위 커서에서 `Shift+j`(같은 틱) | 못 깨뜨림: BAR에서 시작하는 클립만 | `rev_shift_j_on_shared_boundary_takes_only_clip_starting_there` |
| 6 | 마지막 클립 끝 뒤에서 `Shift+l` 거듭 | 못 깨뜨림: 선택 유지 | `rev_shift_l_without_boundary_keeps_extended_selection` |
| 7 | 선택은 T0, 커서는 T1에서 `Alt+l` | 못 깨뜨림: 선택만 밀리고 커서·현재 트랙 그대로 | `rev_nudge_selection_on_other_track_leaves_cursor` |
| 8 | T0·T1 선택을 `Alt+j` 두 번 뒤 undo | 못 깨뜨림: 선택 재구성, 현재 트랙 따라감, undo 하나 | `rev_move_two_track_selection_down_rebuilds_selection` |
| 9 | 클립 한가운데 커서에 붙여넣기(기준이 끝으로) | 못 깨뜨림: 옮겨진 자리의 새 클립이 선택 | `rev_paste_inside_clip_selects_clip_at_moved_base` |
| 10 | 피아노롤 노트 복사 → 배치 뷰 클립 복사 → 피아노롤 붙여넣기 | 못 깨뜨림: 노트가 붙고 클립은 안 붙음 | `rev_clip_copy_leaves_note_clipboard` |
| 11 | 팔레트 입력란 포커스에서 `cmd-v cmd-d cmd-x` | 못 깨뜨림: 문서 그대로 | `rev_palette_input_focus_blocks_clip_keys` |
| 12 | `Cmd+D` 뒤 `r`의 undo를 피아노롤과 배치 뷰에서 비교 | 못 깨뜨림(동작 차이 확인): 피아노롤은 따로, 배치 뷰는 한 묶음 | `rev_cmd_d_then_r_coalesce_differs_between_views` |
| 13 | T0→T1, T2→T3이 모두 채널 1 → 2인 두 클립 `Alt+j` | 못 깨뜨림(문구 확인): 「채널 1 → 2; 채널 1 → 2」 | `rev_move_warning_repeats_same_channel_pair` |

깨진 시험의 실패 출력(요지):

~~~
---- brk_plain_move_away_and_back_keeps_old_extend_anchor ----
assertion `left == right` failed: 새 기준 칸(BAR)에서 시작해야 한다: 사각형 [BAR, 2BAR)
  left: [(0, 0), (0, 3840)]
 right: [(0, 3840)]

---- brk_plain_track_move_and_back_keeps_old_extend_anchor ----
assertion `left == right` failed
  left: [(0, 0), (0, 3840)]
 right: [(0, 3840)]

---- brk_view_round_trip_clears_selection_but_keeps_extend_anchor ----
assertion `left == right` failed
  left: [(0, 0), (0, 3840)]
 right: [(0, 3840)]

---- brk_unrouted_edit_in_arrangement_says_clip_editing_is_missing ----
배치 뷰의 클립 편집(삭제·복사·붙여넣기·복제·분할·길이 등)은 아직 없다. v로 피아노롤에서 한다

test result: FAILED. 9 passed; 4 failed; 0 ignored
~~~

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 같은 트랙 클립 겹침 없음 | 아니오 | 모든 편집이 core `arrange` 계획 → `apply`. 시도 8·9에서 겹침 없음 |
| 노트는 클립 안 | 아니오 | 클립 사본은 `Clip::relocated`, 트림은 core |
| 선택은 존재하는 클립만 | 아니오 | `selection_document_changed`의 `retain_existing`, 트랙 옮기기는 재구성(시도 8) |
| 실패한 계획은 문서를 바꾸지 않음 | 아니오 | `apply_plan`/`apply_placement`가 `Err`에서 적용하지 않음. 붙여넣기 트랙 모자람은 계획 전에 거부 |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 5.10 `Alt` 밀기·트랙 옮기기, 채널 경고 | 충족 | `arrangement_edit.rs:126`, `:155`, `:564` |
| 5.10 `Alt+Shift`·`Alt+Ctrl` 트림, 네 번이면 네 마디 | 충족 | `arrangement_edit.rs:212` |
| 5.10 `Shift` 선택 넓히기 「러버밴드와 같은 선택」 | 부분 충족 | `arrangement_edit.rs:330`. 사각형은 맞으나 결정 5절 1의 기준 칸 끊기가 같은 칸 복귀·뷰 전환에서 어긋남(시도 1–3) |
| 5.10 `Delete`·`Cmd+X/C/V/D` 클립 단위, 붙여넣기 커서·뒤로 밀기, `r` | 충족 | `arrangement_edit.rs:402`–`:527` |
| 5.10 `/` 분할, `Cmd+J` 합치기 | 충족 | `arrangement_edit.rs:530`, `:541` |
| 7.5 `Cmd+X/C/V/D`(배치 뷰 클립) | 충족 | `note_edit.rs` 처리기 첫 줄 `clip_key` |
| 결정 B(피아노롤 복제 간격) | 충족 | `pianoroll/edit.rs:102` |

「부분 충족」은 미충족으로 센다: 5.10 `Shift` 선택 넓히기 1건.

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음(앱 UI 스레드의 편집 경로만 바뀜)
- 제품 코드의 `unwrap`/`expect`: `arrangement_edit.rs`에 없음. `unwrap_or(0)`(`:426`, `:456`)은 빈 목록 기본값이라 정당
- 에러가 삼켜지는 곳: `clip_copy`(`arrangement_edit.rs:421`)의 `filter_map`이 찾지 못한 대상을 조용히 뺀다. 선택은 문서 변경 때 걸러지므로 실제로는 오지 않는다. `select_extend_*`가 기준 트랙을 찾지 못하면(`:348`) 커서는 이미 옮긴 채 선택을 갱신하지 않고 돌아간다(기준 트랙이 지워진 경우, 시험하지 않음)

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 수정 | 선택 넓히기 기준 칸이 「커서 == 마지막 확장 칸」으로만 끊겨, 수식키 없는 이동(`l h`, `j k`, 마우스 클릭도 같은 구조)으로 나갔다가 같은 칸에 돌아오면 옛 기준이 되살아난다. 결정 5절 1 「수식키 없는 이동은 기준 칸을 지운다(피아노롤과 같다)」와 어긋난다. 피아노롤처럼 수식키 없는 커서 이동 경로(`cursor_moved_quietly(false)`)에서 `set_extend(None)`을 하는 편이 맞다. 재현 `brk_plain_move_away_and_back_keeps_old_extend_anchor`, `brk_plain_track_move_and_back_keeps_old_extend_anchor` | `arrangement_edit.rs:338`–`341`, `selection.rs`의 `cursor_moved_quietly` |
| 2 | 수정 | 뷰 전환으로 FSM이 클립 선택을 비울 때 기준 칸을 지우지 않는다(`set_selection` 직접 호출, `set_clip_selection`을 거치지 않음). 돌아와 같은 칸에서 `Shift+l`을 누르면 비워진 선택의 옛 기준에서 다시 넓어진다. 재현 `brk_view_round_trip_clears_selection_but_keeps_extend_anchor` | `window.rs:356`–`357` |
| 3 | 수정 | 배치 뷰에서 클립 키로 오지 않는 편집(`.` 등)이 여전히 「배치 뷰의 클립 편집(삭제·복사·붙여넣기·복제·분할·길이 등)은 아직 없다」를 낸다. 이 Task가 바로 그 편집들을 넣었으므로 거짓 안내다. 문구를 「이 편집은 배치 뷰에 없다」 식으로 고친다. 재현 `brk_unrouted_edit_in_arrangement_says_clip_editing_is_missing` | `note_edit.rs:60`–`65` |
| 4 | 제안 | 배치 뷰는 `Cmd+D`·`r`을 같은 묶음 키(`COALESCE_DUPLICATE`)로 묶어 `Cmd+D r`이 undo 하나인데, 피아노롤은 복제·반복이 다른 키라 따로다. 계획의 「피아노롤과 같은 묶음 규칙」과 결정 5절 6 「다른 키가 묶음을 끊는다」에 비추어 어긋나 보인다. 의도라면 결정 5절 6에 「복제와 반복은 서로 묶인다(피아노롤과 다름)」를 적는다. 확인 `rev_cmd_d_then_r_coalesce_differs_between_views` | `arrangement_edit.rs:25`, `:526` |
| 5 | 제안 | 트랙 옮기기 경고가 트랙 쌍마다라 채널 쌍이 같으면 같은 문구가 반복된다(「채널 1 → 2; 채널 1 → 2」). 결정 5절 7 「다른 쌍마다」를 문구 단위로 중복 제거하면 짧아진다. 확인 `rev_move_warning_repeats_same_channel_pair` | `arrangement_edit.rs:564`–`589` |
| 6 | 제안 | `in_arrangement`의 문서 주석은 「Normal 배치 뷰인가」인데 뷰만 본다. Step·Sequence·Play 모드는 뷰를 바꾸지 않으므로(`mode.rs` `with_mode`) 배치 뷰에서 그 모드로 들어가면 전역 `Cmd+C/V/X/D`가 `clip_key`로 클립을 편집한다(코드 읽기, 시험하지 않음). 피아노롤에서도 모드를 보지 않으니 일관되긴 하나 주석과 어긋난다 | `arrangement_window.rs:48`–`51`, `arrangement_edit.rs:49` |

## 8. 판정

- [ ] 병합 가능
- [x] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

지적 1–3(수정)을 고치고 `brk_` 넷이 통과하면 재리뷰한다. 제안 4–6은 거절할 수 있으며 거절 이유를 보고서에 적는다.

## 범위 밖 관찰

- vim 프리셋의 `Normal > Arrangement`에서 `shift-h/l`은 `note::Shorten/Lengthen`, `shift-k`는 `note::ShowInfo`에 걸려 있어 배치 뷰 선택 넓히기 `Shift+h/l/k`가 vim에서는 오지 않는다(`assets/keymaps/vim.json` 223행대). 배치 뷰 vim 세부 S4-T2d에서 볼 것
- `.`(`edit::RepeatLast`)는 배치 뷰에서 `edit_allowed`가 막아 피아노롤의 직전 노트 편집이 클립 편집으로 재생되는 일은 없다(보고서의 알려진 한계와 일치)
- 기존 시험 둘(`plan_duplicate_offset_is_exact_span`, `arrangement_view_edit_keys_do_not_change_document`)은 지우지 않고 이름·기대값을 바꿨다. 앞은 결정 B, 뒤는 이 Task가 푼 한계라 보고서에 근거가 있다

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다
- [x] 깨뜨리는 테스트를 실제로 실행했다
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다(둘은 기대값 변경, 위 관찰)
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음)
- [x] 스타일 지적을 적지 않았다
