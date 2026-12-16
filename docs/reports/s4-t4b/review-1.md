# 적대적 리뷰: S4-T4b 배치 뷰 클립 드래그 이동·조절 (리뷰 1회차)

- 리뷰어 세션: 구현자와 다른 세션(구현 맥락을 물려받지 않은 새 에이전트)
- 대상 커밋: `62be3af`(브랜치 `s4/t4b-clip-mouse-drag`, `git diff main...s4/t4b-clip-mouse-drag`)

## 1. 코드만 읽고 적은 「내가 검사할 것」

시험 파일을 열기 전에 `edit.rs`·`arrange.rs`·`arrangement/mouse.rs`·`arrangement_mouse.rs`의 diff만 읽고 적었다.

1. `Edit::MoveClips`가 공개 편집이므로 임의 묶음(엉뚱한 출발 트랙, 같은 클립 두 번, 겹침, 자리 바꾸기)으로 불변식을 깨뜨릴 수 있는가. 실패하면 프로젝트·undo 길이가 그대로이고, 성공하면 undo·redo가 정확히 왕복하는가.
2. `move_clips`의 되돌림: 넣기 실패 때 넣은 것을 빼고 빼낸 것을 되넣는 경로가 늘 성공하는가. 숨김 꼬리(끝 뒤 노트) 때문에 길이는 들어가도 꼬리가 u64를 넘는 자리에서 원자적으로 거부되는가.
3. 같은 `apply` 묶음에서 `MoveClips` 뒤 편집이 실패하면 `MoveClips`의 역편집으로 전체가 되돌려지는가.
4. 빈 `MoveClips` 묶음이 undo 단위를 쌓는가(redo를 지우는가).
5. `plan_drag_move`가 결정 5절 7 그대로 「대상을 뺀 트랙에서 붙여넣기 밀기 규칙」인가: 대상을 뺀 프로젝트에 `plan_place`로 놓은 결과와 배치가 같은가.
6. 대상과 대상 밖 클립이 한 트랙에서 엇갈리는 경우(대상 사이에 대상 밖 클립), 여러 트랙 대상에서 전역 기준 자리가 다른 트랙의 겹치지 않는 클립을 미는가(REQ 「겹치면 뒤로 밀기」와의 차이).
7. 범위 안(0 앞 아님, 트랙 범위 안)의 이동·복제가 계획에서 거부되는 일이 없는가.
8. `plan_drag_trim`: 대상 사이 차례 의존, 1틱 미만 대상 건너뛰기, 0 앞 오류가 건너뛸 대상에서도 나는가.
9. `clip_drag_shift`: 본체 스냅 뒤 `-earliest` 자르기, 트랙 자르기의 `clamp` 패닉(최소 > 최대), 끝·시작 조절의 시작 이하 보정, 박자표 변경 마디의 `nearest_bar_line`.
10. 고스트 ≡ 놓을 때 적용: 캐시 키 `(shift, copy)`가 같은데 다른 결과가 나올 수 있는가. 뗀 자리가 마지막 끌기 자리와 다를 때, `Alt`를 뗄 때만 쥔 경우.
11. 취소: `Esc`, 끄는 중 undo(문서 판 변경), 모드·뷰 변경, 취소 뒤 뗌.
12. 선택·커서·현재 트랙 뒤처리: 본체 이동은 따라가고 복제·조절은 그대로인가. undo 뒤 낡은 (트랙, id) 선택이 남는가.
13. S4-T4a 회귀: 이미 선택된 클립 클릭(접기 보류), `Cmd+클릭`으로 뺀 클립 끌기, 그리고 REQ 7.4 「`v`로 고른 뒤 마우스로 끌어도 된다」(누름이 비주얼을 끝낼 때 선택이 남는가).

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 임의 `MoveClips` 묶음의 원자성·왕복 | 부분 | 고정 사례 3개(`move_clips_*`)뿐. 임의 묶음 속성 시험 없음 → 리뷰 시험 추가 |
| 2 숨김 꼬리 넘침 | 없음 | 넘침 사례는 길이 넘침뿐 → 추가 |
| 3 묶음 안 뒤 편집 실패 | 없음 | 추가 |
| 4 빈 묶음의 undo 단위 | 부분 | 프로젝트 불변만 본다. undo 길이는 안 본다 → 관찰 시험 |
| 5 붙여넣기 규칙과의 동치 | 없음 | 속성 시험은 겹침·상대 위치만 본다 → 동치 속성 추가 |
| 6 엇갈림·여러 트랙 기준 자리 | 부분 | `multi_selection_moves_together_across_tracks`가 D를 미는 것을 고정. 대상 사이 대상 밖 클립 사례 없음 → 관찰 추가 |
| 7 범위 안 거부 없음 | 없음 | 속성 시험은 Err을 건너뛴다(`let Ok(..) else return`) → 추가 |
| 8 끝 조절 | 있음 | `drag_trim_*` |
| 9 `clip_drag_shift` | 있음 | `arrangement_drag_pure` |
| 10 고스트 ≡ 적용 | 부분 | 단일 사례. 여러 트랙 밀기·뗀 자리 차이·뗄 때만 `Alt` 없음 → 추가 |
| 11 취소 | 부분 | `Esc`만. 끄는 중 undo 없음 → 추가 |
| 12 뒤처리 | 부분 | 복제 뒤 커서·현재 트랙, undo 뒤 선택 없음 → 관찰 추가 |
| 13 T4a 회귀·비주얼 | 부분 | `Cmd+클릭` 뺀 클립은 있음. 비주얼 선택 끌기 없음 → 추가(깨짐) |

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | 임의 `MoveClips` 묶음(출발 트랙 거짓, 중복, 겹침, 자리 바꾸기). 성공이면 겹침 없음·내용 같음·undo/redo 왕복, 실패면 프로젝트·undo 길이 그대로. `PROPTEST_CASES=5000`으로도 돌림 | 못 깨뜨림 | core `move_clips_random_batches_are_atomic_and_reversible` |
| 2 | 숨김 꼬리가 u64를 넘는 자리로, 앞 이동은 되는 묶음 | 못 깨뜨림 | core `move_clips_hidden_tail_overflow_is_rejected_and_project_unchanged` |
| 3 | `MoveClips`(자리 바꾸기) 뒤 같은 묶음의 `MoveClipToTrack`이 겹침으로 실패 | 못 깨뜨림 | core `move_clips_followed_by_failing_edit_rolls_back_whole_batch` |
| 4 | 빈 `MoveClips` | 못 깨뜨림(undo 단위 하나가 쌓임을 관찰) | core `obs_empty_move_clips_pushes_an_undo_unit` |
| 5 | `plan_drag_move` ≡ 대상 뺀 프로젝트의 `plan_place`(배치 비교, Ok/Err 일치, 범위 안이면 Ok) | 못 깨뜨림 | core `drag_move_equals_paste_rule_on_project_without_targets` |
| 6 | `plan_drag_copy`가 범위 안에서 거부되거나 원본을 잃는가 | 못 깨뜨림 | core `drag_copy_in_range_never_fails_and_keeps_originals` |
| 7 | 대상 둘 사이의 대상 밖 클립 | 못 깨뜨림(규칙대로 가장 늦은 대상 끝 뒤로 밀림을 관찰) | core `obs_non_target_between_targets_is_pushed_past_last_target` |
| 8 | 여러 트랙 대상: 다른 트랙의, 놓을 자리와 겹치지 않는 대상 밖 클립 | 결정 5절 7대로 밀림(관찰). REQ 「겹치면」과 다름 → 지적 2 | core `obs_multi_track_anchor_pushes_non_overlapping_clip_on_other_track` |
| 9 | vim `v l l`로 A·B를 고른 뒤 A를 끌기 | 깨짐: A만 옮겨지고 B는 남는다. 누름의 `leave_key_state` → `end_arrangement_visual`이 선택을 비우고 A만 고른다 | app `visual_selection_then_drag_moves_whole_selection`(실패) |
| 10 | 같은 두 클립을 클릭·`Cmd+클릭`으로 고른 뒤 끌기(대조군) | 못 깨뜨림 | app `key_selection_then_drag_moves_whole_selection` |
| 11 | 끄는 중 `cmd-z`(문서 변경) 뒤 뗌 | 못 깨뜨림 | app `undo_during_drag_cancels_and_release_does_nothing` |
| 12 | 끄는 동안 수식키 없음, 뗄 때만 `Alt` | 못 깨뜨림(복제) | app `alt_only_at_release_copies` |
| 13 | 여러 트랙 밀기의 고스트가 모두 결과에 있는가 | 못 깨뜨림 | app `ghost_matches_result_for_multi_track_push` |
| 14 | 다른 트랙으로 끈 뒤 undo: 낡은 선택이 남는가 | 못 깨뜨림(선택이 비워짐) | app `obs_undo_after_cross_track_drag_clears_selection` |
| 15 | `Alt` 복제 뒤 커서·현재 트랙 | 그대로(관찰) | app `obs_alt_copy_to_other_track_keeps_cursor_and_current_track` |
| 16 | 0에서 시작하는 대상이 섞인 왼쪽 끝 끌기 | 편집 없음(결정 5절 5대로, 관찰) | app `obs_left_trim_blocked_by_target_at_zero` |
| 17 | 마지막 끌기 자리와 다른 자리에서 뗌 | 뗀 자리로 적용(관찰) | app `obs_release_elsewhere_applies_release_point` |

실행: `cargo test -p keyscore-core --test review_s4_t4b` 8 통과(기본 사례 수와 `PROPTEST_CASES=5000` 모두). `cargo test -p keyscore-app --test review_s4_t4b` 8 통과 1 실패(9번). 기존 `arrange_drag` 15, `arrangement_drag_pure` 6, `arrangement_mouse_drag` 15, `arrangement_mouse_select` 17 통과. 두 리뷰 시험 파일은 `cargo fmt`와 `cargo clippy -p keyscore-core -p keyscore-app --tests -- -D warnings`를 통과한다.

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 같은 트랙 클립 겹침 없음 | 없음 | `Edit::MoveClips`는 모두 빼낸 뒤 `insert_clip_with_id`의 겹침 검사로 넣고, 실패하면 되돌린다(`edit.rs:928`). 임의 묶음 속성 시험으로 확인 |
| 노트는 클립 안(숨김 노트 보관) | 없음 | `Clip::relocated`가 클립을 통째로 옮겨 숨김 앞·뒤 노트가 그대로다 |
| 틱 ≥ 0, 숨김 꼬리 끝 ≤ u64 | 없음 | `Tick`은 u64, `relocated`가 `extent`로 검사(리뷰 시험 2) |
| 클립 id 유일 | 없음 | id는 전역 할당. `move_clips`는 같은 id 두 번을 거부하고 `insert_clip_with_id`가 중복을 거부한다 |
| 원자성(실패 시 상태 불변) | 없음 | 단일 편집 실패와 묶음 안 뒤 편집 실패 모두 프로젝트·undo 길이 그대로(리뷰 시험 1·3) |
| 채널 1–16 | 해당 없음 | 트랙 속성을 바꾸지 않는다 |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 7.4 본체 드래그(시간·트랙 이동, 마디 스냅, 겹치면 뒤로 밀기) | 부분 충족 | 이동·스냅은 `arrangement/mouse.rs:215`, `arrange.rs:454`. 밀기는 결정 5절 7의 붙여넣기 규칙이라 여러 트랙 대상에서 겹치지 않는 대상 밖 클립도 민다(지적 2, `arrange.rs:482`·`:515`) |
| 7.4 오른쪽 끝 드래그(끝 조절, 비파괴 트림) | 충족 | `arrange.rs:647`, `drag_trim_shrink_then_grow_restores_hidden_notes` |
| 7.4 왼쪽 끝 드래그(시작점 트림) | 충족 | `arrange.rs:647`, `drag_left_edge_trims_start` |
| 7.4 `Alt+드래그` 복제 | 충족 | `arrangement_mouse.rs:451`, `alt_drag_copies`, 리뷰 `alt_only_at_release_copies` |
| 7.4 `Shift+드래그` 한 축 | 충족 | `arrangement/mouse.rs:215`, `shift_drag_locks_axis` |
| 7.4 드래그 중 `Esc` 취소 | 충족 | `escape_during_drag_cancels`, 리뷰 `undo_during_drag_cancels_and_release_does_nothing` |
| 7.4 「`v`로 고른 뒤 마우스로 끌어도 된다」 | 미충족 | 누름이 비주얼을 끝내며 선택을 비운다(`arrangement_mouse.rs:199-206` → `arrangement_vim.rs:188-190`), 리뷰 시험 9 실패 |
| MS-1 고스트, 놓는 순간 undo 하나 | 충족 | `arrangement_mouse.rs:393`(같은 계획 함수), 리뷰 `ghost_matches_result_for_multi_track_push`. 단 「위 선택·이동·조절 표 전부」는 위 비주얼 항목 때문에 부분 |
| MS-2 상대 위치 유지, 끝 조절 같은 양 | 충족 | `drag_move_plan_applies_and_keeps_relative_positions`, `drag_trim_plan_applies_with_one_amount` |
| MS-3 클립은 마디 스냅, `Cmd` 해제 | 충족 | `arrangement/mouse.rs:145`, `cmd_drag_disables_snap` |
| MS-6 끝 영역 6 px / 폭 1/3 | 충족 | `grip_at` 재사용(`pianoroll/mouse.rs:187`) |
| 5.10·7.5 겹치면 뒤로 밀기 | 부분 충족 | 위 본체 드래그 항목과 같다(지적 2) |

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음. 이 Task는 `keyscore-midi`와 재생 경로를 건드리지 않는다(diff에 해당 파일 없음).
- 제품 코드의 `unwrap`/`expect`: 추가된 것 없음(`unwrap_or`·`ok()` 변환만).
- 에러가 삼켜지는 곳: 끄는 중 계획 실패(`arrangement_mouse.rs:393` `plan_clip_move`)는 거부 고스트로 바뀌고 이유는 뗄 때 상태줄에 나온다(결정 5절 10대로). `ghost_blocks`(`arrangement/mouse.rs:283`)는 찾지 못한 트랙·클립을 조용히 빼지만 문서 판 검사로 그런 경우가 생기지 않는다. 그 밖에 없음.

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 차단 | REQ 7.4 「`v`로 고른 뒤 마우스로 끌어도 된다」 미충족. vim 비주얼로 고른 클립을 누르면 `leave_key_state`가 `end_arrangement_visual`을 불러 선택을 비우고, 잡은 클립만 남아 그것만 옮겨진다. 피아노롤 결정(2026-10-31 2절 3 「비주얼이면 끝내고(기준 칸을 지운다)」)은 선택을 남긴다. 누름에서는 비주얼의 기준만 끝내고 선택은 남겨야 끌기가 선택 전부에 작용한다. 실패 시험 `visual_selection_then_drag_moves_whole_selection`을 이 PR에 넣고 통과시킬 것 | `crates/keyscore-app/src/arrangement_mouse.rs:199-206`, `crates/keyscore-app/src/arrangement_vim.rs:188-190` |
| 2 | 수정 | 여러 트랙 대상의 본체 이동에서 기준 자리가 모든 대상의 가장 이른 시작이라, 다른 트랙의 놓을 자리와 겹치지 않는 대상 밖 클립까지 밀린다(예: D를 한 마디 옮겼는데 다른 트랙의 A가 선택에 있다는 이유만으로 D 앞의 C가 D 뒤로 네 마디 밀린다). REQ 7.4 「겹치면 뒤로 밀기」보다 넓다. 결정 5절 7은 「에이전트 해석」이므로 이 결과를 결정 문서에 예로 적고 사람 확인을 요청하거나(결정 요청), 트랙마다 그 트랙 대상의 가장 이른 시작을 기준으로 삼도록 고칠 것. 지금 동작은 관찰 시험 `obs_multi_track_anchor_pushes_non_overlapping_clip_on_other_track`이 고정한다 | `crates/keyscore-core/src/arrange.rs:482`, `:515` |
| 3 | 수정 | 보고서에 따르면 앱 시험 21개는 구현 전 실패를 확인하지 않았다(컴파일 불가 상태). 프로토콜 「테스트를 먼저 쓰고 실패를 확인」을 앱 쪽에서 지키지 않았다. 이번 수정에서 지적 1의 시험은 실패를 확인한 상태이니, 보고서에 앱 시험의 실패 확인 방법(스텁 등)을 적거나 다음 Task부터 지킬 것 | `docs/reports/s4-t4b/report.md` 「실패 확인」 |
| 4 | 제안 | 빈 `Edit::MoveClips`가 아무것도 바꾸지 않으면서 undo 단위를 쌓고 redo를 지운다(공개 편집). 앱은 보내지 않지만, 빈 묶음은 `Ok`로 아무것도 쌓지 않게 하거나 문서에 적을 것 | `crates/keyscore-core/src/edit.rs:928` |
| 5 | 제안 | `Alt` 복제 뒤 커서·현재 트랙이 그대로라 선택(사본)이 다른 트랙에 있어도 현재 트랙은 원래 트랙이다. 결정 5절 11은 「본체 이동이면」만 정한다. 복제도 본체 끌기이므로 따라가게 할지 결정 문서에 한 줄 적을 것 | `crates/keyscore-app/src/arrangement_mouse.rs:451` |

## 8. 판정

- [ ] 병합 가능
- [x] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다
- [x] 깨뜨리는 테스트를 실제로 실행했다
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음)
- [x] 스타일 지적을 적지 않았다
