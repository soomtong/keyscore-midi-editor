# 적대적 리뷰: S4-T2d 배치 뷰 vim 클립 단위 (리뷰 3회차)

- 리뷰어 세션: 구현자, 1·2회차 리뷰어와 다른 새 세션(적대적 리뷰 서브 에이전트). 구현 맥락을 물려받지 않았고 `git diff main...HEAD`, 2회차 뒤 커밋(`b013c8c`, `22ab0ae`, `779ff70`), 저장소 문서, 1·2회차 리뷰와 그 시험만 읽었다.
- 대상 커밋: `779ff70`(브랜치 `s4/t2d-arrangement-vim`)
- 리뷰 시험: `crates/keyscore-app/tests/review_s4_t2d_r3.rs`(14개, 모두 `rev_`, 14 통과)

## 0. 2회차 지적의 수정 확인

| 2회차 지적 | 수정 | 확인 |
| --- | --- | --- |
| 1 수정: 비주얼 중 텍스트 객체 선택이 문서 변경에 덮임 | `ArrangementState::visual_pinned`. 객체가 고르면 참(`src/arrangement_vim.rs:231`), `set_visual`(모든 시작·끝·종류 바꾸기)과 `recompute_arrangement_visual`(커서 이동, 트랙 바꾸기)이 거짓으로(`src/arrangement/mod.rs:440`, `src/arrangement_vim.rs:199`), 문서 관찰자는 고정이면 다시 계산하지 않는다(`src/selection.rs:210`) | 2회차 `brk_` 둘 통과. 고정이 풀리는 길을 하나씩 확인: 커서 이동(`rev_pin_released_by_cursor_motion`), 비주얼 끝 뒤 새 비주얼(`rev_pin_not_leaked_into_new_visual`), 종류 바꾸기(`rev_pin_released_by_kind_switch`), 트랙 바꾸기(`rev_pin_released_by_track_switch`). undo로 고른 클립의 모양이 바뀌어도(합치기 되돌리기, id 유지) 같은 id만 남는다(`rev_pinned_clip_reshaped_by_undo_of_join`). 비주얼을 끝내는 모든 길이 `set_visual`을 지나므로 고정이 새지 않는다(`rg set_visual` 확인: `extend_selection`, `set_clip_selection`, 모드 FSM, 칸 클릭, 오퍼레이터 적용). 고정 중 기준 트랙이 사라지는 길만 남는다(제안 1) |
| 2 수정: 문서를 바꾸지 않거나 거부된 메뉴 클립 동작 뒤 대기가 남음 | `clip_key`(`src/arrangement_edit.rs:54`)와 `clip_targets`(`src/arrangement_edit.rs:84`) 입구에서 `clear_operator` | 2회차 `brk_` 둘 통과. 거부된 메뉴 분할(`clip_key` 길, `rev_pending_cleared_by_refused_menu_split`), 메뉴 밀기(`clip_targets` 길, 대기 중 카운트까지 함께 끝, `rev_pending_and_count_cleared_by_menu_nudge`). 오퍼레이터 적용 자체는 `apply_clip_operator`가 먼저 `pending = None`으로 두므로 `clip_targets`의 `clear_operator`는 아무것도 안 한다(카운트도 건드리지 않는다). `y y`·`y y p`(`rev_yank_sequences_still_work`), `c c` → Step → `.`(`rev_change_change_enters_step_and_repeats`) 그대로 |

`clip_key`·`clip_targets`를 지나지 않는 클립 처리기는 없다(`clip::*` 여덟은 `clip_targets`, `edit::*` 여덟은 `clip_key`, 합치기·분할은 `clip_key`에서 갈라짐). `clip::Open`은 뷰를 바꿔 모드 FSM이 대기를 끝낸다.

1·2회차 리뷰 시험 15 + 12, 구현자 시험 `arrangement_vim` 17, `arrangement_vim_pure` 14 모두 통과(`CARGO_TARGET_DIR=target/review`, 개별 바이너리).

## 1. 코드만 읽고 적은 「내가 검사할 것」

2회차 뒤 diff(`git show b013c8c 22ab0ae`)와 제품 코드(`arrangement_vim.rs`, `arrangement_edit.rs`, `selection.rs`, `vim.rs`, `window.rs`의 `set_current_track`)만 읽고 정했다. 2회차 리뷰 시험은 도우미를 본뜨려고 열었고, 구현자 시험과 1회차 시험은 이름 목록만 이 목록을 적은 뒤 봤다.

1. 고정이 풀리는 길: 커서 이동(`l`), 트랙 바꾸기(`j` `k`, `set_current_track`의 다시 계산), 종류 바꾸기(`v` → `V`), `Esc` 뒤 새 `v`. 풀린 뒤 문서 변경이 다시 계산하는가.
2. 고정 중 기준 트랙이 undo로 사라짐: 고정이 다시 계산(「기준 트랙이 없으면 비주얼 끝」)을 건너뛰어 비주얼이 없는 기준 칸을 쥐고 남는가.
3. 고정 중 undo로 고른 클립의 id·모양이 바뀜(합치기 되돌리기): 선택이 비거나 다른 클립으로 넘어가 `d`가 고르지 않은 클립을 지우는가.
4. `clip_targets`의 `clear_operator`가 오퍼레이터 적용(`y y`, `c c`, `.`)의 상태(카운트, Step 진입)를 망가뜨리는가.
5. 대기 중 `y y p`(`edit::Repeat`, 대기 중 허용): `clip_key`의 대기 끝내기 뒤 반복이 되는가.
6. 대기 중 카운트(`3 d 2`) 뒤 메뉴 클립 동작: 대기와 카운트가 함께 끝나는가.
7. 거부된 메뉴 분할(`clip_key` 길): 대기가 끝나는가.
8. `d e`(포함 모션)가 붙은 다음 클립을 넣는가(끝 틱 + 1 경계).
9. `d 5 w`처럼 갈 곳보다 큰 카운트.
10. 비주얼 중 카운트(`v 2 j`, `v 3 d`): 트랙 이동에 쓰이는가, 다음 키로 새는가.

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 고정이 풀리는 길 | 없음(2회차 `brk_`는 고정이 유지되는 쪽만) | 깨지지 않음 |
| 2 고정 중 기준 트랙 사라짐 | 없음 | 제안 1 |
| 3 고정 중 클립 모양 바뀜 | 없음 | 깨지지 않음 |
| 4 오퍼레이터 적용과 대기 끝내기 | 부분(`dd_and_yy_act_on_cursor_clip_or_selection`, `c_w_deletes_and_enters_step`) | 깨지지 않음 |
| 5 대기 중 `y y p` | 없음 | 깨지지 않음 |
| 6 대기 중 카운트 뒤 메뉴 클립 동작 | 부분(2회차 `rev_menu_undo_clears_pending_and_count`는 문서 변경 길) | 깨지지 않음 |
| 7 거부된 메뉴 분할 | 없음 | 깨지지 않음 |
| 8 `d e` | 없음 | 깨지지 않음 |
| 9 `d 5 w` | 없음(`count_multiplies_operator_and_motion`는 닿는 카운트) | 결정 6절 1·2대로 멈춤 |
| 10 비주얼 중 카운트 | 없음 | 깨지지 않음 |

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | B를 지운 뒤 `v a c l` → `u` | 못 깨뜨림(A, B로 다시 계산) | `rev_pin_released_by_cursor_motion` |
| 2 | `v a c Esc v l` → `u` | 못 깨뜨림(고정이 새 비주얼로 새지 않음) | `rev_pin_not_leaked_into_new_visual` |
| 3 | `v a c` → `V` → `u` | 못 깨뜨림 | `rev_pin_released_by_kind_switch` |
| 4 | (T0, 1마디)에서 `v j a c k` → `u` | 못 깨뜨림 | `rev_pin_released_by_track_switch` |
| 5 | `o v k a c` → 메뉴 undo(기준 트랙인 새 트랙이 사라짐) → `l` | 깨지지 않았으나 어긋남: undo 뒤에도 VISUAL과 고정 선택 A가 남고, 다음 `l`이 비주얼을 끝내며 선택을 말없이 비운다. 고정이 아니면 같은 undo에서 비주얼이 끝난다. 데이터 손실 없음 | `rev_pinned_visual_with_vanished_anchor_track`(관찰한 동작 고정) |
| 6 | `J`(A+B 합침) → `v a c` → 메뉴 undo → `d` | 못 깨뜨림(합친 클립이 A의 id를 이어 써 선택은 A, `d`는 A만) | `rev_pinned_clip_reshaped_by_undo_of_join` |
| 7 | 빈 자리 `d` → 메뉴 `edit::Split`(거부) → `b` | 못 깨뜨림 | `rev_pending_cleared_by_refused_menu_split` |
| 8 | `3 d 2` → 메뉴 `clip::MoveLater` → `l` | 못 깨뜨림(대기·카운트 함께 끝) | `rev_pending_and_count_cleared_by_menu_nudge` |
| 9 | `y y`, `y y p` | 못 깨뜨림 | `rev_yank_sequences_still_work` |
| 10 | `c c` → `Esc` → `.` | 못 깨뜨림 | `rev_change_change_enters_step_and_repeats` |
| 11 | A 안에서 `d e` | 못 깨뜨림(B 남음) | `rev_d_e_does_not_take_adjacent_next_clip` |
| 12 | `d 5 w` | 못 깨뜨림(A, B만, 결정대로) | `rev_counted_w_overshoot_stops_at_last_clip_start` |
| 13 | `v 2 j` | 못 깨뜨림 | `rev_counted_track_move_in_visual` |
| 14 | `v 3 d` → `l` | 못 깨뜨림(카운트 안 샘) | `rev_counted_d_in_visual_does_not_leak` |

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 문서 변경은 core `arrange::plan_delete`만 거치고 실패하면 아무것도 안 바뀜 | 아니오 | `src/arrangement_vim.rs:124` |
| 같은 트랙 클립 겹침 없음, 채널 1–16 | 아니오(지우기·복사만) | core 계획 |
| 오퍼레이터 대기와 선택은 함께 있지 않다 | 아니오 | `sync_selection_mode`, `clip_targets`·`clip_key` |
| 비주얼의 선택은 사용자가 마지막으로 고른 것(범위, 또는 비주얼 중 텍스트 객체) | 아니오(시도 1–6) | `src/selection.rs:210` |
| 오퍼레이터 대기는 키로 시작한 다음 모션·객체에만 걸린다(클립 처리기 뒤에는 없다) | 아니오(시도 7–9) | `src/arrangement_edit.rs:54`, `:84` |
| 비주얼의 기준 칸은 있는 트랙을 가리킨다 | 예(고정 중에만, 데이터 영향 없음) | 시도 5, 제안 1 |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 5.8.1 오퍼레이터 `d` `y` `c`(결정 6절 2–4) | 충족 | `src/arrangement_vim.rs:86`, 2회차 지적 2 수정, 시도 7–12 |
| 5.8.1 텍스트 객체 `a c` `i b` / `i n` 거절 | 충족 | `src/arrangement_vim.rs:218`, 2회차 지적 1 수정, 시도 1–6 |
| 5.8.1 비주얼 `v` `V` `Ctrl+v`(트랙 = 줄) | 충족 | `src/arrangement_vim.rs:155`, `rev_counted_track_move_in_visual` |
| 5.8.1 `.` 마지막 편집 반복(뷰 구분, Normal 한정) | 충족 | `src/note_ops.rs:428`, `rev_change_change_enters_step_and_repeats` |
| 5.8.1 `Shift` 클립 끝 트림, `J` 합치기 | 충족 | `assets/keymaps/vim.json:228`, `rev_pinned_clip_reshaped_by_undo_of_join`(`J`) |
| 5.7 / KM-5 카운트 | 충족 | `src/arrangement_window.rs:135`, 시도 8·12–14 |
| 5.10 배치 뷰 키(기본 프리셋 그대로) | 충족 | 1회차 `rev_default_preset_keys_unchanged` 통과 |

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음(이 Task와 수정은 UI 스레드만 바꾼다).
- 제품 코드의 `unwrap`/`expect`: `src/arrangement_vim.rs:72`의 `unreachable!`(1·2회차와 같음, 바로 위 `if`가 `Selection`을 돌려준다. 정당). 2회차 뒤 수정 커밋에 새 것 없음.
- 에러가 삼켜지는 곳: 없음. 고정 중 기준 트랙이 사라진 비주얼이 다음 커서 이동에서 말없이 끝나는 것은 제안 1.

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 제안 | 고정(`visual_pinned`) 중 문서 변경으로 기준 트랙이 사라지면 `selection_document_changed`가 다시 계산을 건너뛰어 「기준 트랙이 없으면 비주얼을 끝낸다」(`recompute_arrangement_visual`)가 돌지 않는다. VISUAL과 고정 선택이 남았다가 다음 커서 이동에서 비주얼이 끝나고 고정 선택이 말없이 비워진다. 고정이 아닐 때는 같은 undo에서 바로 끝나므로 두 상태가 다르게 군다. 데이터 손실은 없다(그 사이 `d`는 고른 A만 지운다). 예: 고정이어도 기준 트랙이 없으면 비주얼만 끝내고(`settle_arrangement_visual`처럼) 선택은 남긴다. 재현 `rev_pinned_visual_with_vanished_anchor_track`(관찰한 동작을 고정했으므로 바꾸면 이 시험의 기대값도 바꾼다) | `src/selection.rs:210`, `src/arrangement_vim.rs:194` |
| 2 | 제안(범위 밖) | 보고서 「리뷰 2 대응」이 밝힌 대로 클립 처리기가 아닌 메뉴 동작(줌 등)과 피아노롤의 문서를 바꾸지 않는 메뉴 동작 뒤에는 대기가 남는다. 이 Task의 결함으로 세지 않는다. 피아노롤 쪽은 후속 Task에서 같은 입구 규칙으로 맞추기를 권한다 | `src/vim.rs:298` |

## 8. 판정

- [x] 병합 가능
- [ ] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

2회차 지적 1·2의 수정이 맞고, 풀림·대기 끝내기의 모든 길에서 새 결함을 찾지 못했다. 남은 것은 제안 둘뿐이다(받든 거절하든 보고서에 이유를 적는다).

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다(2회차 리뷰 시험은 도우미를 본뜨려고 먼저 열었고, 구현자·1회차 시험은 이름만 목록을 적은 뒤 봤다)
- [x] 깨뜨리는 테스트를 실제로 실행했다(`CARGO_TARGET_DIR=target/review cargo test -p keyscore-app --test review_s4_t2d_r3`: 14 통과. 같은 파일 `cargo clippy --test review_s4_t2d_r3 -- -D warnings` 깨끗, `cargo fmt --all -- --check` 깨끗)
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다(2회차 뒤 수정은 `arrangement/mod.rs`·`arrangement_vim.rs`·`arrangement_edit.rs`·`selection.rs`·보고서뿐)
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음)
- [x] 스타일 지적을 적지 않았다
