# 적대적 리뷰: S4-T3 트랙 관리와 `Tab` 트랙 이동 (리뷰 2회차)

- 리뷰어 세션: 구현자와 다른 세션. 구현 맥락을 물려받지 않았다(1회차 리뷰어와도 다른 세션).
- 대상 커밋: `7d0a19e` (브랜치 `s4/t3-track-management`, `git diff main...s4/t3-track-management`). 1회차 뒤 변경은 `46c3b9a`(`document.rs` `edited_pitches`에 `InsertClip` 추가)와 `7d0a19e`(결정 3절 1 하위 항목, 보고서 대응)
- 깨뜨리기 시험: `crates/keyscore-app/tests/review_s4_t3_r2.rs`

## 1. 코드만 읽고 적은 「내가 검사할 것」

`edited_pitches`가 `InsertClip { clip }`에서 `clip.notes().last()`를 쓰는 것, `InsertClip`을 만드는 길이 `arrange::plan_place`(배치 뷰 붙여넣기·복제·반복), `transform::clip_for_notes`(빈 자리 Step·클립 밖 붙여넣기), `import_export::import_text_into`(텍스트 가져오기) 셋뿐인 것, `Clip::notes`가 보이는 노트만이고 (시작, 음높이, …) 전체 순서로 정렬된 것, `ClipSelection`이 `BTreeMap<TrackId, BTreeSet<ClipId>>`인 것을 읽은 뒤 적었다.

1. 1회차 `brk_` 두 시험(빈 트랙 Step 첫 음, 클립 밖 붙여넣기)이 지금 통과하는가.
2. `InsertClip`의 「마지막」이 삽입 순서가 아니라 시간순(정렬된 `notes()`)인가.
3. 노트 없는 클립, 숨긴 노트만 있는 클립(트림한 클립의 사본)은 기억을 바꾸지 않는가. 숨긴 노트와 보이는 노트가 섞이면 보이는 노트를 세는가.
4. 결정 3절 1 하위 항목: 합치기·분할·트림·밀기·다른 트랙으로 옮기기가 기억을 바꾸지 않는가(이 편집들이 `InsertClip`을 쓰지 않는가).
5. undo/redo: 새 클립·노트를 undo해도 기억은 그대로이고, redo가 `apply`를 거치지 않아 다시 세지 않는가(결정 3절 2와 맞는가).
6. 같은 트랙의 클립 여럿을 함께 복제할 때 편집 목록이 `ClipId` 순서라, 시간순 마지막 사본이 아닌 사본의 음이 남을 수 있는가.
7. 텍스트 가져오기가 기존 트랙에 `InsertClip`으로 들어가 기억을 덮는가. 결정 3절 1 목록에 이 길이 있는가.
8. 같은 화음을 클립 밖(`InsertClip`)과 클립 안(`InsertNote` 여러 개)에 붙일 때 남는 음이 같은가.
9. `Cmd+T`로 만든 트랙을 undo로 없앤 뒤 `Tab`/`Shift+Tab`이 사라진 트랙 id를 붙잡고 멈추지 않는가.

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 1회차 `brk_` 두 시험 | 있음 | `review_s4_t3_r1` 9/9 통과(직접 실행) |
| 2 시간순 마지막 | 간접 | `brk_paste_outside_clip_is_remembered`는 시간순과 삽입 순서가 같은 경우만 |
| 3 빈 클립·숨긴 노트 | 없음 | |
| 4 클립 구조 편집이 기억을 바꾸지 않음 | 없음 | 보고서 「리뷰 1 대응」에 코드 확인만 적음 |
| 5 undo/redo | 부분 | `last_edited_pitch_follows_note_edits`는 실패한 편집만. redo는 없음 |
| 6 여러 클립 복제의 차례 | 없음 | |
| 7 텍스트 가져오기 | 없음 | 보고서가 「가져오기」도 `InsertClip` 길이라 적었지만 결정에는 없음 |
| 8 화음 붙여넣기 클립 안·밖 | 없음 | 1회차 `rev_paste_into_existing_clip_is_remembered`는 시간이 다른 두 음 |
| 9 새 트랙 undo 뒤 `Tab` | 없음 | |

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | 1회차 재현 시험 재실행 | 못 깨뜨림. 9/9 통과 | (`review_s4_t3_r1`) |
| 2 | 삽입 순서 (960, 50), (0, 70)인 클립을 `InsertClip` | 못 깨뜨림. 50(시간순 마지막) | `rev_insert_clip_remembers_time_last_note` |
| 3 | 67을 기억한 트랙에 빈 클립 `InsertClip` | 못 깨뜨림. 67 그대로 | `rev_empty_insert_clip_keeps_memory` |
| 4 | 끝을 줄여 70을 숨긴 클립(보이는 64)과 보이는 노트가 하나도 없는 클립을 `plan_place`로 다른 트랙에 놓기 | 못 깨뜨림. 64, 그리고 `None` | `rev_placed_clip_counts_only_visible_notes` |
| 5 | `JoinClips` → `SplitClip` → `SetClipBounds` → `MoveClip` → `MoveClipToTrack`(다른 트랙으로) | 못 깨뜨림. 두 트랙 기억 그대로(76, 55) | `rev_clip_structure_edits_do_not_touch_memory` |
| 6 | 새 클립(62) → 노트 넣기(69) → undo 둘 → redo | 못 깨뜨림. 줄곧 69. 결정 3절 2대로 | `rev_undo_redo_leave_memory_as_last_apply` |
| 7 | 늦은 자리 클립(70)을 먼저 만들고 앞 자리 클립(65)을 나중에 만든 뒤 둘을 함께 `plan_duplicate`(선택 순서 = `ClipId` 순) | 깨짐은 아님(결정이 여러 클립을 정하지 않음). 시간상 마지막 사본은 70인데 65가 남는다. 제안 1 | `rev_duplicate_two_clips_on_one_track_follows_clip_id_order` |
| 8 | 72를 기억한 트랙에 `@track Lead ch5` 텍스트 블록 `c e g`를 `import_text_into` | 깨짐은 아님. 가져온 마지막 음이 72를 덮는다. 결정 3절 1 목록에 없는 길. 제안 2 | `rev_text_import_into_existing_track_overwrites_memory` |
| 9 | 같은 틱의 화음(67·72)을 `b` `Cmd+C` 뒤 클립 없는 트랙과 빈 클립이 있는 트랙에 각각 `Tab` `Cmd+V` | 못 깨뜨림. 두 트랙 같은 음 | `rev_chord_paste_inside_and_outside_clip_agree` |
| 10 | `+` 조옮김 → `Cmd+T`(끝에 붙음) → `Cmd+Z` → `Shift+Tab` | 못 깨뜨림. undo 뒤 현재 트랙이 남은 끝 트랙(1), `Shift+Tab`으로 0, 음 73 | `rev_tab_after_undoing_new_track` |

실행: `CARGO_TARGET_DIR=target/review cargo test -p keyscore-app --test review_s4_t3_r2` → 9 통과. `--test review_s4_t3_r1` → 9 통과. 같은 대상에 `cargo clippy -p keyscore-app --test review_s4_t3_r2 -- -D warnings`, `cargo fmt --all -- --check` 통과. MIDI·재생 시험과 전체 시험은 돌리지 않았다.

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 채널 1–16 | 없음 | 1회차 뒤 `tracks.rs` 변경 없음 |
| 자동 배정이 10을 고르지 않음 | 없음 | 1회차 뒤 변경 없음 |
| `Tab`이 문서를 바꾸지 않음(5.11) | 없음 | `track_list.rs` 1회차 뒤 변경 없음. 시도 10 |
| 기억이 저장 포맷·undo에 들지 않음 | 없음 | `ProjectDocument::last_pitch`만. 시도 6 |
| 기억이 결정 3절 1의 「넣기」를 빠짐없이 담음 | 없음 | 시도 1·2·9. 새 클립의 마지막 노트를 센다 |
| 기억이 결정 3절 1의 「세지 않음」(지우기, 클립 옮기기·밀기·트림·분할·합치기)을 지킴 | 없음 | 시도 5. 이 편집들은 `InsertClip`을 만들지 않는다(`arrange.rs`에서 `InsertClip`은 `plan_place`뿐) |
| 실패한 편집은 기억을 바꾸지 않음 | 없음 | `apply` 성공 뒤에만 `remember_pitches`(`document.rs:131-133`, `149-151`) |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| SEQ-7 새 트랙 빈 가장 낮은 채널, 10번 드럼 표시 | 충족 | `tracks.rs:19-31`. 1회차와 같음 |
| SEQ-8 16채널 넘으면 다른 포트 권함 | 충족 | `track_list.rs:56-64`. 결정 1절 2 |
| 5.8 `m` `o` `Cmd+T` `Tab` | 충족 | 1회차와 같음 |
| 5.8.1 `o` `O` `M` `S` `(` `)` | 충족 | 1회차와 같음 |
| 5.11 표 Normal 피아노롤·배치 뷰 `Tab`/`Shift+Tab` | 충족 | `track_list.rs:230-267` |
| 5.11 「음높이는 그 트랙에서 마지막으로 편집한 음높이(없으면 C4)」 | 충족 | `document.rs:84-104`. 1회차 미충족 원인(빈 자리 Step 첫 음, 클립 밖 붙여넣기)이 고쳐짐: `brk_step_first_note_on_empty_track_is_remembered`, `brk_paste_outside_clip_is_remembered` 통과. 시도 9로 클립 안·밖 결과가 같음 |
| 5.11 「목적지 시간에 클립이 없으면 빈 자리에 커서, 입력하면 클립 생김」 | 충족 | `tab_to_track_without_clip_stays_in_view_and_step_creates_clip`, 1회차 `brk_step_first_note_on_empty_track_is_remembered` |
| 5.11 선택 유지 `Cmd+C` → `Tab` → `Cmd+V` | 충족 | `copy_tab_paste_lands_at_same_tick_on_next_track`, 시도 9 |
| 7.6 트랙 메뉴 | 충족 | 결정 6절 |

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음. 1회차 뒤 바뀐 제품 코드는 `document.rs`(UI 스레드 문서)뿐이다.
- 제품 코드의 `unwrap`/`expect`: 1회차 뒤 새로 생긴 것 없음. `track_list.rs` `c4()`의 `expect("C4")`는 1회차에서 정당하다고 본 그대로.
- 에러가 삼켜지는 곳: 새로 생긴 것 없음. `edited_pitches`는 적용 전에 고르고 실패하면 버린다(의도).

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 제안 | 같은 트랙의 클립 여럿을 함께 복제·붙여넣기하면 편집 목록 차례가 `ClipId` 순서(`ClipSelection`의 `BTreeSet<ClipId>`, 복제 경로)라, 시간상 앞에 놓인 사본의 마지막 음이 남을 수 있다. 같은 `Cmd+D`가 클립을 만든 차례에 따라 다른 음을 남긴다. 결정 3절 1은 한 클립 안에서만 「시간순 마지막」을 정했다. 여러 클립이면 「놓인 클립 가운데 시간상 마지막 클립의 마지막 노트」로 하거나, 지금 동작을 결정에 적기를 권한다. 기록: `rev_duplicate_two_clips_on_one_track_follows_clip_id_order`(받아들이면 이 단언을 70으로 바꾼다) | `crates/keyscore-app/src/document.rs:97-100`, `crates/keyscore-core/src/arrange.rs:460-481` |
| 2 | 제안 | 텍스트 가져오기(`import_text_into`)가 기존 같은 이름 트랙에 `InsertClip`으로 들어가 그 트랙의 기억을 가져온 블록의 마지막 음으로 덮는다. 보고서 「리뷰 1 대응」은 가져오기도 `InsertClip` 길이라 적었지만 결정 3절 1의 「넣기」 목록에는 없다. 세는 것이 맞다면 결정에 한 줄 적기를 권한다(SMF 가져오기는 새 창이라 「파일을 연 직후」 규칙대로 비어 있다). 기록: `rev_text_import_into_existing_track_overwrites_memory` | `crates/keyscore-app/src/import_export.rs:106-109`, `docs/decisions/2026-12-11-s4-t3-track-management.md` 3절 1 |

1회차 지적 1(차단)·2(수정)는 해소됐다. 새 결함은 찾지 못했다.

## 8. 판정

- [x] 병합 가능
- [ ] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

지적(반드시 고칠 것): 없음. 제안(선택): 1, 2.

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다
- [x] 깨뜨리는 테스트를 실제로 실행했다
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음)
- [x] 스타일 지적을 적지 않았다
