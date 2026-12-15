# 적대적 리뷰: S4-T4a 배치 뷰 마우스 선택 (리뷰 2회차)

- 리뷰어 세션: 구현자와 다른 세션(적대적 리뷰 전용 서브 에이전트, 구현 맥락과 1회차 리뷰 세션을 물려받지 않음)
- 대상 커밋: `c91c932`(브랜치 `s4/t4a-clip-mouse-select` HEAD). 1회차 이후 변경은 `609991f..c91c932`
- 깨뜨리기 시험 파일: `crates/keyscore-app/tests/review_s4_t4a_r2.rs`

## 1. 코드만 읽고 적은 「내가 검사할 것」

`arrangement/mouse.rs`, `arrangement_mouse.rs`, `git diff 609991f..HEAD`의 제품 코드와 그 코드가 부르는 `put_cursor` → `cursor_moved_quietly`(`selection.rs`), `ArrangementState::ensure_visible`·`zoom`(`arrangement/mod.rs`), 줌 키 처리기(`pianoroll_window.rs`)만 읽고 적었다. 시험 파일은 이 목록을 쓴 뒤 열었다(1회차 시험 파일은 도우미 복사용으로만 열었다).

1. 클립 시작으로 옮긴 커서(지적 1 수정)는 `put_cursor` → `cursor_moved_quietly` → `ensure_visible(커서 칸)`을 지난다. 커서 칸이 `[클립 시작, 클립 시작 + 스텝)`이라 누른 칸이 다 보여도 오른쪽 끝을 넘으면 누르는 순간 뷰가 스크롤하고, 포인터 아래 내용이 움직인다. 더블클릭의 두 번째 누름이 다른 자리(빈 곳, 다른 클립)에 떨어지는가.
2. 행을 자르지 않는 앵커(지적 2 수정): 두 점이 모두 트랙 아래면 `band_between`이 두 행을 마지막 트랙으로 잘라, 어떤 트랙과도 겹치지 않게 그린 직사각형이 마지막 트랙 클립을 고르는가(REQ 7.4 「사각형 안의 클립」).
3. 트랙 아래에서 누른 러버밴드를 끄는 동안 가로 스크롤하면 직사각형의 아래 변·왼쪽 변이 누른 점(내용 위치)을 따라가는가.
4. 결정 3절 5는 「휠·핀치·줌 키」로 뷰포트가 바뀌면 선택을 다시 계산한다고 한다. `arrangement_view_changed`는 Element의 휠·핀치 콜백만 부른다. 배치 뷰의 `view::ZoomIn/ZoomOut/ZoomReset/CenterCursor`는 `arrangement.zoom` 뒤 다시 계산하지 않는다(피아노롤 분기는 `piano_roll_view_changed`를 부른다). `cursor_moved_quietly`도 피아노롤 쪽만 다시 계산한다.
5. 수식키 두 번째 누름(제안 4): `Cmd` 빈 곳 더블클릭은 클립을 만들지 않는가. `Shift` 빈 곳 더블클릭(기준 있음)은 넓히기만 하는가. `Alt`는 빠지지 않아 연다.
6. 기준 없는 `Shift` 빈 곳 누름(제안 5): `Gesture::Empty`의 `add`는 `mods.platform`만 보므로 `Shift` 끌기는 바꾸기 러버밴드다. 다른 트랙의 선택이 빠지는가.
7. 클립 시작 커서는 `Cmd+클릭`으로 클립을 빼도 적용된다. 선택 밖 클립 안에 커서가 남는가.
8. 클립 시작 커서가 `hit` 판정(스텝으로 내리기 전 틱)과 같은 클립을 가리키는가. 내린 칸이 클립 시작 뒤면 옮기지 않는다.

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 클립 시작 커서의 스크롤 | 없음 | `click_on_unaligned_clip_moves_cursor_into_it`·`double_click_on_unaligned_clip_opens_that_clip`(r1)은 왼쪽 끝 근처라 스크롤이 없다 |
| 2 트랙 아래에만 있는 러버밴드 | 없음 | 시험 14는 트랙 1까지 올라간다. 순수 시험 1은 `band_between(a, a, 3)`이 행 2라는 것만 본다 |
| 3 트랙 아래 앵커 + 스크롤 | 없음 | r1의 직사각형 시험은 스크롤하지 않는다 |
| 4 줌 키·커서 이동 중 러버밴드 | 없음 | 시험 16은 `Shift+휠`·`Cmd+휠`만 |
| 5 수식키 두 번째 누름(빈 곳·`Alt`) | 부분 | `cmd_double_click_toggles_twice`(r1)는 클립 위 `Cmd`만 |
| 6 기준 없는 `Shift` 끌기의 바꾸기 | 부분 | `shift_press_on_empty_without_base_is_a_plain_empty_press`(r1)가 결과 선택을 본다 |
| 7 `Cmd+클릭` 빼기의 커서 | 없음 | |
| 8 클립 시작 커서와 `hit`의 일치 | 있음 | r1 시험 1·2 |

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | 오른쪽 끝 틱 = 20마디 + 400. 스텝에 안 맞는 클립 P [20마디 − 10, 20마디 + 10)의 틱 + 5를 클릭(누른 칸 [19마디 + 3/4, 20마디)는 다 보임) | 깨짐: 커서가 P 시작으로 가며 뷰가 550틱(약 14 px) 스크롤 | `press_inside_visible_cell_on_unaligned_clip_does_not_scroll`(실패) |
| 2 | 같은 자리 더블클릭 | 깨짐: 두 번째 누름이 P 뒤 빈 곳에 떨어져 P를 열지 않고 빈 클립을 만든다(undo +1) | `double_click_near_right_edge_on_unaligned_clip_opens_it`(실패) |
| 3 | 대조: 같은 칸의 빈 곳(P 앞)을 클릭 | 스크롤 없음. 스크롤은 지적 1 수정의 커서 이동 탓 | `obs_press_on_empty_in_same_cell_does_not_scroll`(통과) |
| 4 | T2 [3마디, 4마디 + 1/4) 러버밴드로 D를 고른 뒤 누른 채 `cmd-=` 두 번 | 깨짐: 포인터 아래가 14592틱(< 4마디)이 되어 직사각형은 D에 닿지 않는데 선택은 D에 남는다 | `zoom_key_during_band_recomputes_selection`(실패) |
| 5 | 행 4 → 행 5(둘 다 트랙 3개 아래) 러버밴드 | 깨짐: 직사각형은 트랙 아래에만 있는데(`band.y ≥ y_of(3)`) D를 고른다 | `band_entirely_below_tracks_selects_nothing`(실패) |
| 6 | 행 4.5에서 눌러 행 1로 끈 뒤 `Shift+휠` 반 마디 스크롤 | 못 깨뜨림(아래 변 = 누른 y, 왼쪽 변 = 3마디의 새 x) | `band_from_below_keeps_press_point_through_scroll` |
| 7 | `Cmd` 빈 곳 더블클릭 | 못 깨뜨림(만들지 않음, 선택 그대로) | `obs_cmd_double_click_on_empty_creates_nothing` |
| 8 | A 선택 뒤 T0 빈 곳 `Shift` 더블클릭 | 못 깨뜨림(A·B로 넓히기, 만들지 않음) | `obs_shift_double_click_on_empty_with_base_extends` |
| 9 | C에 `Alt` 더블클릭 | 연다(`Alt`는 빠지지 않음) | `obs_alt_double_click_on_clip_opens` |
| 10 | D 선택 뒤 T0 빈 곳에서 `Shift` 끌기 | 바꾸기 러버밴드(D 빠짐), 결정 3절 4 「보통 빈 곳 누름」대로 | `obs_shift_band_without_base_replaces_selection` |
| 11 | 스텝에 안 맞는 Y를 `Cmd+클릭`으로 빼기 | 커서는 Y 시작(선택 밖 클립 안). 결정 2절 3대로 | `obs_cmd_click_removing_unaligned_clip_moves_cursor_to_its_start` |

실행: `CARGO_TARGET_DIR=target/review cargo test -p keyscore-app --test review_s4_t4a_r2` → 7 통과, 4 실패(1·2·4·5). 같은 대상으로 `review_s4_t4a_r1`(13)·`arrangement_mouse_select`(17)·`arrangement_mouse_pure`(6)·`arrangement`(23)·`arrangement_clip_keys`(14)·`arrangement_vim`(17)·`mouse_select`(26)은 모두 통과. 시험 파일은 `cargo clippy -p keyscore-app --test review_s4_t4a_r2 -- -D warnings`와 `cargo fmt --all -- --check`를 통과한다.

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 선택은 존재하는 클립만 | 못 깨뜨림 | 문서 변경 시 조작 취소와 `retain_existing`(1회차와 같음) |
| 마우스 선택은 문서를 바꾸지 않음(빈 곳 더블클릭만 편집 하나) | 깨뜨림(의도와 다른 편집) | 시도 2: 클립 위 더블클릭이 스크롤 탓에 빈 곳 더블클릭이 되어 클립을 만든다. undo 하나로 되돌릴 수 있어 데이터 손실은 아니다 |
| 더블클릭 생성은 이웃과 겹치지 않음 | 못 깨뜨림 | 시도 2에서 만든 클립도 `new_clip_span`의 빈 구간 |
| 진행 중 조작은 Normal 배치 뷰에서만 | 못 깨뜨림 | 1회차 시도 6, 기존 시험 17·21 |
| 끄는 동안 선택 = 그린 직사각형 안의 클립(MS-1) | 깨뜨림 | 시도 4(줌 키), 시도 5(트랙 아래) |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 7.4 선택 표 클릭·`Cmd+클릭`·`Shift+클릭`(배치 뷰) | 충족 | `crates/keyscore-app/src/arrangement_mouse.rs:149-171`, `:316-384`, 시도 7–11, r1 시험 |
| 7.4 빈 곳 드래그 「사각형 안의 클립 선택. 트랙×시간」 | 부분 충족(미충족으로 셈) | `crates/keyscore-app/src/arrangement/mouse.rs:57-63`: 트랙 아래에만 있는 사각형이 마지막 트랙 클립을 고른다(시도 5) |
| 7.4 더블클릭(빈 곳) 마디 단위 빈 클립 | 충족 | `arrangement_mouse.rs:144`, `:387-420` |
| 7.4 더블클릭(클립) 클립 안으로 들어감 | 부분 충족(미충족으로 셈) | `arrangement_mouse.rs:122-133` + `crates/keyscore-app/src/selection.rs:121-124`: 오른쪽 끝 근처의 스텝에 안 맞는 클립은 첫 누름이 스크롤해 열지 못하고 클립을 만든다(시도 2). 1회차 지적 1의 왼쪽 경우는 고쳐졌다 |
| MS-1 러버밴드 미리보기 | 부분 충족(미충족으로 셈) | 줌 키로 뷰포트가 바뀌면 직사각형과 선택 강조가 어긋난다(`crates/keyscore-app/src/pianoroll_window.rs:236-240`, 시도 4). 트랙 아래 사각형(시도 5). 누른 점에서 그리기는 고쳐졌다(시도 6) |
| MS-5 마우스 조작은 마우스 위치 기준, 클릭하면 커서가 그 자리 | 부분 충족(미충족으로 셈) | 시도 1·2: 누름이 뷰를 움직여 두 번째 누름이 누른 내용이 아닌 곳을 누른다 |
| MS-7 두 손가락 스크롤·핀치 줌 | 충족 | 기존 시험 23 |
| 5.10 「마우스로 클립을 러버밴드로 골라」 | 충족 | 기존 시험 12·20 |
| 7.4 드래그 중 `Esc` 취소(러버밴드) | 충족 | 기존 시험 15, r1 시도 4 |

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음(UI 스레드 코드만, 1회차 이후 변경도 같다)
- 제품 코드의 `unwrap`/`expect`: 없음(`arrangement/mouse.rs`, `arrangement_mouse.rs`)
- 에러가 삼켜지는 곳: `extend_clips`가 트랙을 못 찾으면 `false`를 돌려 호출자가 보통 빈 곳 누름으로 다룬다(`arrangement_mouse.rs:347-349`). 누른 칸의 트랙이라 실제로는 닿지 않는다. 나머지는 1회차와 같다

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 차단 | 지적 1 수정의 부작용. 스텝에 안 맞는 클립을 누르면 커서가 `[클립 시작, + 스텝)` 칸으로 가고, `cursor_moved_quietly`의 `ensure_visible`이 그 칸을 보이려고 누르는 순간 뷰를 스크롤한다(누른 칸은 다 보여도). 포인터 아래 내용이 움직여 같은 자리 더블클릭의 두 번째 누름이 다른 곳(빈 곳)에 떨어지고, 클립을 여는 대신 빈 클립을 만든다. REQ 7.4 「더블클릭(클립) 클립 안으로 들어감」·MS-5 미충족, 원치 않는 편집. 대조 시험(같은 칸의 빈 곳)은 스크롤하지 않는다. 마우스 누름은 커서를 옮겨도 뷰를 움직이지 않거나(누른 자리는 이미 보인다) 누른 칸 기준으로만 따라가야 한다. 시험 `press_inside_visible_cell_on_unaligned_clip_does_not_scroll`, `double_click_near_right_edge_on_unaligned_clip_opens_it` | `crates/keyscore-app/src/arrangement_mouse.rs:122-133`, `crates/keyscore-app/src/selection.rs:121-124` |
| 2 | 수정 | 결정 3절 5는 누른 채 「휠·핀치·줌 키」로 뷰포트가 바뀌면 선택을 다시 계산한다고 정했지만, 배치 뷰의 줌 키(`view::ZoomIn/ZoomOut/ZoomReset`)와 `view::CenterCursor`는 `arrangement_view_changed`를 부르지 않는다(피아노롤 분기는 `piano_roll_view_changed`를 부른다). 직사각형은 새 뷰포트로 그려지는데 선택 강조는 줌 앞 범위에 남는다(MS-1). 뗄 때는 다시 계산해 최종 선택은 맞다. 커서를 옮기는 키로 뷰가 따라갈 때(`cursor_moved_quietly`)도 같다. 시험 `zoom_key_during_band_recomputes_selection` | `crates/keyscore-app/src/pianoroll_window.rs:236-240`, `:253-257`, `:270-273`, `:286-289`, `crates/keyscore-app/src/selection.rs:125-126` |
| 3 | 수정 | 지적 2 수정 뒤 직사각형은 누른 점에서 그려지지만, 두 점이 모두 트랙 아래면 `band_between`이 두 행을 마지막 트랙으로 잘라 트랙과 겹치지 않는 직사각형이 마지막 트랙 클립을 고른다. REQ 7.4 「사각형 안의 클립 선택」과 MS-1 미리보기가 어긋난다. 결정 3절 5의 「마지막 트랙 아래는 마지막 트랙으로 자름」은 트랙에 걸친 직사각형을 위한 규칙으로 읽힌다. 두 행이 모두 `rows` 이상이면 빈 범위로 하거나, 지금 동작을 유지하려면 결정에 이 경우를 적어야 한다. 시험 `band_entirely_below_tracks_selects_nothing` | `crates/keyscore-app/src/arrangement/mouse.rs:57-63`, `docs/decisions/2026-12-15-s4-t4-clip-mouse.md:37` |

1회차 지적의 수정 확인: 지적 1은 왼쪽 경우(r1 시험)에서 고쳐졌으나 위 1의 부작용을 만들었다. 지적 2는 고쳐졌고(시도 6, r1 시험) 위 3을 드러냈다. 지적 3은 보고서가 채워졌다. 제안 4·5는 결정 문구대로 동작한다(시도 7–10).

## 8. 판정

- [ ] 병합 가능
- [x] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다(1회차 시험 파일은 도우미 복사용으로만 열었다)
- [x] 깨뜨리는 테스트를 실제로 실행했다
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다(1회차 이후 변경은 `arrangement/mouse.rs`·`arrangement_mouse.rs`·시험·문서뿐)
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다(r1의 `obs_` 시험 셋은 제안 수용에 따라 새 동작을 요구하는 이름·단언으로 바뀌었고 지워지지 않았다)
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음)
- [x] 스타일 지적을 적지 않았다
