# 적대적 리뷰: S4-T5b 클립의 시스템 클립보드와 창 간 붙여넣기 (리뷰 1회차)

- 리뷰어 세션: 구현 세션과 다른 새 서브 에이전트 세션(구현 컨텍스트를 물려받지 않음)
- 대상 커밋: `395a1ff` (브랜치 `s4/t5b-clip-system-clipboard`, `git diff main...s4/t5b-clip-system-clipboard`)
- 리뷰 시험: `crates/keyscore-app/tests/review_s4_t5b_r1.rs` (9개, 5 통과·4 실패)

## 1. 코드만 읽고 적은 「내가 검사할 것」

1. `export_clip_project`가 클립의 `notes()`를 새 클립에 `insert_note`로 넣는다. `Clip` 불변식상 `notes()`에는 끝이 길이를 넘는 숨김 꼬리(분할·트림으로 생김)가 들어 있을 수 있는데 `insert_note`는 이를 거부한다. 꼬리 하나로 `.ok()?`가 내보내기 전체를 `None`으로 만드는지.
2. 내보내기가 실패하면 `write_system(None, None)`이 사람의 시스템 클립보드를 비우기만 하는지.
3. 내보낸 SMF의 틱 0은 「가장 이른 클립 시작」인데, 다시 읽는 쪽(`clip_paste`)은 가져온 프로젝트의 가장 이른 클립 시작(IO-2 가져오기가 첫 노트 기준으로 정함)을 커서에 맞춘다. 첫 마디가 빈 클립이나 노트 없는 클립이 앞서면 다른 프로세스에서 상대 자리가 어긋나는지.
4. 노트 없는 클립이 섞인 복사: SMF에 그 트랙이 남지 않아 행이 당겨지는지.
5. `changeCount` 하나를 노트·클립 복사가 함께 쓸 때: 클립 복사 → 노트 복사 → 배치 뷰 붙여넣기, 잘라내기 → undo → 붙여넣기.
6. 다른 앱 텍스트에 쉼표만 있는 트랙·머리만 있는 트랙이 낄 때 행 계산(`clips_by_row`).
7. Type 1 SMF(지휘 트랙 + 다른 템포, 드럼 ch10)가 지휘 트랙을 행으로 세지 않는지.
8. 커서가 u64 끝 근처일 때 붙여넣기가 문서를 바꾸지 않고 이유를 알리는지(불변식).
9. `use_named_pasteboard`가 비우는 동작이 같은 이름을 두 번 고르는 기존 시험을 깨는지.

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1. 숨김 꼬리가 있는 클립의 내보내기 | 없음 | `clip_copy_leaves_hidden_notes_out_of_system_clipboard`는 끝 뒤로 완전히 숨은 노트(`hidden_after`)만 본다. 끝에 걸친 노트는 없다 |
| 2. 내보내기 실패 시 시스템 클립보드 | 없음 | |
| 3. 다른 프로세스 왕복의 상대 자리 | 없음 | 외부 SMF 시험(#7)은 노트가 클립 시작에 붙은 원본만 쓴다 |
| 4. 노트 없는 클립 섞인 복사 | 없음 | |
| 5. changeCount 공유 | 일부 | 노트 → 클립 → 피아노롤은 있음(#5). 클립 → 노트 → 배치 뷰, 잘라내기·undo 뒤는 없음 |
| 6. 쉼표만 있는 트랙 | 없음 | |
| 7. Type 1 SMF | 없음 | Type 0만 |
| 8. u64 끝 근처 | 없음 | |
| 9. 같은 이름 두 번 | 있음 | `named_pasteboard_starts_empty`. 다른 시험 바이너리에서 두 번 부르는 곳은 없다(`rg -c`) |

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | 분할점을 가로지르는 노트가 있는 왼쪽 클립을 `Cmd+C` | 깨짐. SMF·텍스트 모두 `None`, 상태줄 「클립 1개를 복사했다(다른 앱용 텍스트·SMF를 만들지 못했다)」. 시스템 클립보드는 비워진다 | `split_clip_with_tail_note_copy_writes_system_clipboard` (실패) |
| 2 | 끝에 걸친 노트가 생기도록 `alt-shift-h`로 끝을 줄인 뒤 `Cmd+C` | 깨짐. 1과 같음 | `trimmed_clip_with_straddling_note_copy_writes_system_clipboard` (실패) |
| 3 | 2마디 클립(첫 마디 비고 둘째 마디 `BAR+240`에 노트)을 복사, 다른 프로세스 흉내(`write_system`으로 같은 내용) 뒤 다른 창 마디 2에 붙이기 | 깨짐. 노트가 `3*BAR+240`이 아니라 `2*BAR+240`에 온다(한 마디 당겨짐) | `leading_empty_bar_round_trip_keeps_offset` (실패) |
| 4 | 트랙 0의 노트 없는 클립(틱 0) + 트랙 1의 클립(`BAR`, 노트 `+240`)을 복사, 다른 프로세스로 왕복 | 깨짐. 노트가 행 1·`3*BAR+240`이 아니라 행 0·`2*BAR+240`에 온다(행·자리 모두 어긋남) | `empty_and_full_clips_round_trip_through_system_clipboard` (실패) |
| 5 | 다른 앱 텍스트 `@track A`(c) / `@track B`(r1) / `@track C`(e) | 못 깨뜨림. B는 빈 클립이 있는 트랙이라 행 1로 세고 C는 행 2. 결정 4절 3 「클립이 있는 트랙」 글자 그대로. (머리만 있는 `@track B`는 IO-3 파서가 「음이나 쉼표가 없다」로 거부해 이유를 알린다) | `external_text_with_rest_only_middle_track_keeps_row` (통과) |
| 6 | 다른 앱 Type 1 SMF(지휘 트랙, 90 BPM, ch10 드럼 + ch2) | 못 깨뜨림. 지휘 트랙을 행으로 세지 않고 상대 자리 유지 | `external_type1_smf_with_other_tempo_pastes_from_current_track` (통과) |
| 7 | 숨긴 노트 있는 클립 `Cmd+X` → `Cmd+Z` → 다른 트랙에 `Cmd+V` | 못 깨뜨림. 앱 안 구조(숨긴 노트)로 붙는다 | `cut_undo_then_paste_uses_internal_clip_clipboard` (통과) |
| 8 | 클립 복사 → 피아노롤 노트 복사 → 배치 뷰 `Cmd+V` | 못 깨뜨림. 결정 4절 2대로 앞서 복사한 클립을 붙인다 | `note_copy_after_clip_copy_arrangement_pastes_earlier_clip` (통과) |
| 9 | 커서 `u64::MAX - 100`에서 다른 앱 MML 붙이기 | 못 깨뜨림. undo·문서 그대로, 「붙여넣기: …」 | `external_paste_near_u64_end_is_refused_without_change` (통과) |

실행: `cargo test -p keyscore-app --test review_s4_t5b_r1` → 5 통과, 4 실패. 리뷰 시험 파일은 `cargo fmt --all -- --check`, `cargo clippy -p keyscore-app --all-targets -- -D warnings`를 통과한다.

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 같은 트랙 클립 겹침 없음 | 못 깨뜨림 | 붙여넣기는 모두 `arrange::plan_place`(`arrangement_edit.rs:533`) |
| 노트는 클립 안 | 못 깨뜨림 | 외부 내용은 core 타입으로 읽고 `relocated`로 옮긴다. 시도 4·5에서 확인 |
| 틱 ≥ 0, u64 안 | 못 깨뜨림 | `checked_add`·`relocated` 검사(시도 9) |
| 채널 1–16 | 해당 없음 | 붙는 트랙의 채널을 쓴다 |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 7.5 「복사한 노트·클립은 … 시스템 클립보드에 SMF Type 0와 계이름 텍스트로 함께 올린다」 | 부분 충족(= 미충족) | 분할·트림으로 끝에 걸친 노트가 있는 클립은 아무것도 올리지 못한다. `clipboard.rs:370` `visible.insert_note(n.clone()).ok()?` |
| 7.5 「붙여넣기 위치는 키보드 커서 … 클립은 겹치면 뒤로 민다」 | 충족 | `arrangement_edit.rs:484-525`, 기존 #11·시도 9 |
| 7.5 「시스템 클립보드에 SMF나 MML 텍스트가 있으면 `Cmd+V`로 가져온다(IO-2·IO-3과 같은 변환)」 | 충족(자리 어긋남은 지적 2) | `clipboard.rs:397`, 시도 5·6 |
| KM-15 시스템 클립보드 왕복 | 부분 충족(= 미충족) | 지적 1(왕복할 내용이 없음), 지적 2(왕복 뒤 상대 자리가 한 마디 당겨짐) |
| IO-2 | 충족 | 가져오기·내보내기는 `smf_import`·`smf_export`를 그대로 쓴다. 단 IO-2 내보내기는 숨김 꼬리를 클립 끝에서 자르는데(`keyscore-midi/src/smf/song.rs:463`) 클립 복사 내보내기는 그 단계까지 가지 못한다 |
| IO-3 | 충족 | `text_project` 공용화 |

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음(UI 스레드의 클립보드·배치 편집만 바뀜).
- 제품 코드의 `unwrap`/`expect`: 이 diff에 새로 생긴 것 없음.
- 에러가 삼켜지는 곳: `export_clip_project`의 `.ok()?`가 다섯 곳(`TrackColor::new`, `Clip::new`, `insert_note`, `insert_clip`, `push_track`). 그중 `insert_note`는 실제로 흔한 입력(꼬리 노트)에서 터지며, 이유 없이 「만들지 못했다」만 남는다. `smf_export(...).ok()`, `project_to_text(...).ok()`도 이유를 버리지만 상태줄 알림은 있다.

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 차단 | 끝에 걸친 노트(숨김 꼬리)가 있는 클립을 복사하면 SMF·텍스트를 하나도 만들지 못하고, `write_system(None, None)`으로 사람의 시스템 클립보드를 비운다. 꼬리는 분할(`split_clip`)과 끝 줄이기(`alt-shift-h`)라는 일상 편집으로 생기고 여러 클립을 함께 복사하면 하나만 걸려도 전부 빠진다. REQ 7.5·KM-15 미충족. 노트 복사의 `export_project`는 클립 길이를 마디로 올려 이 문제가 없고, IO-2 내보내기는 꼬리를 클립 끝에서 자른다(`song.rs:463`). 클립 복사도 같은 규칙(클립 끝에서 자르기)으로 들리는 노트를 내보내야 한다. 시험 `split_clip_with_tail_note_copy_writes_system_clipboard`, `trimmed_clip_with_straddling_note_copy_writes_system_clipboard` | `crates/keyscore-app/src/clipboard.rs:368-371` |
| 2 | 수정 | 다른 KeyScore 프로세스(다른 앱)로 왕복하면 상대 자리가 어긋난다. 내보내기는 「가장 이른 클립 시작 = 틱 0」(결정 4절 1)인데, 붙이는 쪽은 IO-2 가져오기가 첫 노트 기준으로 새로 정한 가장 이른 클립 시작을 커서에 맞춘다(4절 3). 첫 마디가 빈 클립은 한 마디 당겨지고, 노트 없는 클립이 앞서면 행까지 당겨진다. 두 결정 절이 같은 왕복을 서로 다른 원점으로 다룬다. 시스템 클립보드에서 읽은 SMF·텍스트는 틱 0을 원점으로 삼는 쪽(우리 내보내기와 같은 원점)을 제안하되, 4절 3의 글자와 달라지므로 구현자가 판단이 서지 않으면 결정 요청으로 올린다. 고치지 않는다면 보고서 「알려진 한계」에 적고 리뷰 시험 2개(`leading_empty_bar_round_trip_keeps_offset`, `empty_and_full_clips_round_trip_through_system_clipboard`)의 기대를 결정에 맞게 바꾼다 | `crates/keyscore-app/src/arrangement_edit.rs:504-508`, `clipboard.rs:397-416` |
| 3 | 수정 | 시험 누락: 꼬리 노트·노트 없는 클립·Type 1 SMF·u64 끝 근처·클립 → 노트 복사 순서·잘라내기 뒤 undo. 리뷰 시험 9개로 채운다 | `crates/keyscore-app/tests/clip_system_clipboard.rs` |
| 4 | 제안 | 내보내기 실패 때 사람의 시스템 클립보드를 비우기만 하는 것보다, 적어도 실패 이유(어느 클립·어느 단계)를 상태줄에 남기면 원인을 찾기 쉽다. `export_clip_project`가 `Option` 대신 이유를 돌려주게 하는 것을 제안 | `crates/keyscore-app/src/clipboard.rs:345-378` |
| 5 | 제안 | 쉼표만 있는 트랙은 빈 클립으로 붙는다(시도 5). 결정 4절 3의 글자에는 맞지만, 노트 없는 빈 클립을 만드는 것이 바라는 바인지 보고서에 한 줄 남기면 좋다 | `crates/keyscore-app/src/clipboard.rs:381-389` |

## 8. 판정

- [ ] 병합 가능
- [x] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

지적 1(차단)과 2·3(수정)을 해결한 뒤 재리뷰한다. 리뷰 시험 `review_s4_t5b_r1.rs`의 실패 4개가 통과하거나(지적 2는 결정에 따라 기대를 바꿔) 근거와 함께 정리되어야 한다.

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다
- [x] 깨뜨리는 테스트를 실제로 실행했다
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음, `Cargo.toml`·`Cargo.lock` 변경 없음)
- [x] 스타일 지적을 적지 않았다
