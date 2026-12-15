# 적대적 리뷰: S4-T4a 배치 뷰 마우스 선택 (리뷰 1회차)

- 리뷰어 세션: 구현자와 다른 세션(적대적 리뷰 전용 서브 에이전트, 구현 맥락 물려받지 않음)
- 대상 커밋: `609991f`(브랜치 `s4/t4a-clip-mouse-select` HEAD)
- 깨뜨리기 시험 파일: `crates/keyscore-app/tests/review_s4_t4a_r1.rs`

## 1. 코드만 읽고 적은 「내가 검사할 것」

시험 파일을 열기 전에 `arrangement/mouse.rs`, `arrangement_mouse.rs`와 diff만 읽고 적었다.

1. 더블클릭(클립 위)은 커서를 스텝으로 내린 칸에 두고 `clip::Open`(커서 기준)을 낸다. 누른 틱은 클립 안이지만 내린 칸은 앞 클립 안일 수 있다. 스텝에 맞지 않는 시작의 클립에서 엉뚱한 클립이 열리는가.
2. 트랙 아래 빈 자리에서 시작한 러버밴드: `anchor_at`이 행을 마지막 트랙 안으로 자르므로 그리는 직사각형의 한 꼭짓점이 누른 점이 아니라 마지막 트랙 아래로 가는가.
3. `Esc` 가로채기가 vim 프리셋에서도 러버밴드를 먼저 취소하는가.
4. 이미 선택된 클립을 누르고 문턱을 넘겨 끈 뒤 떼면 줄이지 않고 러버밴드도 시작하지 않는가(T4b 자리).
5. 누른 채 모드를 바꿨다 돌아오면 조작이 버려져 뗌이 선택을 바꾸지 않는가.
6. 누른 채 `Esc`(아직 끌지 않음)는 줄이기를 취소하는가.
7. `click_count == 2`는 수식키를 보지 않는다. `Cmd+클릭`을 같은 클립에 빠르게 두 번 하면 빼기 대신 피아노롤로 가는가.
8. `Shift+누름`(빈 곳, 그 트랙에 선택 없음)은 누를 때 선택을 비우고 러버밴드를 시작하지 않는다. 보통 빈 곳 누름과 다르다.
9. 배치 뷰 밖으로 끌어 떼면 직사각형과 선택이 가장자리에서 멈추는가.
10. `new_clip_span`: 누른 틱을 품고 마디 안이며 어떤 클립과도 겹치지 않는가(속성).
11. 더블클릭으로 만든 클립을 다시 더블클릭하면 그 클립을 여는가.
12. 트랙 아래 빈 자리 더블클릭은 아무것도 만들지 않는가.

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 스텝에 안 맞는 클립 더블클릭 | 없음 | 시험 18은 4분음표에 맞는 클립 C만 쓴다 |
| 2 트랙 아래 밴드의 직사각형 | 부분 | 시험 14는 선택만 보고 직사각형 위치는 보지 않는다 |
| 3 vim `Esc` | 없음 | 시험 15는 기본 프리셋만 |
| 4 선택된 클립 끌기 | 없음 | 보고서 「알려진 한계」에 서술만 |
| 5 누른 채 모드 왕복 | 부분 | 시험 17은 뷰 전환(`v`)과 러버밴드만 |
| 6 누른 채 `Esc`(클립 위) | 없음 | |
| 7 `Cmd` 더블클릭 | 없음 | 결정에 없는 경우 |
| 8 `Shift` 빈 곳 누름 | 없음 | 시험 11은 클릭만 |
| 9 뷰 밖에서 뗌 | 없음 | |
| 10 `new_clip_span` 속성 | 부분 | 시험 5는 예시뿐 |
| 11 생성 뒤 더블클릭 | 없음 | |
| 12 트랙 아래 더블클릭 | 없음 | |

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | T0에 X [0, 300)·Y [300, 1마디), Y의 틱 500을 더블클릭 | 깨짐: 커서가 칸 0(X 안)에 가고 피아노롤이 X를 연다 | `double_click_on_unaligned_clip_opens_that_clip`(실패) |
| 2 | 같은 자리 한 번 클릭 | 선택은 Y, 커서는 X 안(결정 2절 3대로) | `obs_click_on_unaligned_clip_leaves_cursor_in_previous_clip`(통과) |
| 3 | 행 5(트랙 3개 아래)에서 눌러 행 1로 끌기 | 깨짐: 직사각형 아래 변 84 px, 누른 y 154 px | `band_rect_from_below_tracks_starts_at_press_point`(실패) |
| 4 | vim 프리셋 러버밴드 중 `escape` | 못 깨뜨림 | `vim_escape_cancels_band_and_restores_selection` |
| 5 | 전체 선택 뒤 B를 눌러 끌고 뗌 | 못 깨뜨림(선택·문서 그대로, 직사각형 없음) | `drag_on_selected_clip_neither_collapses_nor_bands` |
| 6 | 선택된 B를 누른 채 Step → Normal, 뗌 | 못 깨뜨림 | `mode_roundtrip_while_pressed_drops_collapse` |
| 7 | 선택된 B를 누른 채 `escape`, 뗌 | 줄이지 않음 | `obs_escape_while_pressing_selected_clip_cancels_collapse` |
| 8 | C를 `Cmd+클릭` 뒤 같은 자리 `Cmd` + `click_count` 2 | 피아노롤로 감 | `obs_cmd_double_click_opens_clip_instead_of_second_toggle` |
| 9 | 그 트랙에 선택이 없을 때 빈 곳 `Shift+누름` 뒤 끌기 | 누를 때 선택을 비우고 러버밴드 없음 | `obs_shift_press_on_empty_without_base_clears_and_never_bands` |
| 10 | 트랙 아래 빈 자리 더블클릭 | 아무 일 없음 | `obs_double_click_below_tracks_creates_nothing` |
| 11 | 러버밴드를 배치 뷰 위쪽 밖으로 끌어 뗌 | 못 깨뜨림(가장자리에서 멈춤) | `band_released_outside_view_is_clamped` |
| 12 | 빈 곳 더블클릭으로 만든 뒤 같은 자리 더블클릭 | 못 깨뜨림 | `double_click_twice_creates_then_opens` |
| 13 | 임의 클립 0–6개 × 임의 틱의 `new_clip_span` | 못 깨뜨림 | `new_clip_span_is_free_and_within_bar`(proptest) |

실행: `CARGO_TARGET_DIR=target/review cargo test -p keyscore-app --test review_s4_t4a_r1` → 11 통과, 2 실패(1·3). 기존 `arrangement_mouse_select`(17)·`arrangement_mouse_pure`(6)·`arrangement`(23)·`arrangement_clip_keys`(14)·`arrangement_vim`(17)·`mouse_select`(26)은 모두 통과. 시험 파일은 `cargo clippy -p keyscore-app --test review_s4_t4a_r1 -- -D warnings`와 fmt를 통과한다.

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 선택은 존재하는 클립만 | 못 깨뜨림 | 문서 변경 시 `selection_document_changed`가 조작을 취소하고 `retain_existing` |
| 마우스 선택은 문서를 바꾸지 않음(더블클릭 생성만 편집 하나) | 못 깨뜨림 | 시도 5·12, undo 길이 확인 |
| 더블클릭 생성은 이웃과 겹치지 않음 | 못 깨뜨림 | 시도 13(속성), `Edit::InsertClip`이 core에서 다시 거른다 |
| 진행 중 조작은 Normal 배치 뷰에서만 | 못 깨뜨림 | 시도 6, 기존 시험 17·21 |
| 오퍼레이터 대기와 선택은 함께 있지 않음 | 못 깨뜨림 | 누름이 `leave_key_state`로 대기를 끝낸다, `sync_selection_mode` |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 7.4 선택 표 클릭·`Cmd+클릭`·`Shift+클릭`(배치 뷰) | 충족 | `crates/keyscore-app/src/arrangement_mouse.rs:135-163`, `:323-370`, 시험 7–11 |
| 7.4 빈 곳 드래그·`Cmd+드래그`(트랙×시간) | 충족 | `arrangement_mouse.rs:187-266`, `:268-300`, 시험 12–17 |
| 7.4 더블클릭(빈 곳) 마디 단위 빈 클립 | 충족 | `arrangement_mouse.rs:373-406`, `arrangement/mouse.rs:101-127` |
| 7.4 더블클릭(클립) 클립 안으로 들어감 | 부분 충족(미충족으로 셈) | `arrangement_mouse.rs:108`, `:121-128`: 커서 기준 `clip::Open`이라 스텝에 안 맞는 클립에서 다른 클립이 열린다(시도 1) |
| MS-1 러버밴드 미리보기 | 부분 충족(미충족으로 셈) | `arrangement/mouse.rs:42-46`, `:167`: 트랙 아래에서 시작하면 직사각형이 누른 점에서 시작하지 않는다(시도 3). 선택 강조의 실시간 변경은 충족 |
| MS-5 마우스 조작은 마우스 위치 기준, 클릭하면 커서가 그 자리 | 부분 충족(미충족으로 셈) | 클릭의 커서 이동은 충족. 더블클릭 진입은 마우스 위치가 아니라 커서(내린 칸) 기준이다(시도 1) |
| MS-7 두 손가락 스크롤·핀치 줌 | 충족(S4-T1 동작 고정) | 시험 23 |
| 5.10 「마우스로 클립을 러버밴드로 골라」 | 충족 | 시험 12·20 |
| 7.4 드래그 중 `Esc` 취소(러버밴드) | 충족 | `crates/keyscore-app/src/pianoroll_mouse.rs:55-58`, 시험 15, 시도 4 |

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음(UI 스레드 코드만)
- 제품 코드의 `unwrap`/`expect`: 없음(`arrangement/mouse.rs`, `arrangement_mouse.rs`)
- 에러가 삼켜지는 곳: `create_clip_at`의 `new_clip_span`이 `None`이면 말없이 돌아간다(`arrangement_mouse.rs:380-382`). 누른 틱이 클립 안이면 클립 위 분기로 가므로 실제로는 닿지 않는다. `apply_edit` 실패는 그 함수가 상태줄에 알린다.

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 차단 | 더블클릭(클립 위)이 누른 클립이 아니라 커서 칸(스텝으로 내린 틱)의 클립을 연다. 시작이 스텝에 맞지 않는 클립(가져온 MIDI, 스텝을 바꾼 뒤, T4b의 `Cmd` 자유 이동)에서 앞 클립이 열린다. 결정 3절 6 「커서를 누른 칸(그 클립 안)에 둔 채」의 전제가 깨지고 REQ 7.4 「클립 안으로 들어감」·MS-5 「마우스 조작은 마우스 위치 기준」 미충족. 누른 클립 안의 틱(예: 내린 칸이 클립 밖이면 클립 시작으로 올림)에 커서를 두고 열어야 한다. 시험 `double_click_on_unaligned_clip_opens_that_clip` | `crates/keyscore-app/src/arrangement_mouse.rs:108`, `:121-128` |
| 2 | 수정 | 트랙 아래 빈 자리에서 시작한 러버밴드의 직사각형이 누른 점이 아니라 마지막 트랙의 아래 변에서 시작한다. `anchor_at`이 행을 `rows - 0.001`로 자른 값을 그리기에도 쓰기 때문이다. 선택 계산은 맞지만 결정 3절 5 「누른 점과 지금 점이 마주 보는 직사각형」·MS-1 미리보기와 다르다. 범위 계산용 자르기와 그리기용 누른 점을 나눠야 한다. 시험 `band_rect_from_below_tracks_starts_at_press_point` | `crates/keyscore-app/src/arrangement/mouse.rs:42-46`, `:167` |
| 3 | 수정 | 보고서의 시험 결과와 게이트가 비어 있다(「(전체 시험 결과를 채운다)」, test·추가 게이트 미체크). 병합 조건의 자동 게이트 통과를 확인할 수 없다 | `docs/reports/s4-t4a/report.md` 「테스트 결과」「자동 게이트」 |
| 4 | 제안 | `click_count == 2`가 수식키를 보지 않아 같은 클립을 `Cmd+클릭`으로 빠르게 넣었다 빼면 두 번째가 `clip::Open`이 된다(피아노롤로 감). 결정 3절 6에 수식키 더블클릭을 적거나 수식키가 있으면 보통 `Cmd+클릭`으로 다루기를 권한다. 관찰 `obs_cmd_double_click_opens_clip_instead_of_second_toggle` | `crates/keyscore-app/src/arrangement_mouse.rs:121` |
| 5 | 제안 | 빈 곳 `Shift+누름`은 기준이 없으면 누를 때 바로 선택을 비우고 끌어도 러버밴드가 없다. 결정 3절 4 「보통 클릭과 같다」의 보통 빈 곳 클릭은 뗄 때 비우고 끌면 러버밴드다. 문구와 맞추거나 결정에 적기를 권한다. 관찰 `obs_shift_press_on_empty_without_base_clears_and_never_bands` | `crates/keyscore-app/src/arrangement_mouse.rs:149-152` |

## 8. 판정

- [ ] 병합 가능
- [x] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다
- [x] 깨뜨리는 테스트를 실제로 실행했다
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다(`pianoroll_mouse.rs`·`selection.rs`·`window.rs`는 취소 경로 연결 한두 줄)
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음)
- [x] 스타일 지적을 적지 않았다
