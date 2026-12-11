# 적대적 리뷰: S4-T2a 클립 모델 연산 (리뷰 1회차)

- 리뷰어 세션: 구현 세션과 다른 세션(구현 맥락 없이 계획·보고서·결정·REQ·코드만 읽고 시작). 서브 에이전트.
- 대상 커밋: `9083fe9` (브랜치 `s4/t2a-clip-model`, `main..HEAD` 4개 커밋: af51c83, 8de3ca6, 284a3f4, 9083fe9)
- 리뷰 시험: `crates/keyscore-core/tests/review_s4_t2a.rs` (15개, 모두 통과. 실패한 채 남긴 `brk_` 시험은 없다)
- 실행 환경: macOS 27.0.1, rustc 1.100.1. `CARGO_TARGET_DIR=target/review cargo test -p keyscore-core --test review_s4_t2a` 15 통과, `CARGO_TARGET_DIR=target/review cargo clippy -p keyscore-core --tests -- -D warnings` 경고 0, `cargo fmt --all -- --check` 통과. 전체 시험과 keyscore-midi·keyscore-app 시험은 돌리지 않았다(앱·midi·text 영향은 코드를 읽어 판단, 근거 줄을 적었다).

## 1. 코드만 읽고 적은 「내가 검사할 것」

`clip.rs`·`track.rs`·`edit.rs`·`ksq.rs`·`error.rs`의 변경분과 `history.rs`·`document.rs`·`transform.rs`를 읽고 `tests/clip_ops.rs`를 열기 전에 적었다. (`clip_ops_proptest.rs`는 이 목록의 7을 적기 전에 열었다.)

1. `repartition`의 부호 있는 위치(i128)와 u64 경계: 창을 u64 끝 근처로 옮길 때 앞 노트의 거리를 `Note::with_start`에 담으면 `거리 + 노트 길이`가 넘칠 수 있다. 문서(「창이나 숨긴 노트의 절대 끝이 u64를 넘으면」)와 실제 거부 조건이 같은가.
2. 실패 시 상태 불변: `set_clip_bounds`(사본), `resize_clip`(사본), `replace_notes`(`notes` 사본, 그러나 `self.after`·`self.before`는 repartition 결과로 한꺼번에), `join_clips`(`joined`가 새 값), `MoveClipToTrack`(검사 → 지우기 → 넣기). 묶음 안에서 앞 편집 성공 뒤 뒤 편집 실패 시 되돌리기가 새 Op의 역으로 정확한가.
3. undo·redo 왕복: `ReplaceNotes` 늘리기가 되살린 숨긴 노트를 undo의 줄이기가 다시 숨기는가(되살린 노트와 같은 값의 `to`가 있을 때 포함). `ExtendClip` → 되살린 노트 편집 → undo 두 번. `JoinClips` → 옮기기·트림 → undo의 `unjoin_clips` `fits`. 묶기(coalesce)로 합쳐진 단위.
4. `MoveClipToTrack`: `from == to`의 역, 다른 트랙에서 목적지 겹침 시 원본 트랙 불변, 숨긴 노트가 따라가는가, 끝 뒤 숨긴 노트의 절대 끝 넘침.
5. Q1 숨김 꼬리 불변식: 꼬리가 분할·트림 말고 생기는 길. `ExtendClip`이 되살린 노트, `ReplaceNote(s)`의 `tail_allowed`, `joined`가 왼쪽 꼬리를 오른쪽 자리로 펼치는 것(결정 3절 3의 「합친 결과 = 보이던 두 클립」 근거와 맞는가).
6. `.ksq`: 정렬 안 된·중복 숨긴 노트, 음수 델타, 거리 > 클립 시작(절대 위치 음수), 끝 뒤 노트가 창 안, 넘침. 읽기 → 쓰기 → 읽기 정규형. 옛 판이 모르는 키로 보존한 `hidden_*`가 그 뒤 클립을 늘린 파일을 새 판이 읽을 수 있는가.
7. proptest가 의미 있는 사례를 만드는가: 숨긴 노트가 실제로 생기는가, `ReplaceNotes`·`RemoveNote`·`ReplaceNote`와 여러 편집 묶음이 수열에 들어가는가.
8. 숨긴 노트의 바뀐 의미가 다른 곳과 어긋나는가: `transform::insert_notes`·`splice`(보이는 노트만 보고 덮어쓰기·밀기를 정한 뒤 `ExtendClip`/`ReplaceNotes`로 늘림), keyscore-text의 손실 보고, keyscore-midi SMF 내보내기 보고, app Step 입력.
9. `approx_bytes`: `UnjoinClips`, `clip_bytes`·`track_bytes`가 숨긴 노트를 세는가.

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1. 먼 창의 앞 노트 거리 넘침 | 부분 | `track_set_clip_bounds_rejects_overlap_zero_and_overflow_unchanged`는 짧은 노트로 `u64::MAX - 2000` 창만 본다. 긴 노트가 넘치는 사례 없음 |
| 2. 실패 시 불변 | 있음 | proptest `run`이 매 실패 편집 뒤 문서 불변을 본다. 여러 편집 묶음의 중간 실패는 없음 |
| 3. undo·redo 왕복 | 부분 | 단일 편집 수열의 전체 undo·redo는 proptest. `ReplaceNotes`는 단위 시험 하나뿐이고 proptest 수열에 없음. 묶음·coalesce 없음 |
| 4. 트랙 옮기기 | 있음 | `move_clip_to_track_keeps_id_and_rejects_overlap`. `from == to`는 없음 |
| 5. 꼬리 불변식 | 부분 | 합치기가 트림으로 생긴 꼬리를 오른쪽 자리에서 울리게 하는 것은 시험 없음 |
| 6. `.ksq` 잘못된 입력 | 부분 | 창 안 끝 뒤 노트·거리 0·넘침은 있음. 정렬·중복·거리 > 시작은 없음 |
| 7. proptest 품질 | 해당 | 숨긴 노트 발생 빈도를 재거나 강제하지 않음. `ReplaceNotes`·`RemoveNote`·`ReplaceNote`·묶음 없음 |
| 8. 다른 곳과의 어긋남 | 없음 | 보고서 「알려진 한계」가 Step 이어 쓰기의 되살림만 적음 |
| 9. 크기 계산 | 있음 | `edit::tests::edit_approx_bytes_counts_new_clip_ops` |

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | 노트 [0, 1000)을 가진 클립의 창을 [MAX-10, MAX-5)로. 창과 노트 절대 위치 모두 u64 안 | 깨짐(경미): `Err(TickOverflow)`. 거리 MAX-10에 길이 1000을 더하면 넘쳐 `Note::with_start`가 거부(`clip.rs` `repartition`의 `place`). 문서와 어긋나지만 트랙은 그대로. 제안 1 | `set_clip_bounds_far_window_with_long_head_note_is_rejected_as_overflow`(지금 동작 기록, 통과) |
| 2 | u64 끝 근처 클립의 시작 트림과 되돌리기 | 못 깨뜨림 | `set_clip_bounds_trim_start_near_u64_end_round_trips` |
| 3 | 묶음 [트림 성공, 합치기 실패(같은 id)] | 못 깨뜨림: 문서·히스토리 그대로 | `group_bounds_then_failing_join_rolls_back` |
| 4 | 한 묶음 [합치기, 다른 트랙으로 옮기기, 거기서 시작·끝 트림] → undo → redo | 못 깨뜨림 | `group_join_move_to_track_and_trim_round_trips` |
| 5 | coalesce로 묶인 [합치기], [트림]을 undo 한 번 | 못 깨뜨림 | `coalesced_join_and_trim_undo_at_once` |
| 6 | `MoveClipToTrack` `from == to`, 숨긴 노트가 따라가고 undo가 원위치 | 못 깨뜨림 | `move_clip_to_same_track_round_trips_with_hidden_notes` |
| 7 | 다른 트랙으로 옮길 때 목적지 겹침 → 원본 트랙 불변 | 못 깨뜨림 | `move_clip_to_other_track_overlap_leaves_both_tracks_unchanged` |
| 8 | `ReplaceNotes`가 늘리며 넣은 `to`가 되살아난 숨긴 노트와 같은 값 → undo·redo·undo | 못 깨뜨림 | `replace_notes_to_equal_to_revealed_hidden_note_undo_is_identity` |
| 9 | `ExtendClip`이 되살린 꼬리 노트를 `ReplaceNote`로 바꾼 뒤 undo 둘 | 못 깨뜨림 | `extend_reveal_then_edit_revealed_note_then_undo_all` |
| 10 | 분할 → 오른쪽을 멀리 옮김 → 왼쪽 늘리기 → 전체 undo | 못 깨뜨림: 왼쪽에서 되살아나는 노트 없음, 원본 복원 | `split_move_right_away_extend_left_reveals_nothing_and_undo_all` |
| 11 | 떨어진 두 클립 합친 뒤 빈 자리에 클립 넣기(unjoin `fits` 흔들기) | 못 깨뜨림: 겹침으로 거부, undo는 두 클립 | `join_then_insert_into_gap_is_rejected` |
| 12 | 끝을 줄여 생긴 왼쪽 꼬리를 가진 클립과 다음 클립 합치기, 울리는 구간 비교 | 결정의 근거와 어긋남(제안 2): 합치기 전 (0, 100, 60)이 합친 뒤 (0, 250, 60)으로 오른쪽 클립 자리에서 울린다 | `join_makes_trimmed_left_tail_audible_over_right_region`(지금 동작 기록, 통과) |
| 13 | 트림한 클립 끝에서 `transform::insert_notes`(붙여넣기·Step 이어 쓰기의 계획)로 숨긴 노트와 같은 자리에 노트 넣기 | 의미 어긋남(제안 3): 되살아난 노트 [BAR, +480) p60과 새 노트 p67이 겹쳐 둘 다 울린다 | `insert_notes_past_trimmed_end_stacks_on_revealed_hidden_note`(지금 동작 기록, 통과) |
| 14 | `.ksq`의 정렬 안 된·중복·음수 델타 숨긴 노트 | 못 깨뜨림: 정렬해 받거나 경로 담은 오류, 정규형 왕복 같음 | `ksq_unsorted_and_duplicate_hidden_notes_are_normalized` |
| 15 | `.ksq` 앞 노트 거리 5000 > 클립 시작 10 | 못 깨뜨림: 결정 2절 1대로 받고 왕복 같음 | `ksq_hidden_before_beyond_clip_start_round_trips` |

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 같은 트랙 클립 겹침 없음 | 아니오 | `set_clip_bounds`·`join_clips`(이웃만, 결과 구간은 두 원본과 사이 빈 자리)·`MoveClipToTrack`(`can_place`)·`unjoin_clips`(`fits` + `check_free`) |
| 보이는 노트 시작 < 길이, 끝 뒤 노트 시작 ≥ 길이, 앞 노트 거리 ≥ 1 | 아니오 | 모든 창 변경이 `repartition` 하나를 쓴다. `.ksq`는 `restore_hidden`이 검사 |
| 절대 끝(창·보이는 노트·끝 뒤 노트) u64 안 | 아니오 | `repartition`의 `checked_add`, `extent`가 끝 뒤 노트 포함(`relocated`·`set_start`·`move_clip`) |
| 세 목록 정렬 | 아니오 | `repartition`·`restore_hidden`이 정렬, `joined`가 `sort` |
| 꼬리는 분할·트림으로만(Q1) | 아니오(새 꼬리 생성 경로 없음) | `insert_note`는 그대로 끝까지 창 안. 되살린 노트의 꼬리는 트림(창 변경)의 결과로 결정 2절 3·4가 허용. 다만 합치기가 기존 꼬리를 펼쳐 울리게 하는 점은 제안 2 |
| 실패 시 상태 불변 | 아니오 | 사본에서 바꾸거나 검사 뒤 대입. 묶음 되돌리기는 `history.rs` `apply_all` |
| `pub` 필드 없음 | 아니오 | `Clip`의 새 필드 `after`·`before`는 비공개, 접근자만 |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 5.10 「클립을 줄이면 잘린 노트는 숨겨질 뿐 지워지지 않는다. 다시 늘리면 돌아온다」 | 충족(core) | `clip.rs` `set_bounds`·`repartition`, `replace_notes` 끝의 재분배, `Edit::SetClipBounds`·`ExtendClip`. 시험 `clip_trim_end_hides_notes_and_extend_reveals_them`, proptest `clip_trim_then_restore_bounds_is_identity` |
| 5.10 분할·합치기(`/`, `Cmd+J`) 모델 | 충족(core, 키는 T2b) | `clip.rs` `split_at`·`joined`, `track.rs` `join_clips`·`unjoin_clips`. proptest `clip_split_then_join_is_identity` |
| 5.10 다른 트랙으로 옮기기(`Alt+j/k`) 모델 | 충족(core) | `edit.rs` `Op::MoveClipToTrack` |
| 5.10 「v1의 복제는 독립 사본」 | 충족(core, 쓰임은 T2b) | `clip.rs` `relocated` |
| SEQ-2 이동·복제·분할·합치기·비파괴 트림, 겹치지 않음 | 충족(core 범위) | 위와 같음, `track.rs` `overlaps`·`check_free` |
| IO-1 `.ksq` 압축 표기, 모르는 키 보존, 없는 키 기본값 | 충족 | `ksq.rs` `note_lines`·`read_hidden`, 비어 있으면 키를 쓰지 않음(`ksq_snapshot_format` 그대로) |
| CTL-7 클립 조작의 레인 보간 | 해당 없음 | 클립에 레인이 없음(결정 2절 7, S6-T3) |

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음. 재생(`keyscore-midi/src/render.rs:75`)과 SMF(`smf/song.rs:461`)는 `notes()`만 본다.
- 제품 코드의 `unwrap`/`expect`: 변경분에 없음(`edit.rs`의 것은 모두 `#[cfg(test)]` 안).
- 에러가 삼켜지는 곳: 없음. 다만 예전 `set_length`·`replace_notes(restoring)`이 「줄이면 창 밖으로 나가는 노트가 있으면 오류」로 히스토리 어긋남을 드러내던 안전망이 「숨긴다」로 바뀌었다. 문서가 히스토리를 쥐고 있어 LIFO가 지켜지므로 지금은 문제 되지 않는다.

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 제안 | 창을 u64 끝 근처로 옮길 때 0 근처의 긴 노트가 앞에 숨으면 `거리 + 노트 길이`가 넘쳐 트림 전체가 `TickOverflow`. 창과 노트 절대 위치는 모두 유효하다. `set_clip_bounds` 문서의 넘침 조건과 다르다. 실제 곡에서는 닿지 않으므로 문서에 「앞에 숨는 노트의 거리 + 길이가 u64를 넘으면」을 더하는 것으로 충분하다. 시험 `set_clip_bounds_far_window_with_long_head_note_is_rejected_as_overflow` | `crates/keyscore-core/src/clip.rs` `repartition`의 `place`(`n.with_start(Tick::new(distance))`), `crates/keyscore-core/src/track.rs:510-516`(문서) |
| 2 | 제안 | 합치기는 안쪽 숨긴 노트를 「합친 결과 = 보이던 두 클립」을 지키려고 버리지만(결정 3절 3), 끝 트림으로 생긴 왼쪽 꼬리는 그대로 두어 오른쪽 클립 자리(와 사이 빈 자리)에서 울리게 한다. 분할 → 합치기 = 원본(Q1)을 위해서는 꼬리를 남겨야 하므로 동작을 바꾸기보다 결정 3절 3에 「왼쪽 꼬리는 남아 합친 뒤 끝까지 울린다」를 적어 두는 것을 권한다. 시험 `join_makes_trimmed_left_tail_audible_over_right_region` | `crates/keyscore-core/src/clip.rs` `joined`, `docs/decisions/2026-12-11-s4-t2-clip-operations.md` 3절 3 |
| 3 | 제안 | `ExtendClip`·`ReplaceNotes`가 숨긴 노트를 되살리게 되면서, 보이는 노트만 보고 계획하는 `transform::insert_notes`·`splice`(붙여넣기, Step 이어 쓰기·덮어쓰기·밀어 넣기)가 되살아난 노트와 새 노트를 겹치게 한다. 덮어쓰기는 되살아난 노트를 지우지 않고(`step_input.rs:437-440`의 `starting_in`은 보이는 노트만), 밀기는 되살아난 노트를 밀지 않는다. 보고서는 「숨겨 둔 노트가 함께 돌아온다」만 적었다. T2b 전에 결정 2절 3에 이 상호작용(그대로 둘지, 이어 쓰기 전에 끝 뒤 숨긴 노트를 버릴지 등)을 적어 두기를 권한다. 시험 `insert_notes_past_trimmed_end_stacks_on_revealed_hidden_note` | `crates/keyscore-core/src/transform.rs:194-250`(`insert_notes`), `:330-385`(`splice`), `crates/keyscore-app/src/step_input.rs:437-440` |
| 4 | 제안 | proptest 수열에 `ReplaceNotes`(창을 바꾸는 네 길 중 하나)·`RemoveNote`·`ReplaceNote`와 여러 편집 묶음이 없다. 숨긴 노트가 실제로 생긴 사례 비율도 재지 않는다. `Op`에 `ReplaceNotes`(늘리기 포함)와 2–3개 편집 묶음을 더하고, 숨긴 노트가 있는 상태를 거친 사례 수를 한 번 재어 보고서에 적기를 권한다 | `crates/keyscore-core/tests/clip_ops_proptest.rs:25-115` |
| 5 | 제안 | `.ksq` 읽기가 `hidden_after` 시작 < 길이를 오류로 파일 전체를 거부한다. 이 브랜치 이전 판은 `hidden_*`를 모르는 키로 보존한 채 클립을 늘릴 수 있으므로(`ExtendClip`), 그런 파일은 새 판에서 열리지 않는다. 출시 전이라 실제 위험은 낮다. 거부 대신 같은 규칙(`repartition`)으로 되살리고 경고를 남기는 쪽도 생각해 볼 만하다 | `crates/keyscore-core/src/clip.rs` `restore_hidden`, `crates/keyscore-core/src/ksq.rs` `read_clip` |

지적(수정 필수)은 없다.

## 8. 판정

- [x] 병합 가능
- [ ] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

제안 1–5는 구현자가 거절할 수 있다. 거절하면 이유를 보고서에 적는다. 리뷰 시험 파일은 모두 통과하므로 병합 시 그대로 둘 수 있다(지금 동작 기록 시험 셋은 제안을 받아들여 동작을 바꾸면 함께 고친다).

## 범위 밖 관찰

- keyscore-text: `CLIP_KEYS`에 `hidden_before`·`hidden_after`가 없어 텍스트 내보내기(`ksq2txt`, 앱 「텍스트로 내보내기」 `crates/keyscore-app/src/import_export.rs:293`)가 숨긴 노트를 `Loss::UnknownKeys`(「tracks[i].clips[j].hidden_after」)로 보고한다. 실제로 잃는 것은 맞지만 이름이 「모르는 키」라 사람에게 오해를 준다. 주석(「core가 새 키를 알게 되면 여기도 더해야 한다」)대로 키를 더하고 숨긴 노트 수를 따로 보고하는 손실 종류가 필요해 보인다. `crates/keyscore-text/src/project.rs:655`, `:288-290`, `merged_clip`(`:495-575`, `notes()`만 씀).
- keyscore-midi: SMF 내보내기 보고(`ExportReport`)가 숨김 꼬리는 세지만(`crates/keyscore-midi/src/smf/report.rs:270-273`) 트림으로 숨긴 노트는 세지 않아 「손실 없음」(`:160`)으로 보고될 수 있다. 들리지 않는 내용이라 내보내지 않는다는 결정과는 맞지만, 숨긴 노트가 파일 밖으로 사라진다는 사실은 보고에 없다.
- keyscore-app: Step 고스트(`crates/keyscore-app/src/step_input.rs:246-266`)는 늘어나는 범위만 그리고 되살아날 노트는 보이지 않는다(보고서 「알려진 한계」에 있음). 피아노롤·배치 뷰도 숨긴 노트를 그리지 않는다(결정 2절 2).

## 체크리스트 (판정 전에 전부 확인)

- [ ] 테스트를 읽기 전에 1번을 썼다 (단위 시험 `clip_ops.rs`는 1번 뒤에 열었으나 `clip_ops_proptest.rs`는 1번의 7을 적기 전에 열었다)
- [x] 깨뜨리는 테스트를 실제로 실행했다
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다 (core 5개 파일, core 시험 2개와 회귀 파일, `docs/reports/s4-t2a/` 둘)
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다
- [x] 새 의존성이 있으면 라이선스를 확인했다 (새 의존성 없음)
- [x] 스타일 지적을 적지 않았다
