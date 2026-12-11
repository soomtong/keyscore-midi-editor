# Task 보고: S4-T2b 배치 계획 함수

- PR: 로컬 브랜치 `s4/t2b-arrange-planners`
- 계획 파일: docs/reports/s4-t2b/plan.md
- 계획 대비 달라진 점
  - 계획 함수는 돌려주기 전에 편집 묶음을 프로젝트 사본(`Document`)에 적용해 본다(`checked`). 겹침·넘침 검사를 계획 쪽에서 다시 구현하지 않고 「계획이 Ok면 적용도 Ok」를 구조로 지키기 위해서다. 키 한 번에 사본 한 번이라 비용은 문제가 되지 않는다고 보았다(노트 10만 개 프로젝트의 사본은 수 ms).
  - `plan_delete`는 지우기만 하므로 사본 검사를 하지 않는다(대상 확인으로 충분).
  - 시험 `delete_removes_targets_and_rejects_missing`을 더했다(계획 표에는 6절 지우기 시험이 빠져 있었다).

## 구현 요약

- `crates/keyscore-core/src/arrange.rs`(새 모듈, `pub mod arrange`): `ClipRef`, `ArrangeError`(모델 오류 + 이유 여섯), `TrackChange`, `Placement`. `next_bar_line`·`prev_bar_line`(박자표 맵). `plan_nudge`(기준 = 가장 이른 시작, 같은 차이, 이동 방향에 따라 편집 순서), `plan_move_track`(아래로는 아래 트랙부터, 출력이 다른 쌍 보고), `plan_trim_end`·`plan_trim_start`(마디선, 짧아지면 `TooShort`), `plan_delete`, `plan_split`(안쪽만), `plan_join`(트랙마다 이웃한 대상 구간, 하나면 다음 클립과), `plan_place`(기준 자리 빼내기 반복 → 같은 양 이동 → 트랙마다 뒤 클립 일괄 밀기 → 넣기), `duplicate_offset`(B, 시작이 든 마디), `plan_duplicate`(범위 뒤 사본을 `plan_place`로).
- 시험: `tests/arrange.rs`(11), `tests/arrange_proptest.rs`(4, 각 512 사례).

## 테스트 결과

~~~
cargo test -p keyscore-core: 362 passed, 0 failed
arrange_plans_apply_cleanly_and_keep_invariants 512 사례 가운데 Ok 계획 260(Delete 57, Duplicate 47, TrimEnd 38,
TrimStart 35, Nudge 30, Join 29, Split 11, MoveTrack 9). 임시 계측으로 한 번 잰 값이며 계측 코드는 커밋하지 않았다
~~~

구현 전 실패 확인: 뼈대(`todo!()`)와 시험을 먼저 커밋(7694a01)했고 단위 시험 11개가 모두 `todo!()`에서 실패했다.

| 계획의 테스트 # | 실제 테스트 이름 | 상태 |
| --- | --- | --- |
| 1 | `bar_lines_follow_meter_changes_and_tick_edges` | 통과 |
| 2 | `nudge_moves_all_targets_by_the_anchor_bar_delta` | 통과 |
| 3 | `nudge_rejects_overlap_with_others_and_before_zero` | 통과 |
| 4 | `move_track_moves_each_target_and_reports_channel_changes` | 통과 |
| 5 | `trim_end_and_start_by_bar_lines_and_reject_too_short` | 통과 |
| 6 | `split_at_cursor_inside_clip_only` | 통과 |
| 7 | `join_runs_of_adjacent_targets_per_track_or_cursor_and_next` | 통과 |
| 8 | `place_moves_anchor_out_of_straddled_clip_and_ripples_later_clips` | 통과 |
| 9 | `duplicate_offset_rounds_to_bars_only_when_span_reaches_a_bar` | 통과 |
| 10 | `duplicate_places_copies_after_selection_with_hidden_notes` | 통과 |
| 11 | `arrange_plans_apply_cleanly_and_keep_invariants` | 통과 |
| 12 | `place_keeps_existing_order_and_places_every_item` | 통과 |
| 13 | `duplicate_offset_properties` | 통과 |
| 14 | `arrange_random_sequence_with_note_edits_undo_all_restores` | 통과 |
| (추가) | `delete_removes_targets_and_rejects_missing` | 통과 |

계획에 있었지만 쓰지 않은 테스트와 이유: 없음.

## 자동 게이트

- [x] `cargo fmt --all -- --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo test --workspace --no-fail-fast`(3464da0): 2933 passed, 13 failed, 2 ignored. 실패 13은 모두 MIDI 클라이언트를 만드는 시험의 `MIDIClientCreate` `-304`(`files_playback` 2, `review_s2_t6d_r3` 2 + 자식, `os_ports` 6)와 부하 아래 루프 끝 시험 1(`review_s3_t8_r3`)이다. 이 브랜치는 core에 모듈만 더했다. 따로 다시 돌리니 `files_playback` 2·`review_s2_t6d_r3` 15·`os_ports` 6·`review_s3_t8_r3` 3 통과. 한 번은 `os_ports`가 따로 돌려도 실패했는데, 그때 `MIDIServer` 프로세스가 막 다시 떠 있었다(시작 13:52). 전체 실행 중 MIDI 서버가 재시작되는 동안 다른 바이너리가 `-304`를 받는 것으로 보인다(HANDOFF 후속)
- [x] `cargo deny check` ok, `check-deps.sh` ok, `check-deps.test.sh` 16, `bench-check.test.sh` 8
- [x] 벤치 10% 회귀: 두 번째 실행 통과(모두 +7.2% 이하). 첫 실행은 다른 프로그램의 부하(부하 평균 약 8) 아래서 일곱 벤치가 모두 +11–85%로 실패했다. 이 브랜치가 바꾸지 않은 `tempo_map`도 +16–19%였다

## 알려진 한계

- 밀기는 결정 4절 1의 「같은 양」을 우선한다. 박자표가 바뀌는 곳에서는 기준 클립 밖의 대상이 마디선에 맞지 않을 수 있다.
- 놓기의 기준 자리 이동은 여러 트랙 붙여넣기에서 한 트랙의 클립 때문에 모든 항목을 뒤로 보낸다(결정 4절 4).
- 놓기가 트랙마다 미는 대상은 「기준 자리 뒤에서 시작하는 기존 클립 전부」다. 놓을 클립 사이 빈 자리에 들어가 겹치지 않는 클립도 함께 밀린다(삽입처럼 간격 유지).
- 합치기는 대상 둘 이상일 때 트랙마다 묶으므로 한 트랙에서 하나만 고른 대상은 합치지 않는다(그 트랙에서는 「다음 클립과」 규칙을 쓰지 않음).
- 키·선택·클립보드·상태줄 문구는 S4-T2c.

## 리뷰어에게

- `plan_place`의 기준 자리 루프(목적지 트랙에서만 걸침을 본다)와 밀기 양(트랙의 가장 늦은 놓을 끝 − 기준 자리 뒤 첫 클립 시작).
- `plan_move_track`의 편집 순서(위로는 위 트랙부터, 아래로는 아래 트랙부터).
- `checked`가 사본에 적용하는 비용과, 계획 함수의 오류가 모델 오류와 계획 오류 가운데 어느 쪽으로 나오는지(앱이 상태줄에 그대로 보인다).
- `prev_bar_line`의 마디선 위 분기(`start < tick`이 아니면 앞 마디).

## 리뷰 1 대응(판정 「수정 후 재리뷰」)

| # | 구분 | 내용 | 대응 |
| --- | --- | --- | --- |
| 1 | 지적 | `duplicate_offset`이 명목 마디 길이를 씀 | 시작이 든 마디의 실제 길이(다음 마디선 − 그 마디 시작)로 고침. `brk_duplicate_offset_uses_actual_length_of_truncated_bar` 통과. 속성 시험 `duplicate_offset_properties`의 박자표에 마디 중간 변화를 더하고 참조 길이도 실제 길이로. 결정 4절 5 문구 보완 |
| 2 | 지적 | 트림이 결정 4절 1의 「같은 양」과 다름 | 동작 유지. 결정 4절 1에 「같은 양은 밀기·트랙 옮기기만, 트림은 대상마다 자기 마디 경계」 보완 |
| 3 | 제안 | 박자표 변화를 걸친 복제가 마디선 밖 | 결정 글대로 유지(리뷰 시험이 고정). S4-T3 이후 사용 보고가 있으면 다시 본다 |
| 4 | 제안 | 속성 시험이 Ok 사례만 검사 | 리뷰의 참조 모델 차등 시험(`rev_plans_agree_with_reference_model`)을 리뷰 시험으로 함께 커밋해 「항상 Err」 구현을 막는다. 합치기는 안쪽 숨긴 노트를 버리므로(결정 3절) 내용 보존 검사에 넣지 않았다. MoveTrack 생성기 보강은 하지 않음 |
| 5 | 제안 | 놓기가 겹치지 않던 클립도 밂 | 결정 4절 4 글대로 유지(알려진 한계에 적음) |
| 6 | 제안 | `plan_trim_start` 넘침 오류, 계획서의 중복 오류 문구 | u64를 넘으면 `Model(TickOverflow)`로 고침. 계획서 문구 고침 |
| 7 | 제안 | `checked` 이중 적용 비용 | 측정치(10만 노트 디버그 2.7 ms)로 유지 |
| - | 범위 밖 | `Placement`에 새 id 없음, 트랙마다 하나씩 고른 합치기, 결정의 모듈 이름 | 앞의 둘은 S4-T2c에서 다룬다. 모듈 이름은 결정 1절에 덧붙임 |

## 리뷰 2 대응(판정 「병합 가능」)

| # | 구분 | 내용 | 대응 |
| --- | --- | --- | --- |
| 1 | 제안 | 짧은 마디의 실제 길이를 단위로 쓰면 짧은 마디와 다음 마디를 함께 복제할 때 사본이 마디선 밖(수정 전엔 마디선) | 지금 코드는 사람이 승인한 결정 글(4절 5)대로다. 「박자표 맵으로 마디를 세어 폭 이상이 되는 첫 마디 수만큼」 규칙은 결정 글을 바꾸는 일이라 후속 결정 요청 거리로 HANDOFF에 적는다. 짧은 마디는 SMF 가져오기에서만 생긴다 |
| 2 | 제안 | `plan_trim_start(later)`의 u64 끝 `TickOverflow` | 동작 유지, 문서 주석 Errors에 `TickOverflow`를 적음. u64 끝 마지막 마디라는 실사용 밖 경계이고 리뷰 시험 `obs_trim_start_at_u64_end_reports_overflow_not_too_short`가 동작을 고정한다 |
| 3 | 제안 | 속성 시험의 참조 `bar_length`가 제품과 같은 계산을 씀 | 리뷰 2의 틱 직접 세기 참조 시험(`review_s4_t2b_r2.rs`)을 함께 커밋해 대신한다 |
