# Task 보고: S4-T2a 클립 모델 연산

- PR: 로컬 브랜치 `s4/t2a-clip-model`
- 계획 파일: docs/reports/s4-t2a/plan.md
- 계획 대비 달라진 점
  - 시험 4의 「숨긴 노트 끝 넘침」: 창 바꾸기는 노트의 절대 위치를 지키므로 숨긴 노트가 넘칠 수 없다(창을 u64 끝 근처로 옮기면 노트는 모두 시작 앞에 숨는다). 그래서 시험은 「멀리 옮긴 창에서 모두 앞에 숨고 되돌리면 원본」과 「끝 뒤 숨긴 노트의 절대 끝이 넘치게 클립을 옮기면(`move_clip`) 거부」를 본다.
  - 시험 21: 「합치기가 없는 수열에서 절대 위치 보존」은 클립 옮기기가 섞이면 성립하지 않는다(옮기면 노트도 옮겨진다). 창 연산(트림·분할·늘리기)만의 수열에서 절대 위치 다중집합, 옮기기를 섞은 수열에서 위치를 뺀 노트 내용(길이·음높이) 다중집합이 같음을 본다. 첫 실행이 찾은 반례가 `clip_ops_proptest.proptest-regressions`에 남았다.
  - crate 안 보조: `Track::unjoin_clips`(합치기 undo), `Track::can_place`(다른 트랙에서 옮기기 전 검사), `Clip::restore_hidden`·`clip::Hidden`(`.ksq` 읽기). 공개 인터페이스는 계획과 같다.

## 구현 요약

- `crates/keyscore-core/src/clip.rs`: 필드 `after`·`before`(숨긴 노트), 접근자 `hidden_after`·`hidden_before`, `relocated`. 창 바꾸기 `set_bounds`와 보조 함수 `repartition`(모든 노트를 옛 시작 기준의 부호 있는 위치로 보고 새 창으로 가른다. 계산은 i128). `set_length`는 `set_bounds`로, `replace_notes`의 끝도 같은 규칙으로 가른다(늘리면 되살림, undo의 줄이기는 다시 숨김). `split_at`은 끝 뒤 숨긴 노트를 오른쪽으로. `joined`는 바깥쪽 숨긴 노트만 남긴다. `extent`는 끝 뒤 숨긴 노트의 끝도 본다.
- `crates/keyscore-core/src/track.rs`: `set_clip_bounds`(사본에서 바꾼 뒤 겹침 검사), `join_clips`(바로 다음 클립만), `next_clip`, `unjoin_clips`, `can_place`. `resize_clip`은 사본에서 길이를 바꾼다(숨긴 노트 재분배가 실패할 수 있어 상태 불변을 지킨다).
- `crates/keyscore-core/src/edit.rs`: 공개 `Edit::SetClipBounds`·`JoinClips`·`MoveClipToTrack`, 내부 `Op`의 같은 셋과 `UnjoinClips`(두 원본 클립을 id로 되돌림). `MoveClipToTrack`은 목적지를 모두 검사한 뒤 원본을 지운다. `approx_bytes`·`clip_bytes`가 합치기 역의 두 클립과 숨긴 노트를 센다.
- `crates/keyscore-core/src/error.rs`: `ModelError::ClipsNotAdjacent`.
- `crates/keyscore-core/src/ksq.rs`: 클립의 `hidden_before`·`hidden_after`(노트와 같은 델타 압축 줄, 비어 있으면 쓰지 않음)를 쓰고 읽는다. 잘못된 숨긴 노트는 `tracks[i].clips[j].hidden_after[k]` 꼴 경로로 거부한다.
- 시험: `tests/clip_ops.rs`(14), `tests/clip_ops_proptest.rs`(5, 각 256 사례), `edit.rs` 안 `edit_approx_bytes_counts_new_clip_ops`.

## 테스트 결과

~~~
(전체 시험 결과는 아래 「자동 게이트」)
cargo test -p keyscore-core: 332 passed, 0 failed
~~~

구현 전 실패 확인: 시험을 먼저 커밋(8de3ca6)했고 `cargo test -p keyscore-core --no-run`이 없는 메서드·변형(E0599, `hidden_after`·`set_clip_bounds`·`join_clips`·`JoinClips` 등 69개)으로 컴파일되지 않음을 확인했다.

| 계획의 테스트 # | 실제 테스트 이름 | 상태 |
| --- | --- | --- |
| 1 | `clip_trim_end_hides_notes_and_extend_reveals_them` | 통과 |
| 2 | `clip_trim_start_hides_head_notes_and_keeps_absolute_positions` | 통과 |
| 3 | `clip_trim_start_through_note_hides_the_whole_note` | 통과 |
| 4 | `track_set_clip_bounds_rejects_overlap_zero_and_overflow_unchanged` | 통과(넘침 사례는 위 「달라진 점」) |
| 5 | `extend_clip_edit_reveals_trimmed_notes_and_undo_hides_them` | 통과 |
| 6 | `replace_notes_lengthening_reveals_hidden_and_undo_rehides` | 통과 |
| 7 | `split_gives_hidden_after_to_right_and_hidden_before_to_left` | 통과 |
| 8 | `join_adjacent_and_gapped_clips_keeps_outer_hidden_only` | 통과 |
| 9 | `join_rejects_non_neighbours_and_other_tracks` | 통과 |
| 10 | `join_undo_restores_both_clips_with_ids_and_redo_rejoins` | 통과 |
| 11 | `move_clip_to_track_keeps_id_and_rejects_overlap` | 통과 |
| 12 | `relocated_copy_keeps_hidden_notes_and_checks_overflow` | 통과 |
| 13 | `edit::tests::edit_approx_bytes_counts_new_clip_ops` | 통과(역연산 왕복도 본다) |
| 14 | `ksq_hidden_notes_round_trip` | 통과 |
| 15 | `ksq_rejects_invalid_hidden_notes_with_path` | 통과 |
| 16 | `ksq::tests::ksq_snapshot_format`(기존) | 통과(스냅샷 그대로) |
| 17 | `clip_ops_random_sequence_preserve_invariants` | 통과 |
| 18 | `clip_trim_then_restore_bounds_is_identity` | 통과 |
| 19 | `clip_split_then_join_is_identity` | 통과 |
| 20 | `clip_ops_undo_all_restores_project_and_redo_all_replays` | 통과 |
| 21 | `clip_ops_without_join_preserve_absolute_note_content` | 통과(두 단계로, 위 「달라진 점」) |

계획에 있었지만 쓰지 않은 테스트와 이유: 없음.

## 자동 게이트

- [x] `cargo fmt --all -- --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`: 통과(앱·ai의 `unused dependency` manifest 경고는 이 브랜치 이전부터 있던 것)
- [x] `cargo test --workspace --no-fail-fast`(284a3f4): 2906 passed, 10 failed, 2 ignored. 실패 10은 모두 S4-T1 보고서에 적은 CoreMIDI `-304`(`os_ports` 6, `review_s2_t6d_r3` 2 + 자식 프로세스)이고 따로 다시 돌리면 통과했다(6·6). 앱 시험(Step 이어 쓰기·클립보드·곡 끝 등 `ExtendClip`을 쓰는 것 포함)은 모두 통과
- [x] `cargo deny check`: advisories·bans·licenses·sources ok
- [x] `scripts/check-deps.sh` ok, `check-deps.test.sh` 16, `bench-check.test.sh` 8 통과
- [x] 벤치 10% 회귀(`python3 -I scripts/bench-check.py`): 두 번째 실행 통과(모두 ±7% 안: `arrangement/scene_64x200` +1.9%, `scene_labels_5x36` +6.7%, `ksq/read` -0.7%, `ksq/write` +0.8%, 나머지 ±1%). 첫 실행은 전체 시험 직후라 `arrangement/scene_64x200` +11.5%, `ksq/read` +10.8%, `ksq/write` +13.0%로 실패했다. 잡음인지 보려고 같은 때 `main`(3d56829)도 재었더니 `pianoroll/scene_10k_notes` +74%, `arrangement` +31–35%로 실패했다(이 브랜치가 바꾸지 않은 코드). 이 Mac의 벤치는 직전 부하에 따라 10%를 넘게 흔들린다. 바뀐 경로는 `.ksq` 클립마다 빈 목록 검사 둘과 키 꺼내기 둘이라 노트 수에 비례하는 비용이 없다

## 알려진 한계

- 숨긴 노트는 화면에 보이지 않는다(배치 뷰·피아노롤 모두). REQ가 요구하지 않으며 필요하면 S4-T4 이후.
- `ExtendClip`이 숨긴 노트를 되살리므로, 트림한 클립 끝에서 Step으로 이어 쓰면 숨겨 둔 노트가 함께 돌아온다(REQ 「다시 늘리면 돌아온다」 그대로). Step 고스트(S4-T1)는 늘어나는 범위만 그린다.
- 합치기는 안쪽 숨긴 노트(왼쪽의 끝 뒤, 오른쪽의 시작 앞)를 버린다(결정 3절 3). undo로 되돌릴 수 있다.
- 시작 앞에서 시작해 창 안으로 이어지는 노트는 통째로 숨는다(노트 중간부터 울리지 않음, 결정 2절 5).
- 숨긴 노트는 텍스트(KeyScore Text)·SMF로 내보내지 않는다(들리지 않는 내용).
- 레인 보간(CTL-7)은 클립에 레인이 생기는 S6-T3.

## 리뷰어에게

- 먼저 볼 곳: `clip.rs`의 `repartition`(부호 있는 위치 계산과 세 목록 가르기)과 `replace_notes` 끝의 재분배. undo의 줄이기가 「앞에서 되살린 노트만」 다시 숨기는지가 핵심이다.
- `Op::MoveClipToTrack`(`from == to`는 `move_clip`, 아니면 목적지 `can_place` 검사 → 원본 지우기 → `insert_clip_with_id`). 중간 실패가 없도록 검사를 앞에 모았다.
- `Track::unjoin_clips`의 `fits` 조건(합친 클립이 두 원본 구간을 정확히 덮는가).
- `.ksq` `hidden_before`의 첫 원소는 「거꾸로 잰 거리」의 델타다(정렬 순서가 거리 오름차순).
- 앞 노트의 거리는 `Note::start`에 담는다(별도 타입을 만들지 않았다). 공개 접근자 문서에 적었지만 오해하기 쉬운 표현이다.

## 리뷰 대응

### 리뷰 1 (`review-1.md`, 병합 가능)

| # | 종류 | 대응 | 커밋 |
| --- | --- | --- | --- |
| 제안 1 | 받음 | `set_clip_bounds` 문서에 시작 앞 노트의 「거리 + 길이」 넘침을 적음 | 42beb5e |
| 제안 2 | 받음(문서) | 결정 3절 3에 「왼쪽 꼬리는 합친 뒤 울린다, Q1을 위해 남김」을 보완 | 42beb5e |
| 제안 3 | 받음(문서) | 결정 4절 11: 되살아난 노트와 새 노트의 겹침은 v1에서 그대로 둔다(모델이 겹침을 허용, REQ 「다시 늘리면 돌아온다」). T2b 계획 함수가 늘린 뒤의 노트를 볼지는 실사용에서 다시 본다 | 42beb5e |
| 제안 4 | 보류 | proptest 수열에 `ReplaceNotes`·`RemoveNote`·`ReplaceNote`·묶음을 더하는 일은 T2b 계획 함수(밀기·복제)의 속성 시험과 함께 한다 | — |
| 제안 5 | 받음(기록) | `.ksq`의 창 안 `hidden_after`는 지금처럼 거부한다. 출시 전이고 옛 판이 이 키를 보존한 채 클립을 늘린 파일은 아직 없다. 출시 뒤 형식 호환 정책(S8)에서 「창 안으로 들어온 숨긴 노트는 되살림」으로 너그럽게 할지 본다 | — |
| 범위 밖 1 | 후속 | keyscore-text `project.rs` `CLIP_KEYS`에 `hidden_*`가 없어 텍스트 내보내기가 숨긴 노트를 「모르는 키」 손실로 보고한다. HANDOFF 후속 | — |
| 범위 밖 2 | 후속 | keyscore-midi `smf/report.rs`가 트림으로 숨긴 노트를 손실로 세지 않는다. HANDOFF 후속 | — |
