# 적대적 리뷰: S4-T2c 배치 뷰 클립 키 (리뷰 2회차)

- 리뷰어 세션: 구현자와 다른 새 서브 에이전트 세션. 구현 맥락을 물려받지 않았고 계획·보고서·리뷰 1·결정·코드만 읽었다
- 대상 커밋: `662c66633f64db1e1df00bdfbc59926f758625aa`(브랜치 `s4/t2c-arrangement-clip-keys`, 리뷰 1 대응 diff `git show 662c666`)
- 리뷰 시험: `crates/keyscore-app/tests/review_s4_t2c_r2.rs`(5개: `brk_` 2 실패, `rev_` 3 통과)
- 실행 환경: macOS(Darwin 27.0.0), rustc 1.100.1, `CARGO_TARGET_DIR=target/review`, app 개별 시험 바이너리만 실행(`review_s4_t2c_r2`, `review_s4_t2c`, `arrangement_clip_keys`). 전체·MIDI·재생 시험은 돌리지 않았다

## 1. 코드만 읽고 적은 「내가 검사할 것」

1. `cursor_moved_quietly(false)`에서 기준 칸을 지우면 `extend_selection` 자신의 한 걸음(`jump_to_boundary`, `move_track` → `arrangement_cursor_moved` → `cursor_moved_quietly(false)`)이 기준을 지운다. 이동 전에 읽고 이동 뒤 다시 두는 순서가 실제로 지켜지는가. 가로·세로를 섞은 연속 넓히기
2. 모드 전환 쪽 지우기(`window.rs` `!next.has_selection()`)가 `Shift+이동` 도중에 끼는가: 선택이 비는 넓히기(빈 트랙)에서 FSM이 Selection → Normal로 바뀌면 기준 칸이 지워지고, 그 뒤 `set_extend(Some)`가 다시 두는가
3. 기준 칸을 끊어야 할 길이 모두 `cursor_moved_quietly(false)`를 지나는가: 배치 뷰 클릭·우클릭(`arrangement_press`, `open_arrangement_menu`), 마크 점프·검색(`jump_cursor`), 그리고 커서 틱은 그대로 두고 현재 트랙만 바꾸는 길(`track::Next/Prev`, `cursor::FirstTrack/LastTrack`, 트랙 목록 클릭은 `select_track_at`/`set_current_track`만 부른다)
4. 기준 칸을 남겨야 할 길: vim 비주얼(`visual().is_some()` 분기)이 배치 뷰에서 켜질 수 있는가. 피아노롤 `Shift+이동`(`extend` → `cursor_moved(true)`)의 노트 기준 칸
5. undo/redo가 커서·현재 트랙을 바꾸는가(바꾸면 3과 같은 문제)
6. 지적 3 문구가 실제 키와 맞는가(`x`는 `Normal`의 `edit::Delete`)
7. 제안 5의 중복 제거가 결정 5절 7 문구와 맞는가

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 넓히기 자체 | 있음(`shift_l_and_shift_j_extend_selection_as_rubber_band`, 리뷰 1 `rev_shift_l_without_boundary_...`) | 가로·세로를 섞고 되돌아오는 경우 없음 |
| 2 빈 넓히기 뒤 넓히기 | 없음 | |
| 3 끊어야 할 길 | 부분(리뷰 1 `brk_` 셋: `l h`, `j k`, `v v`) | 트랙만 바꾸는 길(`tab`, `ctrl-j/k`, 트랙 목록) 없음 |
| 4 피아노롤 기준 칸 | 기존 피아노롤 시험 | 이 수정 뒤 회귀 시험 없음 |
| 5 undo | 없음 | 코드 읽기: undo/redo는 커서를 옮기지 않고 사라진 현재 트랙만 `keep_current_track`으로 바꾼다 |
| 6 문구 | 있음(리뷰 1 `brk_unrouted_...`, 이제 통과) | |
| 7 경고 중복 | 있음(`rev_move_warning_repeats_same_channel_pair`) | |

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | `shift-l`(기준 (T0,0), 커서 (T0,BAR)) 뒤 `tab shift-tab`으로 같은 칸에 돌아와 `shift-l` | 깨짐: 선택 `[(0,0),(0,BAR)]`, 기대 `[(0,BAR)]` | `brk_tab_round_trip_keeps_old_extend_anchor` |
| 2 | 같은 것을 `ctrl-j ctrl-k`(배치 뷰 기본 키 `cursor::LastTrack/FirstTrack`)로 | 깨짐: 같은 결과 | `brk_last_first_track_round_trip_keeps_old_extend_anchor` |
| 3 | `shift-l shift-j shift-l shift-k shift-h`(가로·세로 섞기, 되돌아오기) | 못 깨뜨림: 기준 (T0,0) 유지, 사각형이 맞게 늘고 줄어듦 | `rev_shift_extend_mixed_axes_keeps_first_anchor` |
| 4 | 빈 T1에서 `shift-l`(선택 없음) 뒤 `shift-k shift-l shift-l` | 못 깨뜨림: 모드 전환 쪽 지우기 뒤에도 기준 (T1,0)이 다시 놓임 | `rev_empty_extend_then_extend_keeps_anchor` |
| 5 | 피아노롤 `shift-right shift-right` 뒤 `right` | 못 깨뜨림: 노트 기준 칸은 첫 자리, 수식키 없는 이동이 지움 | `rev_piano_roll_shift_extend_keeps_note_anchor` |
| 6 | 리뷰 1의 `brk_` 넷 재실행 | 못 깨뜨림: 넷 모두 통과(`review_s4_t2c` 13/13) | (리뷰 1 시험) |

깨진 시험의 실패 출력(요지):

~~~
---- brk_tab_round_trip_keeps_old_extend_anchor ----
assertion `left == right` failed: 수식키 없는 트랙 이동 뒤라 새 기준 칸(T0, BAR)에서 시작해야 한다
  left: [(0, 0), (0, 3840)]
 right: [(0, 3840)]

---- brk_last_first_track_round_trip_keeps_old_extend_anchor ----
assertion `left == right` failed
  left: [(0, 0), (0, 3840)]
 right: [(0, 3840)]

test result: FAILED. 3 passed; 2 failed; 0 ignored
~~~

코드 읽기로 확인한 나머지 길(시험하지 않음):

- 배치 뷰 클릭·우클릭은 `arrangement_cursor_moved` → `cursor_moved_quietly(false)`라 끊긴다
- 마크 점프(`selection.rs:774`)와 검색(`search_bar.rs:237`)은 `jump_cursor` → `cursor_moved(false)`라 끊긴다(앞서 부르는 `set_current_track`도 무해)
- vim 비주얼은 피아노롤 처리기에만 달리고(`vim_handlers`) 모드·뷰 전환에서 `set_visual(None)`이라 배치 뷰에서 `visual().is_some()` 분기를 탈 일이 없다
- undo/redo는 커서를 옮기지 않는다. 현재 트랙이 사라질 때만 바뀌는데, 그때는 마지막 칸의 트랙이 달라 `at == here`가 거짓이다
- 트랙 목록 행 클릭(`track_list.rs:336`)과 행 버튼(`:319`)은 `set_current_track`만 불러 시도 1·2와 같은 구조다

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 같은 트랙 클립 겹침 없음 | 아니오 | 662c666은 편집 계획을 바꾸지 않았다(경고 문구만) |
| 노트는 클립 안 | 아니오 | 같음 |
| 선택은 존재하는 클립만 | 아니오 | 바뀐 것은 기준 칸뿐이고 선택은 `rubber_band`가 문서에서 다시 만든다 |
| 실패한 계획은 문서를 바꾸지 않음 | 아니오 | 같음 |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 5.10 `Shift` 선택 넓히기 「러버밴드와 같은 선택」 | 부분 충족 | `arrangement_edit.rs:330`–`361`, `selection.rs:105`–`113`. 사각형과 커서 이동 경로의 끊기는 맞으나, 커서 이동을 거치지 않는 트랙 바꾸기(`track_list.rs:233`–`261`)가 결정 5절 1 「수식키 없는 이동은 기준 칸을 지운다」를 지키지 않는다(시도 1·2) |
| 5.10 나머지(`Alt` 조작, `Delete`·`Cmd+X/C/V/D`, `r`, `/`, `Cmd+J`) | 충족 | 리뷰 1에서 확인, 662c666은 경고 문구만 바꿈(`arrangement_edit.rs:563`–`593`) |
| 7.5 `Cmd+X/C/V/D`(배치 뷰 클립) | 충족 | 리뷰 1과 같음 |

「부분 충족」은 미충족으로 센다: 5.10 `Shift` 선택 넓히기 1건.

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음(UI 스레드의 선택·문구만 바뀜)
- 제품 코드의 `unwrap`/`expect`: 662c666에 새로 들어온 것 없음
- 에러가 삼켜지는 곳: 리뷰 1에서 적은 `select_extend_*`의 기준 트랙 못 찾음(`arrangement_edit.rs:348`)은 이제 걸음이 기준 칸을 먼저 지우므로 다음 `Shift+이동`이 새 기준에서 시작한다(옛 기준이 남지 않음). 선택을 갱신하지 않고 돌아가는 것은 그대로

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 수정 | 리뷰 1 지적 1의 수정이 「커서 이동」 경로(`cursor_moved_quietly(false)`)만 덮는다. 커서 틱은 그대로 두고 현재 트랙만 바꾸는 수식키 없는 이동, 곧 `tab`/`shift-tab`(`track::Next/Prev`), `ctrl-j`/`ctrl-k`·`cmd-down`/`cmd-up`(`cursor::LastTrack/FirstTrack`), 트랙 목록 클릭은 `select_track_at`/`set_current_track`만 불러 기준 칸을 지우지 않는다. 다른 트랙에 갔다가 같은 칸으로 돌아오면 옛 기준이 살아난다. 결정 5절 1 위반이며 리뷰 1 지적 1과 같은 결함의 남은 길이다. `set_current_track`에서 트랙이 실제로 바뀔 때 기준 칸을 지우는 편이 한 곳으로 모든 길을 덮는다(`extend_selection`의 `move_track` 걸음도 이동 전에 기준을 읽으므로 안전하다). 재현 `brk_tab_round_trip_keeps_old_extend_anchor`, `brk_last_first_track_round_trip_keeps_old_extend_anchor` | `track_list.rs:233`–`261`, `:319`, `:336`, `window.rs:461`–`486` |
| 2 | 제안 | 제안 5 대응으로 경고를 문구 단위로 중복 제거했지만 결정 5절 7은 여전히 「여러 클립이면 다른 쌍마다」다. 「다른 (채널·포트) 쌍마다, 같은 문구는 한 번」으로 고치면 코드와 맞는다 | `docs/decisions/2026-12-11-s4-t2-clip-operations.md` 5절 7 |

## 8. 판정

- [ ] 병합 가능
- [x] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

지적 1(수정)을 고치고 `brk_` 둘이 통과하면 재리뷰한다. 리뷰 1 지적 1–3과 제안 5의 수정은 맞다: 리뷰 1 `brk_` 넷 통과, 넓히기 자체(시도 3·4)와 피아노롤 노트 기준 칸(시도 5)은 깨지지 않았다.

## 범위 밖 관찰

- 리뷰 1 시험 파일의 `rev_move_warning_repeats_same_channel_pair`는 구현자가 기대값을 고친 상태로 리뷰 1 커밋(`8361509`)에 들어가 있어, 리뷰어가 쓴 원래 기대값(「채널 1 → 2; 채널 1 → 2」)이 이력에 남지 않는다. 보고서 대응 표에는 적혀 있다. 다음부터는 리뷰 커밋 뒤 별도 커밋으로 고치는 편이 추적에 낫다
- 리뷰 1 범위 밖 관찰(vim 프리셋 `Normal > Arrangement`의 `shift-h/l/k`)은 그대로이며 S4-T2d 몫이다

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다
- [x] 깨뜨리는 테스트를 실제로 실행했다
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다(662c666은 app 네 파일, 결정·보고서)
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음)
- [x] 스타일 지적을 적지 않았다
