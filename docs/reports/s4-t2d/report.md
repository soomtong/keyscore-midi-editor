# Task 보고: S4-T2d 배치 뷰 vim 클립 단위

- PR: 로컬 브랜치 `s4/t2d-arrangement-vim`
- 계획 파일: docs/reports/s4-t2d/plan.md
- 계획 대비 달라진 점
  - 키 컨텍스트 경로 상수(`OPERATOR_PATH`·`VISUAL_PATH`와 배치 뷰 둘)를 `const`에서 `static`으로 바꿨다. 붙든 경로(`held`)를 `std::ptr::eq`로 견주는데, `const` 참조는 쓰는 자리마다 다른 주소가 될 수 있다. 배치 뷰 경로를 더해 쓰는 자리가 늘자 피아노롤 대기 입력 시험 14개(`review_s3_t3c_r2`·`r3`·`r4`)가 깨졌고, `static`으로 바꾸니 모두 통과했다. 옛 코드는 우연히 같은 주소였다.
  - 기존 시험 하나의 기대값을 바꿨다(지우지 않음). `tests/vim_operators.rs`의 `operator_in_arrangement_says_piano_roll`은 이제 `operator_in_arrangement_works_on_clips`다. 옛 시험은 「배치 뷰에서는 피아노롤에서 쓴다」는 한계를 고정했고, 이 Task가 그 한계를 푼다.
  - 자체 점검에서 시험을 하나 더했다(`clip_keys_on_visual_selection_end_visual_and_keep_selection`). 비주얼 중 클립 키(`Alt+l` 등)는 비주얼을 끝내고 선택을 남긴다. 그대로 두면 커서가 클립을 따라갈 때 낡은 기준 칸으로 선택이 다시 계산된다. 결정 6절 6의 「선택이 있으면 바로 작용」을 클립 키로 넓힌 것이다.

## 구현 요약

- `src/arrangement/vim.rs`(새, 순수): `motion_clips`(현재 트랙에서 [앞, 뒤) 또는 [앞, 뒤]와 겹치는 클립), `object_clips`(`a c` 커서 클립, `i b` 커서 마디, `i n`은 `None`), `visual_clips`(트랙 = 줄: `v` 줄 단위, `V` 트랙 전체, `Ctrl+v` 직사각형, 끝 틱 포함).
- `src/arrangement_vim.rs`(새): `apply_clip_operator`(대상 → `arrange::plan_delete` 또는 클립 클립보드, `c`는 Step 진입, 커서는 범위 앞으로, `LastEdit::ClipOperator`), 배치 뷰 비주얼 토글·끝·다시 계산·텍스트 객체, `settle_arrangement_visual`.
- `src/vim.rs`: vim 상태를 Normal 모드 전체로 넓혔다(`in_vim_normal`). 배치 뷰 경로 `Normal > Arrangement > Operator`·`... > Selection > Visual`, 상태줄 이름. `apply_operator`·`run_motion`·`apply_object`·`toggle_visual`이 배치 뷰로 갈라진다. 대기 중 허용 모션에 클립 경계가 든다.
- `src/pianoroll/vim.rs`: `Motion::PrevClipBoundary/NextClipBoundary`(Exclusive, 카운트 씀).
- `src/arrangement_window.rs`: `h` `l` 처리기가 `run_motion`을 지나 카운트·오퍼레이터를 받는다. `j` `k`는 카운트만큼 옮기고 끝에서 멈춘다. 칸을 누르면 비주얼이 끝난다.
- `src/arrangement/mod.rs`: `ArrangementState`에 `visual: Option<(VisualKind, Spot)>`.
- `src/selection.rs`·`src/window.rs`·`src/note_ops.rs`: 커서 이동·트랙 바꾸기 때 비주얼 다시 계산, 빈 비주얼도 FSM 선택 중, `Esc`·모드 바뀜·밖에서 정한 선택이 비주얼을 끝냄, `.`의 뷰 구분.
- `assets/keymaps/vim.json` `Normal > Arrangement`: `w` `b` `e` → 클립 이동, `H` `L` `<` `>` → 클립 끝 트림.
- 결정 `2026-12-11-s4-t2-clip-operations.md` 6절(에이전트 해석, 사람 확인 대기).

## 테스트 결과

~~~
cargo test -p keyscore-app --test arrangement_vim_pure: 14 passed (proptest 2 포함)
cargo test -p keyscore-app --test arrangement_vim: 17 passed
cargo test -p keyscore-app --test vim_operators: 23 passed
review_s3_t3c_r2 / r3 / r4: 19 / 17 / 20 passed
arrangement_clip_keys / arrangement: 14 / 23 passed
cargo test --workspace --no-fail-fast(2a294ca): 3030 passed, 11 failed
  실패는 모두 알려진 MIDI `-304`(`MIDIClientCreate`)·부하 시간 시험: keyscore-app review_s2_t6d_r3,
  keyscore-midi review_s1_t2_r2, review_s3_t8_r3. 따로 돌리면 6 / 9 / 3 passed
~~~

| 계획의 테스트 # | 실제 테스트 이름 | 상태 |
| --- | --- | --- |
| 1 | `motion_clips_exclusive_range_takes_overlapping_clips_on_track`, `motion_clips_empty_range_or_gap_has_no_target`, `motion_clips_inclusive_range_takes_clip_at_destination`, `motion_clips_pitch_reach_and_other_tracks_are_excluded` | 통과 |
| 2 | `object_clips_around_clip_is_cursor_clip`, `object_clips_inner_bar_takes_clips_overlapping_bar`, `object_clips_inner_note_is_none` | 통과 |
| 3 | `visual_clips_char_on_one_track_is_inclusive_tick_range`, `visual_clips_char_across_tracks_reads_tracks_as_lines`, `visual_clips_line_takes_whole_tracks`, `visual_clips_block_is_rectangle_with_end_tick`, `visual_clips_rows_past_last_track_are_ignored` | 통과 |
| 4 | `visual_clips_char_is_subset_of_line_and_block_covers_band`, `motion_clips_overlap_the_range_and_stay_on_track`(proptest) | 통과 |
| 5 | `count_moves_clip_boundaries_and_tracks` | 통과 |
| 6 | `d_l_deletes_cursor_clip_and_d_b_deletes_previous` | 통과 |
| 7 | `count_multiplies_operator_and_motion` | 통과 |
| 8 | `d_j_cancels_operator_without_moving` | 통과 |
| 9 | `dd_and_yy_act_on_cursor_clip_or_selection` | 통과 |
| 10 | `d_a_c_deletes_clip_block_and_y_i_b_copies_bar_clips` | 통과 |
| 11 | `d_i_n_cancels_with_message` | 통과 |
| 12 | `c_w_deletes_and_enters_step` | 통과 |
| 13 | `v_extends_over_tracks_as_text_lines`, `shift_v_selects_whole_tracks`, `ctrl_v_selects_rectangle` | 통과 |
| 14 | `visual_then_d_deletes_and_ends_visual`, `escape_and_same_key_end_visual` | 통과 |
| 15 | `dot_repeats_clip_operator_and_refuses_other_view` | 통과 |
| 16 | `vim_shift_h_l_trim_clip_end_and_shift_j_joins` | 통과 |
| 17 | `default_preset_arrangement_unchanged` | 통과 |
| (추가) | `clip_keys_on_visual_selection_end_visual_and_keep_selection` | 통과 |

계획에 있었지만 쓰지 않은 테스트: 없음.

## 자동 게이트

- [x] fmt
- [x] clippy -D warnings
- [x] test(전체 실행의 실패 11개는 알려진 MIDI `-304`·부하 시간 시험이고 따로 통과)
- [x] deny(`RUSTSEC-2026-0543` ignore는 맞는 crate 없음 경고만, 이전과 같음)
- [x] `scripts/check-deps.sh`, `scripts/check-deps.test.sh`, `scripts/bench-check.test.sh`

## 알려진 한계

- 결정 6절 8: 기본 프리셋 클립 키(`Alt` 조합·트림·복제·`x`)의 `.` 반복, `D` `Y` `C` `X`의 클립판은 없다.
- 피아노롤에서 기억한 `LastEdit::Action`(예: 노트 `x`)을 배치 뷰의 `.`이 되풀이하지 않는다(상태줄로 알림). S4-T2c까지는 `.`이 배치 뷰에서 아예 거부됐으므로 퇴행은 아니다.
- `W` `B` `f` `F` `E`는 배치 뷰에서도 노트 기준 모션이다(숨은 피아노롤 커서의 노트). 오퍼레이터와 결합하면 그 틱 범위의 클립에 작용한다.
- `K`(노트 정보)는 배치 뷰에서 뜻이 없다(기존 알림 그대로).

## 리뷰어에게

- 결정 6절의 「트랙 = 줄」 비주얼이 피아노롤의 읽기 순서((틱, 음높이))와 다르다. 이유는 6절 첫 문단에 있다.
- `vim.rs`의 키 가로채기는 이제 배치 뷰에서도 모든 키를 본다(대기가 없으면 그대로 통과). 붙든 경로 비교와 `static` 변경을 봐 달라.
- 비주얼 중의 클립 키·문서 변경(undo)·트랙 순서 바꾸기에서 선택과 기준 칸이 어떻게 되는지가 가장 깨지기 쉬운 곳이다.

## 리뷰 1 대응

판정 「수정 후 재리뷰」(`review-1.md`, 시험 `tests/review_s4_t2d.rs`).

| 지적 | 대응 | 커밋 |
| --- | --- | --- |
| 1 수정: 트랙 순서 바꾸기 뒤 비주얼 선택이 낡음 | `selection_document_changed`가 비주얼이면 다시 계산한다. `brk_visual_selection_stale_after_track_reorder` 통과 | 비주얼 다시 계산 커밋 |
| 2 수정: undo 뒤 비주얼 선택이 낡음 | 1과 같은 변경. `brk_visual_selection_stale_after_undo` 통과 | 같은 커밋 |
| 3 수정: 대기 중 메뉴 편집 뒤 대기가 남음 | 배치 뷰에서 문서가 바뀌면 대기를 끝낸다. 피아노롤은 메뉴 모션이 대기에 작용하는 S3-T3c 동작(`menu_motion_still_applies_after_fix`)을 지키려고 그대로 둔다. `brk_pending_operator_survives_menu_clip_action` 통과 | 대기 끝내기 커밋 |
| 4 제안: Step 중 메뉴 `.`이 클립 오퍼레이터를 돌림 | 받아들였다. 배치 뷰 분기는 Normal 모드에서만, Step이면 배치 뷰 편집 거부 문구. 피아노롤 Step의 같은 동작은 S3-T3c부터 있던 것이라 범위 밖(후속) | `.` Normal 한정 커밋 |
| 5 제안: 마지막 클립에서 `d w` | 동작은 그대로 두고 결정 6절 2에 「갈 곳이 없으면 대상 없음」과 이유를 적었다 | 이 커밋 |

리뷰 시험 전체(`review_s4_t2d`) 15 passed. `arrangement_vim` 17, `vim_operators` 23, `review_s3_t3c_r2/r3/r4` 19/17/20 passed.

## 리뷰 2 대응

판정 「수정 후 재리뷰」(`review-2.md`, 시험 `tests/review_s4_t2d_r2.rs`). 두 지적 모두 리뷰 1 수정이 연 길이다.

| 지적 | 대응 |
| --- | --- |
| 1 수정: 비주얼 중 텍스트 객체로 좁힌 선택이 문서 변경 뒤 기준 칸 ↔ 커서 칸 범위로 덮임 | 텍스트 객체가 고른 선택을 고정(`ArrangementState::visual_pinned`)한다. 문서가 바뀌면 없어진 클립만 빼고, 커서가 움직이면 고정이 풀려 다시 계산한다(피아노롤 비주얼의 객체 뒤 동작과 같다). `brk_visual_object_selection_overwritten_by_document_change`, `brk_visual_around_clip_selection_overwritten_by_undo` 통과 |
| 2 수정: 문서를 바꾸지 않거나 거부된 메뉴 클립 동작 뒤 대기가 남음 | 「문서 변경」 대신 클립 처리기의 입구(`clip_key`, `clip_targets`)에서 대기를 끝낸다. GPUI에 모든 Action을 잡는 캡처가 없어 처리기에서 한다. 리뷰 1의 「문서가 바뀌면 끝냄」은 트랙 뮤트처럼 클립 처리기가 아닌 편집을 위해 남긴다. `brk_pending_operator_survives_non_editing_menu_action`, `brk_pending_operator_survives_refused_menu_clip_action` 통과 |

남는 것(범위 밖, 후속): 피아노롤 대기도 문서를 바꾸지 않는 메뉴 동작 뒤 남는다(S3-T3c부터, 리뷰 2가 같은 길로 보고). 클립 처리기가 아닌 배치 뷰 메뉴 동작(줌 등) 뒤에도 대기가 남지만, 문서를 바꾸지 않고 다음 키가 범위가 되는 것은 vim의 대기와 같다.

리뷰 시험 `review_s4_t2d_r2` 12, `review_s4_t2d` 15, `arrangement_vim` 17, `arrangement_clip_keys` 14, `vim_operators` 23 passed.

## 리뷰 3 대응

판정 「병합 가능」(`review-3.md`, 시험 `tests/review_s4_t2d_r3.rs` 14 passed).

- 제안 1(고정된 비주얼에서 기준 트랙이 undo로 사라지면 VISUAL이 남고, 다음 커서 이동이 선택을 말없이 비움): 거절한다. 데이터 손실이 없고, 다음 이동에서 바로 맞춰진다. 리뷰 상한(3회)에 닿아 고친 동작을 다시 확인할 리뷰가 없으므로 지금 동작을 고정한 `rev_pinned_visual_with_vanished_anchor_track`을 그대로 둔다. 후속으로 남긴다(고치면 그 시험의 기대값도 함께 바꾼다).
- 제안 2: 리뷰 2 대응의 「남는 것」과 같다(범위 밖, 후속).

## 병합 전 전체 시험

`cargo test --workspace --no-fail-fast`(리뷰 3 대응 뒤): 3072 passed, 10 failed. 실패는 모두 알려진 MIDI `-304`(`MIDIClientCreate`)로 keyscore-app `review_s2_t6d_r3`, keyscore-midi `review_s1_t2_r2`이고 따로 돌리면 6 / 9 passed.
