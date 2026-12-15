# 적대적 리뷰: S4-T4a 배치 뷰 마우스 선택 (리뷰 3회차)

- 리뷰어 세션: 구현자와 다른 세션(적대적 리뷰 전용 서브 에이전트, 구현 맥락과 1·2회차 리뷰 세션을 물려받지 않음)
- 대상 커밋: `2312562`(브랜치 `s4/t4a-clip-mouse-select` HEAD). 2회차 이후 변경은 `c91c932..2312562`
- 깨뜨리기 시험 파일: `crates/keyscore-app/tests/review_s4_t4a_r3.rs`

## 1. 코드만 읽고 적은 「내가 검사할 것」

`git diff c91c932..HEAD`의 제품 코드(`arrangement/mod.rs`의 `scroll_position`·`set_scroll_position`, `arrangement/mouse.rs`의 `band_between`, `arrangement_mouse.rs`의 누름, `pianoroll_window.rs`의 줌·가운데 키, `selection.rs`의 `cursor_moved_quietly`)와 그 코드가 부르는 `put_cursor`·`set_current_track`(`window.rs`)·`select_track_at`·`tab_to_track`·`track_last`(`track_list.rs`)·`clip_nudge`·`clip_move_track`(`arrangement_edit.rs`)·`document_changed`(`window.rs`, `observe_in`)만 읽고 적었다. 시험 파일은 이 목록을 쓴 뒤 열었다(2회차 시험 파일은 도우미 복사용으로만 열었다).

1. 누름의 스크롤 되돌리기는 `clip_mouse_edits`이고 칸이 있는 분기에만 있다. Step 등 다른 모드의 누름(`arrangement_move_to_cell`만 부름)은 오른쪽 끝에 걸친 칸을 누르면 여전히 스크롤하는가. 결정 2절 1 「지금처럼」과 맞는지.
2. 되돌리기는 `put_cursor`(클립 시작) 뒤, `toggle_clip`·`extend_clips`·`click_clip` 앞이다. 그 뒤의 처리기가 커서를 옮기지 않는지(옮기면 다시 스크롤). `Cmd`·`Shift` 누름이 오른쪽 끝에서 스크롤하지 않는가.
3. 세로: 반쯤 잘린 행을 누르면 `select_track_at` → `set_current_track`의 `ensure_visible`이 세로로 스크롤했다가 되돌려지는가. 그 뒤 같은 자리 더블클릭이 그 클립을 여는가.
4. `cursor_moved_quietly`가 이제 `arrangement_view_changed`를 부른다. 누름 처리 중(`put_cursor`)에는 조작이 `None`으로 비워져 있어 재귀·덮어쓰기는 없어 보인다. 그러나 문서를 바꾸는 키 처리기가 편집 뒤 커서를 옮기면(`clip_nudge`의 `put_cursor`, `clip_move_track`의 `arrangement_cursor_moved`), 문서 관찰자(`observe_in`, 효과 비우기 때 실행)가 조작을 취소하기 전에 러버밴드가 새 문서로 다시 계산되어 처리기가 정한 선택을 덮어쓸 수 있다.
5. 커서 따라가기 가운데 `cursor_moved_quietly`를 지나지 않는 길: `set_current_track`이 직접 `ensure_visible`을 부른다(`Tab`·`cursor::FirstTrack/LastTrack`·트랙 목록 클릭). 이 길로 세로 스크롤하면 러버밴드를 다시 계산하지 않는다. 결정 3절 5 「커서 따라가기로 뷰포트가 바뀌면 다시 계산」과 어긋나는가.
6. 피아노롤에서 커서를 옮기면 `arrangement_view_changed` → `live_clip_gesture`가 `clip_mouse_edits` 거짓으로 배치 뷰 조작을 버리고 `cx.notify`만 한다. 배치 뷰 선택·뷰포트에 부작용이 없는가.
7. `band_between`의 새 검사 `unclamped(min 행) >= rows`: 경계 행 2.999 / 3.0(트랙 3개), 음수 행, 위아래 순서 바꿈.
8. `view::ZoomReset`(`cmd-0`)도 다시 계산하는가(2회차 시험은 `ZoomIn`만).

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 Step 누름의 스크롤 | 없음 | `step_mode_press_only_moves_cursor`는 스크롤을 보지 않는다 |
| 2 수식키 누름의 스크롤 | 없음 | r2 시도 1·2는 수식키 없는 누름만 |
| 3 세로 되돌리기·반쯤 잘린 행 더블클릭 | 없음 | |
| 4 문서 편집 키 + 커서 따라가기 중 러버밴드 | 없음 | `document_change_or_view_switch_cancels_band`는 커서를 옮기지 않는 편집만 |
| 5 `Tab`·`LastTrack` 세로 스크롤 중 러버밴드 | 없음 | r2 `zoom_key_during_band_recomputes_selection`은 줌 키만 |
| 6 피아노롤 커서 이동의 부작용 | 없음 | |
| 7 `band_between` 경계 | 부분 | 순수 시험 1이 트랙 아래 두 점(None)을 본다. 2.999·음수 경계는 없다 |
| 8 줌 초기화 키 | 없음 | |

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | T2 [3마디, 4마디 + 1/4) 러버밴드로 D 선택, 누른 채 `right`(D 시작으로), `alt-l`(D를 [5, 6마디)로 밀기) | 깨짐: 밀기는 되지만 선택이 빈다. 처리기 안 `put_cursor` → `cursor_moved_quietly` → `arrangement_view_changed`가 관찰자의 조작 취소보다 먼저 러버밴드를 새 문서로 계산해 민 D를 뺀다. 뗀 뒤에도 빈 선택 | `nudge_during_band_keeps_nudged_clip_selected`(실패) |
| 2 | 대조: 클릭으로 고른 D를 `alt-l` | 선택 유지 | `obs_nudge_without_band_keeps_selection`(통과) |
| 3 | 트랙 40개. 행 0 → 행 2 러버밴드, 누른 채 `ctrl-j`(`cursor::LastTrack`) | 깨짐: 뷰가 first_row 9.875로 세로 스크롤하는데 선택은 행 0–2에 남고, 떼면 행 0–12가 된다(MS-1 미리보기와 결과가 다르다) | `last_track_key_during_band_recomputes_selection`(실패) |
| 4 | 트랙 40개. 마지막 온전한 행(29) → 행 0 러버밴드, 누른 채 `tab tab` | 깨짐: 세로 스크롤 뒤 강조는 행 0–29, 뗀 선택은 행 2–29 | `tab_scroll_during_band_recomputes_selection`(실패) |
| 5 | 러버밴드 중 `cmd-0`(줌 초기화) | 못 깨뜨림(끄는 동안 = 뗀 뒤) | `zoom_reset_key_during_band_recomputes_selection` |
| 6 | 위로 1.5행 스크롤해 반쯤 잘린 행 1의 클립 클릭, 같은 자리 더블클릭 | 못 깨뜨림(first_row 1.5 그대로, 더블클릭이 연다, undo 그대로) | `press_on_half_hidden_top_row_does_not_scroll_and_double_click_opens` |
| 7 | 오른쪽 끝의 스텝에 안 맞는 클립 P를 `Cmd+클릭`, `Shift+클릭` | 못 깨뜨림(스크롤 없음, 커서 P 시작) | `modified_press_near_right_edge_does_not_scroll` |
| 8 | 오른쪽 끝에 걸친 칸을 Normal과 Step에서 누름 | Normal은 스크롤하지 않고 Step은 스크롤한다(결정 2절 1 「지금처럼」대로) | `obs_step_mode_press_on_edge_cell_scrolls_but_normal_does_not` |
| 9 | 더블클릭으로 C를 연 뒤 피아노롤에서 `right right down ctrl-right` | 배치 뷰 선택·뷰포트 그대로, 패닉 없음 | `obs_piano_roll_cursor_move_leaves_arrangement_alone` |
| 10 | `band_between` 경계: 행 2.999↔7(트랙 3), 3.0↔7, 순서 바꿈, 0↔100, −5↔4 | 못 깨뜨림(행 2만 / None / None / 0–2 / 0–2) | `band_between_boundary_rows` |

실행: `CARGO_TARGET_DIR=target/review cargo test -p keyscore-app --test review_s4_t4a_r3` → 7 통과, 3 실패(1·3·4). 같은 대상으로 `review_s4_t4a_r2`(11)·`review_s4_t4a_r1`(13)·`arrangement_mouse_select`(17)·`arrangement_mouse_pure`(6)·`arrangement`(23)·`arrangement_clip_keys`(14)·`arrangement_vim`(17)·`mouse_select`(26)은 모두 통과(2회차 실패 4건이 이제 통과). 시험 파일은 `cargo clippy -p keyscore-app --test review_s4_t4a_r3 -- -D warnings`와 `cargo fmt --all -- --check`를 통과한다.

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 선택은 존재하는 클립만 | 못 깨뜨림 | `band_selection`은 현재 문서에서 고른다. 시도 1에서도 빈 선택일 뿐 낡은 id는 없다 |
| 마우스 누름은 뷰포트를 움직이지 않음(결정 2절 3) | 못 깨뜨림 | 시도 6·7, r2 시도 1·2 |
| 더블클릭 생성은 이웃과 겹치지 않음 | 못 깨뜨림 | 2회차와 같다 |
| 진행 중 조작은 Normal 배치 뷰에서만 | 못 깨뜨림 | 시도 9(피아노롤 커서 이동은 배치 뷰 조작을 버리기만 한다) |
| 끄는 동안 선택 = 그린 직사각형 안의 클립(MS-1) | 깨뜨림 | 시도 3·4(`set_current_track`의 따라가기) |
| 문서가 바뀌면 러버밴드 취소, 선택은 바뀐 문서에 맞춘 그대로(결정 3절 5) | 깨뜨림 | 시도 1(편집 처리기의 커서 따라가기가 취소 전에 다시 계산) |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 7.4 선택 표 클릭·`Cmd+클릭`·`Shift+클릭`(배치 뷰) | 충족 | `crates/keyscore-app/src/arrangement_mouse.rs:153-175`, 시도 7, r1·r2 시험 |
| 7.4 빈 곳 드래그 「사각형 안의 클립 선택. 트랙×시간」 | 충족 | `crates/keyscore-app/src/arrangement/mouse.rs:52-80`, 시도 10, r2 `band_entirely_below_tracks_selects_nothing` 통과 |
| 7.4 `Cmd+드래그` 더하기 | 충족 | 기존 `cmd_rubber_band_adds_to_selection` |
| 7.4 더블클릭(빈 곳) 마디 단위 빈 클립 | 충족 | `arrangement_mouse.rs:148`, `:388-421` |
| 7.4 더블클릭(클립) 클립 안으로 들어감 | 충족 | `arrangement_mouse.rs:107-147`, 시도 6, r2 `double_click_near_right_edge_on_unaligned_clip_opens_it` 통과 |
| 7.4 드래그 중 `Esc` 취소(러버밴드) | 충족 | 기존 시험, r1 |
| 7.4 「마우스 선택은 `v` 비주얼과 같은 선택 상태」, 「키 조작과 같은 Action, 선택 상태 공유」 | 부분 충족(미충족으로 셈) | 시도 1: 러버밴드 중 키 밀기 뒤 선택이 키 처리기가 정한 것과 다르다(`crates/keyscore-app/src/selection.rs:128`, `crates/keyscore-app/src/arrangement_edit.rs:150-162`) |
| MS-1 러버밴드 미리보기 | 부분 충족(미충족으로 셈) | 시도 3·4: `Tab`·`cursor::LastTrack` 세로 스크롤 뒤 강조와 직사각형(뗀 결과)이 다르다(`crates/keyscore-app/src/window.rs:498-506`). 줌 키·가운데 키·휠·핀치·`cursor_moved_quietly` 길은 고쳐졌다(r2 시도 4, 시도 5) |
| MS-5 마우스 조작은 마우스 위치 기준, 클릭하면 커서가 그 자리 | 충족 | 시도 6·7, r2 시도 1·2 통과 |
| MS-7 두 손가락 스크롤·핀치 줌 | 충족 | 기존 시험 |
| 5.10 「마우스로 클립을 러버밴드로 골라」 | 충족 | 기존 시험 |

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음(2회차 이후 변경은 UI 스레드 코드만)
- 제품 코드의 `unwrap`/`expect`: 없음(`arrangement/mouse.rs`, `arrangement_mouse.rs`, 2회차 이후 변경 전부)
- 에러가 삼켜지는 곳: `arrangement_press`에서 `arrangement_move_to_cell` 뒤 `current_track()`이 `None`이면 스크롤을 되돌리지 않고 돌아간다(`arrangement_mouse.rs:111-113`). `clip_mouse_edits`가 트랙 있음을 이미 확인했고 `select_track_at`은 있는 트랙을 고르므로 실제로는 닿지 않는다

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 수정 | 2회차 지적 2 수정의 부작용. `cursor_moved_quietly`가 `arrangement_view_changed`를 부르면서, 문서를 바꾸고 커서를 옮기는 키 처리기(`clip_nudge`의 `put_cursor`, 같은 모양인 `clip_move_track`의 `set_clip_selection` → `arrangement_cursor_moved`)가 러버밴드 중에 불리면, 문서 관찰자(`observe_in`, 처리기 뒤 효과 비우기 때 실행)가 조작을 취소하기 전에 러버밴드가 새 문서로 다시 계산되어 처리기가 정한 선택을 덮어쓴다. 민 클립이 직사각형 밖으로 나가 선택이 비고, 취소가 그 빈 선택을 남긴다. 결정 3절 5 「문서가 바뀌면 러버밴드를 취소하고 선택은 바뀐 문서에 맞춘 그대로」와 다르다(러버밴드 없는 키 밀기는 선택을 유지한다). 편집 길에서 조작을 먼저 취소하거나 문서 버전이 바뀌었으면 다시 계산하지 않아야 한다. 시험 `nudge_during_band_keeps_nudged_clip_selected` | `crates/keyscore-app/src/selection.rs:128`, `crates/keyscore-app/src/arrangement_edit.rs:150-162`, `:204-217`, `crates/keyscore-app/src/window.rs:142` |
| 2 | 수정 | 2회차 지적 2의 수정이 덜 되었다. 결정 3절 5는 이제 「커서 따라가기로 뷰포트가 바뀌면 다시 계산」이라 적지만, 커서 행 따라가기의 다른 길인 `set_current_track`의 `ensure_visible`(`Tab`/`Shift+Tab`의 `tab_to_track`, `cursor::FirstTrack/LastTrack`, 트랙 목록 클릭)은 `arrangement_view_changed`를 부르지 않는다. 누른 채 이 키로 세로 스크롤하면 직사각형은 새 뷰포트로 그려지는데 강조는 앞 범위에 남고, 떼면 다른 선택이 된다(MS-1). 시험 `last_track_key_during_band_recomputes_selection`, `tab_scroll_during_band_recomputes_selection` | `crates/keyscore-app/src/window.rs:498-506`, `crates/keyscore-app/src/track_list.rs:246-248`, `:278-284` |

2회차 지적의 수정 확인: 지적 1은 고쳐졌다(r2 시험 2건 통과, 시도 6·7, 세로·수식키 누름도 스크롤하지 않음. Step 모드는 결정 2절 1대로 스크롤한다, 시도 8). 지적 3은 고쳐졌다(r2 시험 통과, 시도 10 경계). 지적 2는 줌 키·가운데 키·`cursor_moved_quietly` 길에서 고쳐졌으나(r2 시험 통과, 시도 5) 위 1의 부작용을 만들었고 위 2의 길이 남았다.

프로토콜 [8]에 따라 이번이 3회차다. 두 지적은 모두 「누른 채 키를 치는」 드문 경우이고 데이터 손실은 없지만(최종 문서는 맞고 선택만 다르다), 하나는 이번 수정이 새로 만든 회귀라 고친 뒤 확인이 필요하다. 다시 판정이 나지 않으면 결정 요청으로 전환한다.

## 8. 판정

- [ ] 병합 가능
- [x] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다(2회차 시험 파일은 도우미 복사용으로만 열었다)
- [x] 깨뜨리는 테스트를 실제로 실행했다
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다(2회차 이후 제품 변경은 배치 뷰 스크롤 자리·러버밴드·줌 키·커서 따라가기 연결뿐)
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다(`arrangement_mouse_pure.rs`는 순수 시험 1의 단언을 새 동작으로 바꾸고 늘렸을 뿐 지우지 않았다)
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음)
- [x] 스타일 지적을 적지 않았다
