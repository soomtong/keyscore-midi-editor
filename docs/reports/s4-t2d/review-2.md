# 적대적 리뷰: S4-T2d 배치 뷰 vim 클립 단위 (리뷰 2회차)

- 리뷰어 세션: 구현자와도 1회차 리뷰어와도 다른 새 세션(적대적 리뷰 서브 에이전트). 구현 맥락을 물려받지 않았고 `git diff main...HEAD`, 저장소 문서, 1회차 리뷰와 그 시험만 읽었다.
- 대상 커밋: `8284da3`(브랜치 `s4/t2d-arrangement-vim`). 1회차 뒤 수정은 `f135795`(비주얼 다시 계산), `536eca7`(대기 끝내기), `b6e1f08`(`.` Normal 한정), `c9cbe6b`(결정 6절 2 문구)
- 리뷰 시험: `crates/keyscore-app/tests/review_s4_t2d_r2.rs`(12개, `brk_` 4 실패 / `rev_` 8 통과)

## 0. 1회차 지적의 수정 확인

| 1회차 지적 | 수정 | 확인 |
| --- | --- | --- |
| 1 수정: 트랙 순서 바꾸기 뒤 비주얼이 낡음 | `selection_document_changed`에서 비주얼이면 `recompute_arrangement_visual`(`src/selection.rs:210`) | `brk_visual_selection_stale_after_track_reorder` 통과. 다만 이 수정이 새 결함을 연다(지적 1) |
| 2 수정: undo 뒤 비주얼이 낡음 | 1과 같은 변경 | `brk_visual_selection_stale_after_undo` 통과. `rev_empty_undo_keeps_visual_range`(되돌릴 것 없는 undo의 알림)와 `rev_visual_recomputed_after_new_track_below`도 통과 |
| 3 수정: 대기 중 메뉴 편집 뒤 대기가 남음 | 배치 뷰에서 문서가 바뀌면 `clear_operator`(`src/selection.rs:216`) | `brk_pending_operator_survives_menu_clip_action` 통과. 오퍼레이터 자신의 문서 변경이 바로 뒤 대기를 지우지 않음(`rev_back_to_back_operators_survive_own_document_change`), 대기와 카운트가 함께 끝남(`rev_menu_undo_clears_pending_and_count`). 다만 조건이 「문서 변경」이라 문서를 바꾸지 않는 메뉴 동작 뒤에는 대기가 남는다(지적 2) |
| 4 제안: Step 중 메뉴 `.` | 배치 뷰 갈래를 Normal 모드로 한정(`src/note_ops.rs:428`) | `brk_menu_repeat_last_runs_clip_operator_in_step_mode` 통과. `c a c` → Step 입력 → `Esc` → `.`이 Normal에서 다시 돈다(`rev_change_then_step_input_then_escape_and_dot`) |
| 5 제안: 마지막 클립 `d w` | 결정 6절 2에 「갈 곳이 없으면 대상 없음」과 이유 | 문구 확인. `rev_d_w_on_last_clip_does_nothing` 통과 |

1회차 리뷰 시험 15, 구현자 시험 `arrangement_vim` 17, `arrangement_vim_pure` 14 모두 통과(`CARGO_TARGET_DIR=target/review`, 개별 바이너리).

수정과 다른 흐름의 엮임: 문서 관찰자는 처리기가 끝난 뒤 효과 비우기에서 돈다. 오퍼레이터 적용(`apply_clip_operator`)은 문서를 바꾸기 전에 대기를 비우고 바꾼 뒤 비주얼을 끄므로 관찰자의 다시 계산·대기 끝내기와 겹치지 않는다. Step 입력은 Normal 대기·비주얼이 없는 모드라 영향이 없다. 자동 저장(`mark_saved`)과 문서 `seal`은 문서 알림을 내지 않는다(`src/document.rs:225`, `src/selection.rs:138`). 재생 중 편집은 `transport_document_changed`만 더하고 비주얼·대기와 무관하다. 문제가 된 것은 비주얼 중 「선택과 무관한 문서 변경」(뮤트, 다른 트랙 undo)이다(지적 1).

## 1. 코드만 읽고 적은 「내가 검사할 것」

1회차 수정 diff(`git diff 059818a..HEAD`)와 제품 코드만 읽고 정했다. 1회차 리뷰 시험은 도우미를 본뜨려고 열었고, 구현자 시험(`arrangement_vim.rs`)은 이 목록을 적은 뒤 열었다.

1. 비주얼 중 텍스트 객체(`v a c`, `v i b`)로 바꾼 선택이 뒤따르는 문서 변경(`o` 새 트랙, 메뉴 트랙 조작, 되돌릴 것 없는 `u`)에서 기준 칸 ↔ 커서 칸 범위로 덮이는가. 수정 1·2가 새로 연 길.
2. `u`는 되돌릴 것이 없어도 문서 알림을 낸다(`window.rs` `edit_undo`). 그 알림이 비주얼 다시 계산과 대기 끝내기를 부르는데 부작용이 없는가.
3. `d` 대기 중 문서를 바꾸지 않는 메뉴 클립 동작(`clip::Copy` 성격의 `edit::Copy`, 대상 없는 `clip::Lengthen`)은 수정 3의 문서 변경 조건을 지나지 않는다. 그 뒤 `l`이 클립을 지우는가.
4. `c`로 Step에 든 뒤 Step 입력(문서 변경)과 `Esc`로 돌아온 Normal: 비주얼·대기·선택이 남지 않는가. 수정 3의 대기 끝내기가 Step 입력 흐름에서 카운트 등 다른 상태를 지우지 않는가.
5. 비주얼 중 `.`(Normal 모드라 새 `.` 갈래를 지난다): 비주얼 선택을 무시하고 저장된 모션 범위를 지우는가.
6. 비주얼 중 `o`(`track::NewBelow`)·`track::MoveDown`: 기준이 트랙 id라 행이 바뀌어도 규칙대로 다시 계산되는가.
7. 배치 뷰 `d`가 피아노롤의 기준 칸(`pianoroll.anchor`)을 지우는 부작용(`start_operator`의 기준 칸 갈래는 뷰를 보지 않는다).
8. `3 .`: 배치 뷰 `.` 갈래가 카운트를 쓰지 않는데 다음 키로 새지 않는가.
9. 여러 트랙 `v j d`가 undo 한 단위인가, 그 뒤 `u`가 비주얼을 되살리지 않는가.
10. `y` 모션(`y w`, `y b`) 뒤 커서와 `.`: `y`는 기억하지 않으므로 앞의 `d`가 되풀이되는가.

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 객체 선택 뒤 문서 변경 | 없음 | 지적 1 |
| 2 되돌릴 것 없는 `u` | 없음 | 깨지지 않음 |
| 3 문서를 바꾸지 않는 메뉴 동작 뒤 대기 | 없음(1회차 시험은 문서를 바꾸는 `clip::Lengthen`만) | 지적 2 |
| 4 `c` → Step 입력 → `Esc` | 부분(`c_w_deletes_and_enters_step`는 Step 진입까지) | 깨지지 않음 |
| 5 비주얼 중 `.` | 없음 | 피아노롤과 같은 태도라 시도하지 않음(범위 밖 판단) |
| 6 비주얼 중 `o` | 없음 | 깨지지 않음 |
| 7 배치 뷰 `d`가 피아노롤 기준 칸을 지움 | 없음 | 뷰 전환이 기준 칸을 다루는 길과 얽혀 시험을 쓰지 않았다. 지적하지 않는다 |
| 8 `3 .` 카운트 누수 | 없음 | 깨지지 않음 |
| 9 여러 트랙 `v j d` undo | 부분(`visual_then_d_deletes_and_ends_visual`는 undo를 안 본다) | 깨지지 않음 |
| 10 `y` 뒤 `.` | 없음 | 깨지지 않음 |

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | 틱 10에서 `v j`(A, B, C, D) → `i b`(D) → `M`(T1 뮤트, 문서 편집) → `d` | 깨짐. 뮤트 뒤 선택이 A, B, C, D로 돌아가고 `d`가 클립 넷을 지운다 | `brk_visual_object_selection_overwritten_by_document_change` |
| 2 | T2의 E를 `d d`로 지운 뒤 T0에서 `v l l`(B, C) → `a c`(C) → 메뉴 `edit::Undo`(E 복원) | 깨짐. 선택이 `[(0,3840),(0,11520)]`(B, C)로 덮인다 | `brk_visual_around_clip_selection_overwritten_by_undo` |
| 3 | C 시작에서 `d` → 메뉴 `edit::Copy`(클립 복사, 문서 그대로) → `l` | 깨짐. 대기가 남아(`pending = true`) `l`이 C를 지운다 | `brk_pending_operator_survives_non_editing_menu_action` |
| 4 | 빈 자리(2마디+10)에서 `d` → 메뉴 `clip::Lengthen`(거부, 「클립이 없다」) → `b` | 깨짐. 대기가 남아 `b`가 B를 지운다 | `brk_pending_operator_survives_refused_menu_clip_action` |
| 5 | 비주얼 중 메뉴 `edit::Undo`(되돌릴 것 없음, 그래도 문서 알림) | 못 깨뜨림 | `rev_empty_undo_keeps_visual_range` |
| 6 | `V` 뒤 메뉴 `track::NewBelow` → `k j` 왕복 | 못 깨뜨림 | `rev_visual_recomputed_after_new_track_below` |
| 7 | `d l d` → `b`(앞 오퍼레이터의 문서 변경이 새 대기를 지우는가) | 못 깨뜨림 | `rev_back_to_back_operators_survive_own_document_change` |
| 8 | `x` 뒤 `3 d` → 메뉴 undo → `l` | 못 깨뜨림(대기·카운트 함께 끝, `l`은 경계 하나) | `rev_menu_undo_clears_pending_and_count` |
| 9 | `c a c` → Step `a` → `Esc` → `.` | 못 깨뜨림 | `rev_change_then_step_input_then_escape_and_dot` |
| 10 | `d l` 뒤 `3 .`, 이어서 `j l` | 못 깨뜨림 | `rev_counted_dot_does_not_leak_count` |
| 11 | `v j d` → `u` | 못 깨뜨림(한 단위, 비주얼 안 살아남) | `rev_multi_track_visual_delete_is_one_undo` |
| 12 | `d l` → `y w` → `.` | 못 깨뜨림(`d l`이 돈다) | `rev_dot_skips_yank` |

시도 3·4는 피아노롤에도 같은 길이 있다(1회차가 임시 비교로 확인한 「대기 중 메뉴 편집」과 같은 꼴). 수정 3이 배치 뷰에서 대기의 끝을 「문서 변경」에 묶었기 때문에 남은 갈래다.

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 문서 변경은 core `arrange::plan_delete`만 거치고 실패하면 아무것도 안 바뀜 | 아니오 | `src/arrangement_vim.rs` `apply_clip_operator` → `apply_plan` |
| 같은 트랙 클립 겹침 없음, 채널 1–16 | 아니오(지우기·복사만) | core 계획 |
| 오퍼레이터 대기와 선택은 함께 있지 않다 | 아니오 | `sync_selection_mode`, 수정 3 |
| 비주얼의 선택은 사용자가 마지막으로 고른 것(범위, 또는 비주얼 중 텍스트 객체)이다 | 예 | 비주얼 중 선택과 무관한 문서 변경(시도 1·2) |
| 오퍼레이터 대기는 키로 시작한 다음 모션·객체에만 걸린다 | 예 | 대기 중 문서를 바꾸지 않는 메뉴 동작(시도 3·4) |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 5.8.1 오퍼레이터 `d` `y` `c`(결정 6절 2–4) | 부분 충족 | `src/arrangement_vim.rs:86`. 문서를 바꾸지 않는 메뉴 동작 뒤 대기가 남아 다음 이동 키가 지운다(시도 3·4) |
| 5.8.1 텍스트 객체 `a c` `i b` / `i n` 거절 | 부분 충족 | `src/arrangement_vim.rs:215`. 비주얼 중 객체로 고른 선택이 선택과 무관한 문서 변경에 덮인다(시도 1·2) |
| 5.8.1 비주얼 `v` `V` `Ctrl+v`(트랙 = 줄) | 충족 | 1회차 지적 1·2 수정 확인, `rev_visual_recomputed_after_new_track_below` |
| 5.8.1 `.` 마지막 편집 반복(뷰 구분, Normal 한정) | 충족 | `src/note_ops.rs:428`, `rev_change_then_step_input_then_escape_and_dot`, `rev_dot_skips_yank` |
| 5.8.1 `Shift` 클립 끝 트림, `J` 합치기 | 충족 | `assets/keymaps/vim.json:228` |
| 5.7 / KM-5 카운트 | 충족 | `src/arrangement_window.rs:135`, `rev_counted_dot_does_not_leak_count` |
| 5.10 배치 뷰 키(기본 프리셋 그대로) | 충족 | 1회차 `rev_default_preset_keys_unchanged` 통과 |

「부분 충족」 둘은 미충족으로 센다.

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음(이 Task와 수정은 UI 스레드만 바꾼다).
- 제품 코드의 `unwrap`/`expect`: `src/arrangement_vim.rs:72`의 `unreachable!`(1회차와 같음, 바로 위 `if`가 `Selection`을 돌려준다. 정당). 수정 커밋에 새 것 없음.
- 에러가 삼켜지는 곳: 없음. `recompute_arrangement_visual`이 기준 트랙이 없으면 비주얼을 조용히 끝내는 것은 의도(1회차와 같음).

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 수정 | 1회차 지적 1·2의 수정이 새 결함을 만들었다. 비주얼 중 문서가 바뀌면 무조건 기준 칸 ↔ 커서 칸 범위로 다시 계산하므로, 비주얼 중 텍스트 객체(`a c` `i b`, `arrangement_visual_object`)로 좁힌 선택이 선택과 무관한 문서 변경(`M` 뮤트, 다른 트랙의 undo, 트랙 조작)에 덮인다. 그 뒤 `d`는 사용자가 고르지 않은 클립까지 지운다(`v j i b M d` = 클립 넷). 수정 전에는 없어진 클립만 뺐으므로 회귀다. 피아노롤 비주얼은 문서 변경에서 다시 계산하지 않는다. 예: 객체가 비주얼의 기준·커서 칸을 객체 범위로 옮기게 하거나(vim의 `v i p`와 같다), 객체 선택 뒤에는 문서 변경에서 다시 계산하지 않는다. 재현 `brk_visual_object_selection_overwritten_by_document_change`, `brk_visual_around_clip_selection_overwritten_by_undo` | `src/selection.rs:210`, `src/arrangement_vim.rs:215` |
| 2 | 수정 | 1회차 지적 3의 수정이 덜 닫혔다. 대기의 끝을 「문서 변경」에 묶어, 문서를 바꾸지 않는 메뉴·팔레트 동작(`edit::Copy`, 거부된 `clip::Lengthen`) 뒤에는 대기가 남고 다음 이동 키(`l`, `b`)가 클립을 지운다. 키 길은 대기 중 허용되지 않는 Action이면 대기를 취소한다(`allowed_while_pending`). 메뉴 길도 같은 규칙(허용 목록 밖 Action이면 대기 끝, 메뉴 모션은 S3-T3c대로 대기에 작용)으로 맞추기를 권한다. 피아노롤도 같은 길이 있으나 이 Task가 대기를 배치 뷰로 넓혔고 1회차가 같은 꼴을 「수정」으로 냈다. 재현 `brk_pending_operator_survives_non_editing_menu_action`, `brk_pending_operator_survives_refused_menu_clip_action` | `src/selection.rs:216`, `src/vim.rs:504` |

## 8. 판정

- [ ] 병합 가능
- [x] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

지적 1·2(수정)를 고치고 `brk_` 시험 넷이 통과해야 한다. 지적 2를 피아노롤과 같은 태도로 두려면(메뉴 동작 뒤 대기 유지) 그 결정을 결정 문서 6절에 적고 시험의 기대값을 바꾸는 근거를 보고서에 적는다.

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다(1회차 리뷰 시험은 도우미를 본뜨려고 먼저 열었고, 구현자 시험은 목록을 적은 뒤 열었다)
- [x] 깨뜨리는 테스트를 실제로 실행했다(`CARGO_TARGET_DIR=target/review cargo test -p keyscore-app --test review_s4_t2d_r2`: 8 통과, 4 실패. 같은 파일 `cargo clippy --test review_s4_t2d_r2 -- -D warnings` 깨끗)
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다(1회차 뒤 수정은 `note_ops.rs`·`selection.rs`·결정 6절 2·보고서뿐)
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음)
- [x] 스타일 지적을 적지 않았다
