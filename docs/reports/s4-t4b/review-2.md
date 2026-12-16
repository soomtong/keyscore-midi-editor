# 적대적 리뷰: S4-T4b 배치 뷰 클립 드래그 이동·조절 (리뷰 2회차)

- 리뷰어 세션: 구현자와 다른 세션(구현 맥락을 물려받지 않은 새 에이전트). 1회차 리뷰어와도 다른 세션이다
- 대상 커밋: `a161548`(브랜치 `s4/t4b-clip-mouse-drag`). 1회차 이후 변경은 `9236535..a161548`(`ed3a484` 제품 코드 한 곳, `a161548` 결정·보고서)

## 1. 코드만 읽고 적은 「내가 검사할 것」

시험 파일을 열기 전에 `9236535..a161548`의 diff와 `arrangement_mouse.rs`의 누름·끌기·뗌, `arrangement_vim.rs`의 `settle_arrangement_visual`·`end_arrangement_visual`, `selection.rs`의 `sync_selection_mode`, `window.rs`의 `set_clip_selection`만 읽고 적었다.

1. 지적 1 수정: `v`로 고른 클립을 누르고 끌지 않고 떼면 비주얼은 끝나고 선택은 그 클립으로 접히는가. 모드 FSM은 선택 중으로 남는가.
2. 비주얼 중 빈 칸·트랙 아래 빈 자리 누름: 누름에서 비주얼이 끝나고, 뗄 때 선택이 비며 모드 FSM도 선택 없음으로 돌아가는가(선택이 남은 채 모드만 어긋나지 않는가).
3. 비주얼 중 `Cmd`·`Shift` 누름: 이제 선택이 남으므로 넣기·빼기·넓히기가 비주얼 선택에 작용한다. 그 결과가 결정 3절 3·4와 맞는가.
4. 비주얼 중 러버밴드: `before`가 비주얼 선택이 된다. 밴드 중 `Esc`가 비주얼 선택으로 돌리되 비주얼을 되살리지 않는가. 끝까지 끌면 밴드 선택만 남는가.
5. `V`(줄)·`Ctrl+v`(블록) 비주얼로 여러 트랙을 고른 뒤 끌기: 선택 전부가 같은 양만큼 옮겨지는가.
6. 빈 칸에서 시작한 비주얼(선택 없음, 비주얼만 있음, 모드는 선택 중)에서 클립·빈 곳 누름: 모드 FSM이 바르게 바뀌는가.
7. 비주얼 선택을 끄는 중 `Esc`, 끈 뒤 `u`, 끈 뒤 다시 `v`(옛 기준 칸이 돌아오지 않는가), 비주얼 중 더블클릭(첫 누름이 비주얼을 끝내도 둘째 누름이 클립을 여는가).
8. 오퍼레이터 대기(`d`) 중 끌기: 대기가 끝나 다음 이동 키가 범위가 되어 지우지 않는가.
9. 지적 2 반론: 「트랙마다 기준을 잡으면 MS-2가 깨진다」는 맞지만, 공통 기준 규칙이 「겹치지 않는데 대상 자체를 더 민다」 경우까지 만드는가.
10. 지적 4 반론의 전제: 바꾸지 않는 `SetClipName`도 undo 단위를 쌓는가.
11. 1회차가 다루지 않은 곳: `Alt` 복제 뒤 사본 찾기(`plan.placed` 순서 = 대상 순서인가), `clip_drag_shift`의 끝·시작 보정, 끄는 중 키가 선택을 바꾸는 경우.

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 비주얼 + 클릭(끌지 않음) | 부분 | `vim_visual_ends_on_press`는 선택 밖 클립 클릭만 본다. 선택 안 클릭·모드 FSM 없음 → 추가 |
| 2 비주얼 + 빈 곳 누름 | 없음 | 추가 |
| 3 비주얼 + `Cmd`·`Shift` | 없음 | 관찰 추가 |
| 4 비주얼 + 러버밴드·`Esc` | 없음 | 추가 |
| 5 `V`·`Ctrl+v` 뒤 끌기 | 없음 | `v`만 있다(1회차 리뷰 시험) → 추가 |
| 6 빈 칸 비주얼 | 없음 | 추가 |
| 7 `Esc`·`u`·다시 `v`·더블클릭 | 부분 | `Esc`·undo는 비주얼 없이만 있다 → 추가 |
| 8 오퍼레이터 대기 + 끌기 | 없음 | 추가 |
| 9 공통 기준 자리의 더 강한 경우 | 부분 | 1회차 관찰은 대상 밖 클립이 밀리는 경우만 → core 관찰 추가 |
| 10 무변화 `SetClipName` | 없음 | core 관찰 추가 |
| 11 사본 순서·끝 보정 | 있음 | `plan_place`가 `items` 순서로 돌려준다(`arrange.rs:352`), 보정은 `arrangement_drag_pure` |

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | `v l l` 뒤 A 클릭(끌지 않음) | 못 깨뜨림: 비주얼 끝, 선택 A, 모드 선택 중 | app `visual_click_selected_clip_collapses_and_mode_stays_selected` |
| 2 | `v l l` 뒤 빈 칸 누름·뗌 | 못 깨뜨림: 누름에서 비주얼 끝, 뗄 때 선택·모드 비움 | app `visual_click_empty_cell_clears_selection_and_mode` |
| 3 | `v l l` 뒤 트랙 아래 빈 자리 클릭 | 못 깨뜨림 | app `visual_click_below_tracks_clears_selection` |
| 4 | `v l l` 뒤 B를 `Cmd+클릭` | A만 남음(관찰, 결정 3절 3대로) | app `obs_visual_cmd_click_selected_clip_removes_only_it` |
| 5 | `v` 뒤 B를 `Shift+클릭` | A·B(관찰, 결정 3절 4대로) | app `obs_visual_shift_click_extends_from_visual_selection` |
| 6 | `v l l` 뒤 러버밴드 중 `Esc` | 비주얼 선택(A·B)으로 돌아가고 비주얼은 꺼진 채(관찰, 결정 5절 12 「누르기 전(누름 처리 뒤)」대로) | app `obs_visual_band_then_escape_restores_visual_selection` |
| 7 | `v l l` 뒤 러버밴드를 끝까지 | 못 깨뜨림: 밴드 선택(D)만 | app `visual_band_release_replaces_selection` |
| 8 | `V j`(두 트랙 줄 비주얼) 뒤 끌기 | 못 깨뜨림: A·B·C가 함께 4마디, D 그대로 | app `visual_line_drag_moves_all_selected_tracks` |
| 9 | `Ctrl+v l j`(블록) 뒤 끌기 | 못 깨뜨림: 고른 것 전부 4마디, 선택은 옮긴 클립 | app `visual_block_drag_moves_whole_selection` |
| 10 | `v l l` 뒤 선택 밖 C를 끌기 | 못 깨뜨림: C만 | app `visual_then_drag_unselected_clip_moves_only_it` |
| 11 | `v l l` 뒤 끄는 중 `Esc` | 못 깨뜨림: 편집·undo 없음, 선택 A·B, 비주얼 꺼짐 | app `visual_drag_escape_keeps_selection_without_edit` |
| 12 | `l v`(빈 칸 비주얼) 뒤 C 클릭 / 빈 곳 누름 | 못 깨뜨림: 모드 FSM이 누름 시점에 맞게 바뀜 | app `visual_from_empty_cell_then_click_clip_selects_only_it`, `visual_from_empty_cell_then_click_empty_clears_mode` |
| 13 | 비주얼 선택을 끈 뒤 `v` | 못 깨뜨림: 새 비주얼은 따라간 커서에서 시작, 옛 기준 칸 없음 | app `visual_drag_then_v_starts_fresh_visual_at_cursor` |
| 14 | 비주얼 중 고른 클립 더블클릭 | 못 깨뜨림: 클립이 열린다 | app `visual_double_click_opens_clip` |
| 15 | `d` 대기 중 끌기, 이어서 `l` | 못 깨뜨림: 옮기기만, 지우지 않음 | app `operator_pending_then_drag_moves_without_deleting` |
| 16 | 비주얼 선택을 끈 뒤 `u` | 못 깨뜨림: 한 번에 되돌아가고 선택은 있는 클립만 | app `visual_drag_then_undo_restores_in_one_step` |
| 17 | 여러 트랙 대상을 1마디 끌었는데 끈 자리에서 아무것도 겹치지 않음. 다른 트랙(T0)의 대상 밖 X [0, 3)이 가장 이른 대상의 새 시작(1마디)을 품음 | 결정 5절 7 문자 그대로 대상 전부가 2마디 더 간다(P [5,6) → [7,8), Q [1,2) → [3,4)). 「겹치면 뒤로 밀기」의 「겹치면」이 성립하지 않는데 민다(관찰, 제안 1) | core `obs_common_anchor_moves_targets_further_without_any_overlap` |
| 18 | `plan_drag_move`에 Δ 0 | 같은 규칙으로 대상이 옮겨질 수 있다(앱은 Δ 0이면 계획하지 않으므로 사용자 경로 없음, 관찰) | core `obs_zero_delta_plan_can_still_move_targets` |
| 19 | 같은 이름 `SetClipName` | undo 단위 하나가 쌓임. 지적 4 반론의 전제가 맞다(관찰) | core `obs_noop_set_clip_name_pushes_an_undo_unit` |

실행: `cargo test -p keyscore-app --test review_s4_t4b_r2` 17 통과(처음 실행에서 13번 시험의 내 기댓값이 틀려 1 실패: 누른 칸은 스텝으로 내린 `BAR/2`라 커서는 `4.5마디`. 기댓값을 고친 뒤 통과. 제품 결함 아님). `cargo test -p keyscore-core --test review_s4_t4b_r2` 3 통과. 회귀 확인으로 `review_s4_t4b` 9(1회차 실패 시험 포함 전부 통과), `arrangement_mouse_drag` 15, `arrangement_mouse_select` 17, `arrangement_vim` 17, `arrangement_drag_pure` 6 통과. 두 리뷰 시험 파일은 `cargo fmt --all -- --check`와 `cargo clippy -p keyscore-core -p keyscore-app --tests -- -D warnings`를 통과한다. MIDI·재생·전체 시험은 돌리지 않았다.

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 같은 트랙 클립 겹침 없음 | 없음 | 1회차 이후 core 변경 없음. 1회차의 임의 `MoveClips` 속성 시험이 그대로 통과 |
| 노트는 클립 안(숨김 노트 보관) | 없음 | 변경 없음 |
| 틱 ≥ 0 | 없음 | 변경 없음 |
| 선택 ↔ 모드 FSM 일치(앱) | 없음 | `settle_arrangement_visual`이 `sync_selection_mode`를 부른다(`arrangement_vim.rs:179`). 시험 1·2·12가 누름·뗌 시점마다 확인 |
| 오퍼레이터 대기와 선택은 함께 없음(앱, S3-T3c) | 없음 | `leave_key_state`가 `clear_operator` 뒤 `settle`, 시험 15 |
| 채널 1–16 | 해당 없음 | 트랙 속성을 바꾸지 않는다 |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 7.4 「`v`로 고른 뒤 마우스로 끌어도 된다」 | 충족 | `arrangement_mouse.rs:205`, 1회차 시험 `visual_selection_then_drag_moves_whole_selection`과 2회차 시험 8·9(`V`·`Ctrl+v`) |
| 7.4 「마우스 선택은 `v` 비주얼 모드와 같은 선택 상태」 | 충족 | 비주얼이 끝나도 같은 `ClipSelection`이 남고 `Cmd`·`Shift`·러버밴드가 그것에 작용(시험 4–7) |
| 7.4 본체 드래그(시간·트랙 이동, 마디 스냅, 겹치면 뒤로 밀기) | 충족(해석에 따름) | 결정 5절 7 = 사람이 승인한 S4-T2 붙여넣기 규칙(`2026-12-11-s4-t2-clip-operations.md` 4절 4, 「사람이 모두 승인」)과 같은 결과(1회차 동치 속성 시험). 겹침이 없는데 미는 경우가 있다(시험 17) → 제안 1로 사람 확인 목록에 예를 올릴 것 |
| 7.4 오른쪽·왼쪽 끝 드래그, `Alt` 복제, `Shift` 한 축, 드래그 중 `Esc` | 충족 | 1회차 대조와 같다. 1회차 이후 변경 없음 |
| MS-1 고스트, 놓는 순간 undo 하나 | 충족 | 시험 11·16, 1회차 시험 |
| MS-2 상대 위치 유지, 끝 조절 같은 양 | 충족 | 시험 8·9(여러 트랙 비주얼 선택이 같은 양) |
| MS-3 클립은 마디 스냅, `Cmd` 해제 | 충족 | 변경 없음 |
| MS-5 클릭하면 키보드 커서가 그 자리로 | 충족 | 시험 13(누른 칸 `BAR/2` → 따라가 `4.5마디`) |
| MS-6 끝 영역 | 충족 | 변경 없음 |
| 5.10·7.5 겹치면 뒤로 밀기 | 충족(해석에 따름) | 위 본체 드래그 항목과 같다 |

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음. 1회차 이후 변경은 `arrangement_mouse.rs` 한 줄과 문서뿐이고 `keyscore-midi`·재생 경로를 건드리지 않는다.
- 제품 코드의 `unwrap`/`expect`: 1회차 이후 추가 없음.
- 에러가 삼켜지는 곳: 1회차 기록과 같다. 새로 생긴 곳 없음.

## 7. 지적 사항

1회차 대응 판단:

- 지적 1(차단): 해결. 누름은 `settle_arrangement_visual`로 비주얼만 끝내고 선택을 남긴다. 빈 곳·트랙 아래·`Cmd`·`Shift`·러버밴드·`V`·`Ctrl+v`·빈 칸 비주얼·`Esc`·`u`·더블클릭·오퍼레이터 대기에서 새 결함을 찾지 못했다(시험 1–16). 피아노롤 누름(`pianoroll_mouse.rs` 기준 칸만 지움)과도 같은 태도다.
- 지적 2(수정) 반론: 받아들인다. 근거는 (가) 같은 규칙인 붙여넣기 밀기가 사람이 승인한 결정(S4-T2 4절 4)이고 1회차 동치 시험이 드래그 = 대상 뺀 프로젝트의 붙여넣기임을 보였다, (나) 공통 시프트 하나라 MS-2가 지켜진다. 다만 반론이 비교한 대안은 「트랙마다 기준」뿐이고, 공통 시프트를 유지하면서 실제로 겹칠 때만 미는 규칙도 MS-2를 지킨다. 그리고 공통 기준은 대상 밖 클립을 미는 것(1회차 예)을 넘어 대상 자체를 끈 자리보다 더 보낸다(시험 17). 반론이 약속한 HANDOFF 사람 확인 항목은 이 브랜치에 아직 없다(HANDOFF는 병합 뒤 `main`에서 고치는 관례라 병합을 막지는 않는다). 제안 1.
- 지적 3(수정): 보완 기록 타당. 사후 확인 방법(드래그 시작을 끈 코드로 13/15 실패, 통과한 둘은 「편집 없음」 시험)이 시험의 판별력을 보인다. 제품 코드를 고치지 않는 규칙 때문에 재현하지 않았다.
- 지적 4(제안) 거절: 전제(무변화 편집도 undo 단위를 쌓는다)가 사실임을 확인했다(시험 19). 앱 경로에 빈 묶음이 없으니 거절 이유가 성립한다.
- 지적 5(제안) 수용: 결정 5절 11에 적혔고 지금 동작(1회차 관찰 시험)과 맞다.

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 제안 | 공통 기준 자리 규칙은 「겹치지 않는데도 대상 전부를 끈 자리보다 더 민다」. 예: T0에 대상 밖 X [0, 3마디)와 대상 P [4, 5), T1에 대상 Q [0, 1). 1마디 끌면 P [5, 6)·Q [1, 2)는 어디와도 겹치지 않는데, X가 Q의 새 시작(1마디)을 품어 둘 다 2마디 더 가서 P [7, 8)·Q [3, 4)가 된다. 고스트가 이를 보여 주므로 데이터 손실은 아니다. 병합 뒤 HANDOFF 「사람 확인(S4-T4b)」 줄에 이 예와 1회차 예(대상 밖 클립이 밀림)를 함께 올리고, 결정 5절 7에도 한 줄로 적어 둘 것. 사람이 「겹칠 때만 민다」로 보면 그때 바꾼다 | `crates/keyscore-core/src/arrange.rs:477-487`, `docs/decisions/2026-12-15-s4-t4-clip-mouse.md:64` |
| 2 | 제안 | `plan_drag_move`는 Δ가 0이어도 같은 규칙으로 대상을 옮길 수 있다(시험 18). 앱은 Δ 0이면 부르지 않아 사용자 경로는 없다. 공개 함수이니 문서 주석에 「Δ 0은 호출자가 거른다」를 적거나 Δ 0이면 빈 계획을 돌려줄 것 | `crates/keyscore-core/src/arrange.rs:449-456` |

## 8. 판정

- [x] 병합 가능
- [ ] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다
- [x] 깨뜨리는 테스트를 실제로 실행했다
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음)
- [x] 스타일 지적을 적지 않았다
