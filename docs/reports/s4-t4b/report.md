# Task 보고: S4-T4b 배치 뷰 클립 드래그 이동·조절

- PR: 브랜치 `s4/t4b-clip-mouse-drag`
- 계획 파일: docs/reports/s4-t4b/plan.md
- 계획 대비 달라진 점:
  - `plan_drag_copy`는 튜플 대신 `CopyPlan { edits, placed, changes }`를 돌려준다(clippy `type_complexity`).
  - `ClipDragInput`의 대상 행 범위는 `rows: (가장 위, 가장 아래)`, 트랙 수는 `track_count`다.
  - 고스트는 `Scene::drag: Vec<Ghost>`(장면 입력이 아니라 진행 중 조작에서 온다, 러버밴드와 같다).

## 구현 요약

- `keyscore-core/src/edit.rs`: 공개 편집 `Edit::MoveClips { moves: Vec<ClipMove> }`. 모든 이동을 먼저 검사하고(같은 클립 두 번, 없는 트랙·클립, 넘침) 옮길 클립을 모두 빼낸 뒤 새 자리에 넣는다. 넣다가 겹치면 되돌린다. 역은 모든 이동을 거꾸로 한 `MoveClips`다.
- `keyscore-core/src/arrange.rs`:
  - `plan_drag_move`(결정 5절 7): 대상을 뺀 트랙에서 붙여넣기 밀기 규칙을 쓴다. 기준 자리를 클립 한가운데에서 빼내고(`straddle_free`), 그 뒤 대상 밖 클립을 간격 유지로 민다. 결과는 `MoveClips` 하나이고 id·숨긴 노트가 유지된다.
  - `plan_drag_copy`(5절 9): 사본을 `plan_place`로 놓는다. 원래 클립도 대상 밖이다.
  - `plan_drag_trim`(5절 8): 같은 양을 더하고, 1틱 미만이 되는 대상은 그대로 둔다. 모두 `checked`를 거친다.
- `keyscore-app/src/arrangement/mouse.rs`:
  - `nearest_bar_line`(같은 거리는 앞).
  - `clip_drag_shift`(5절 3–6): 본체 스냅·0 앞·트랙 범위 자르기·`Shift` 한 축, 끝·시작 조절의 시작 이하(끝 이상) 보정.
  - `ghost_blocks`: 계획 편집에서 고스트를 뽑는다.
  - `Gesture::Move(ClipDrag)`, `Gesture::Clip`에 잡은 자리(`ClipGrab`)를 더했다.
- `keyscore-app/src/arrangement_mouse.rs`:
  - 누름에서 잡은 자리(`grip_at`, 끝 영역 min(6 px, 폭/3)).
  - 문턱을 넘을 때 잡은 클립이 선택에 있으면 `Move`가 된다.
  - 끌기·수식키·뷰 변화마다 다시 계획하되, 양이 같으면 건너뛴다. 문서가 바뀌었으면 취소한다.
  - 뗄 때 같은 계획을 적용한다(undo 하나). 선택·커서·현재 트랙을 따라가게 하고 출력 경고를 낸다.
- `keyscore-app/src/arrangement/element.rs`·`scene.rs`: 드래그 고스트를 Step 고스트와 같은 점선 블록으로 그리고, 거부는 거부 색이다.
- `keyscore-app/src/window.rs`: 수식키 변화를 배치 뷰에도 넘긴다.
- `keyscore-app/src/arrangement_edit.rs`: `change_warning`을 crate 안에 공개했다.

## 테스트 결과

~~~
(전체 시험 결과는 아래 「자동 게이트」)
keyscore-core arrange_drag: 15 passed (속성 2 포함)
keyscore-app arrangement_drag_pure: 6 passed (속성 1 포함)
keyscore-app arrangement_mouse_drag: 15 passed
관련 기존 시험: arrangement_mouse_select 17, arrangement_mouse_pure 6, review_s4_t4a_r1 13·r2 11·r3 10·r4 8,
arrangement 23, arrangement_clip_keys 14, arrangement_vim 17, mouse_select 26, mouse_drag 19, track_management 14 — 모두 통과
~~~

| 계획의 테스트 # | 실제 테스트 이름 | 상태 |
| --- | --- | --- |
| 1 | `move_clips_swaps_adjacent_clips_and_undo_restores`, `move_clips_crosses_tracks_keeping_id_and_hidden_notes`, `move_clips_failure_leaves_project_unchanged` | 통과 |
| 2 | `drag_move_plan_applies_and_keeps_relative_positions`(적용 뒤 undo = 처음) | 통과 |
| 3 | `drag_move_same_track_by_bars_keeps_id`, `drag_move_pushes_later_non_targets_keeping_gaps`, `drag_move_anchor_inside_other_clip_moves_past_it`, `drag_move_targets_passing_each_other_and_not_blocking_themselves`, `drag_move_to_other_track_reports_output_change_and_moved_refs`, `drag_move_multi_track_targets_shift_together` | 통과 |
| 4 | `drag_move_plan_applies_and_keeps_relative_positions` | 통과 |
| 5 | `drag_copy_keeps_original_and_treats_it_as_obstacle` | 통과 |
| 6 | `drag_trim_end_same_amount_skips_too_short_and_rejects_overlap`, `drag_trim_start_same_amount_and_before_zero`, `drag_trim_shrink_then_grow_restores_hidden_notes`, `drag_trim_plan_applies_with_one_amount` | 통과 |
| 7 | `nearest_bar_line_rounds_to_closer_and_ties_earlier` | 통과 |
| 8 | `body_snaps_grabbed_start_and_clamps`, `end_grip_keeps_end_after_start`, `start_grip_keeps_start_before_end_and_not_before_zero`, `body_shift_stays_in_bounds`, `ghost_blocks_follow_planned_edits` | 통과 |
| 9 | `drag_body_moves_selection_by_bars`, `small_drag_snaps_back_and_does_not_edit` | 통과 |
| 10, 21 | `drag_body_to_other_track_follows_and_warns`, `multi_selection_moves_together_across_tracks` | 통과 |
| 11 | `drag_body_pushes_later_clips`, `drag_clamps_at_song_start_and_last_track` | 통과 |
| 12 | `drag_right_edge_trims_all_by_same_amount` | 통과 |
| 13 | `drag_left_edge_trims_start` | 통과 |
| 14 | `alt_drag_copies` | 통과 |
| 15 | `cmd_drag_disables_snap` | 통과 |
| 16 | `shift_drag_locks_axis` | 통과 |
| 17 | `escape_during_drag_cancels` | 통과 |
| 18 | `blocked_trim_shows_blocked_ghost_and_says_why` | 통과 |
| 19 | `drag_after_cmd_toggle_out_does_nothing` | 통과 |
| 20 | `modifier_change_during_drag_recomputes_ghost` | 통과 |

계획에 있었지만 쓰지 않은 테스트와 이유: 없음.

실패 확인:
- core 시험 15개는 `todo!()` 스텁에서 15개 모두 실패하는 것을 보고 구현했다.
- 앱 시험 21개(순수 6, UI 15)는 구현 전에 썼지만 구현 전에는 따로 돌리지 않았다. 그때는 쓰는 API(`Scene::drag`, `clip_drag_shift`, `ghost_blocks` 등)가 없어 컴파일되지 않는 상태였다.
- 구현 뒤 첫 실행에서는 `ghost_blocks_follow_planned_edits` 하나가 실패했다. 시험의 기대(Δ 0 복제)가 틀렸고, 앱은 Δ 0이면 복제하지 않는다. 그래서 시험 자리를 반 마디로 고쳤다.

## 자동 게이트

- [x] fmt
- [x] clippy -D warnings
- [x] test: `cargo test --workspace --no-fail-fast`(61c842d) 3217 통과, 19 실패. 실패는 모두 MIDI·재생 바이너리(mouse_drag_preview, port_mapping, transport_bar, keyscore-midi os_ports)이고, 로그에 CoreMIDI `-304`가 9번 나온다. 따로 돌리면 1/1, 20/20, 6/6, 6/6 통과한다. os_ports는 첫 단독 실행에서 6개 모두 실패하고 두 번째에 통과했다(알려진 환경 문제, 이 브랜치는 `keyscore-midi`를 건드리지 않는다).
- [x] deny
- [ ] 단계별 추가 게이트: check-deps ok, check-deps.test 16/16, bench-check.test 8/8. 벤치는 다시 재지 않았다: 장면 빌드는 그대로이고 드래그 고스트는 끄는 동안에만 생긴다.

## 알려진 한계

- 끄는 동안 뷰 가장자리 자동 스크롤은 없다(피아노롤에도 없다).
- Δ가 0인 `Alt` 복제는 아무 일도 하지 않는다(결정 5절 9). core의 `plan_drag_copy`에 Δ 0을 주면 붙여넣기 규칙대로 제자리에 놓고 원본을 민다. 앱은 그 경우 부르지 않는다.
- 작업 중 디스크가 가득 차(여유 211 MB) 이번 작업의 빌드 캐시 `target/review`와 `target/alt/debug/incremental`을 지웠다.

## 리뷰어에게

- `Edit::MoveClips`의 되돌림(`edit.rs`의 `move_clips`)은 넣기 실패 때 넣은 것을 빼고 빼낸 것을 원래 자리에 넣는다. 「원래 상태와 같아 실패하지 않는다」는 가정이 맞는지 봐 주기 바란다.
- `plan_drag_move`의 밀기는 「대상을 뺀 트랙」 기준이다. 대상과 대상 밖 클립이 한 트랙에 섞여 엇갈리는 경우(예: 대상 둘 사이에 대상 밖 클립)를 의심해 볼 만하다.
- 끄는 동안 문서 판이 바뀌면 조작을 취소한다(러버밴드와 같은 `gesture_revision` 검사). 뗄 때 적용하는 우리 편집은 조작을 꺼낸 뒤라 이 검사에 걸리지 않는다.
- 끝 조절에서 커서는 누른 칸에 남는다(결정 5절 11). 시작 조절로 클립이 커서 뒤로 물러나면 커서가 클립 밖에 남을 수 있다.

## 리뷰 1 대응

| # | 심각도 | 대응 | 커밋 |
| --- | --- | --- | --- |
| 1 | 차단 | 고침. 칸 누름은 비주얼을 끝내되(`settle_arrangement_visual`) 고른 클립은 남긴다. S4-T2 결정 6절 6은 「누르면 비주얼이 끝난다」고만 정하고, 피아노롤도 그렇게 한다. 결정 2절 3에 한 줄 더했다. 리뷰어 시험 `visual_selection_then_drag_moves_whole_selection`가 수정 전에 실패하고 수정 뒤 통과한다. | ed3a484 |
| 2 | 수정 | 고치지 않음(반론). 여러 트랙 대상의 공통 기준 자리는 결정 5절 7이 일부러 고른 것이다. 키 붙여넣기·복제(S4-T2 결정 4절 4)와 같은 규칙이어야 「옮기기 = 잘라 붙이기」가 같은 결과를 낸다. 트랙마다 기준을 잡으면 대상끼리의 시간 관계가 트랙마다 다르게 밀려 깨질 수 있다(MS-2 상대 위치 유지). 두 규칙이 함께 에이전트 해석이므로 HANDOFF의 사람 확인 항목에 올린다. | — |
| 3 | 수정 | 보완. 앱 UI 시험의 실패를 사후에 확인했다. 드래그 시작(`Gesture::Move` 만들기)만 끈 코드로 `arrangement_mouse_drag`를 돌리면 15개 가운데 13개가 실패한다. 통과한 둘(`small_drag_snaps_back_and_does_not_edit`, `drag_after_cmd_toggle_out_does_nothing`)은 「편집 없음」을 확인하는 시험이라 그 결과가 맞다. 코드는 되돌렸다. 순서 위반 자체는 사실이라 기록으로 남긴다. | — |
| 4 | 제안 | 받지 않음. 빈 `MoveClips`는 다른 무변화 편집(같은 이름으로 `SetClipName` 등)처럼 적용되고, 계획 함수와 앱은 빈 묶음을 만들지 않는다(앱은 Δ 0이면 편집하지 않는다). | — |
| 5 | 제안 | 받아들임. 결정 5절 11에 「`Alt` 복제면 커서·현재 트랙은 누른 칸」을 적었다(지금 동작). | (이 커밋) |

## 리뷰 2 대응

판정 「병합 가능」. 제안 1(공통 기준 자리가 대상을 끈 자리보다 더 보낼 수 있음)은 결정 5절 7에 예를 적고 HANDOFF 사람 확인 항목에 올렸다. 제안 2(`plan_drag_move`는 Δ 0이어도 계획한다)는 문서 주석에 적었다. review_s4_t4b_r2 app 17/17, core 3/3.
