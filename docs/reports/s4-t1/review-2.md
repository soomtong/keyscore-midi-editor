# 적대적 리뷰: S4-T1 배치 뷰 Element (리뷰 2회차)

- 리뷰어 세션: 구현 세션·리뷰 1 세션과 다른 세션(구현 맥락 없이 계획·보고서·리뷰 1·REQ·코드만 읽고 시작). 서브 에이전트.
- 대상 커밋: 병합 커밋 `481f76a`(`git diff 481f76a^1 481f76a^2`, Task 전체). 특히 리뷰 1 대응 `167bc68`(포화 고스트), `8cfb7dd`(`admit_row`, `set_selection` 내림), `2ad4908`(이어 쓰기 고스트, 마디 중간 가사 시험, 라벨 벤치)과 문서 커밋 `1ba78f8`. 병합 뒤 `main`의 `13e4b38`(툴체인 1.100.1·clippy)과 `8eed6a7`(병합 뒤 게이트 기록)도 참고했다.
- 추가한 시험: `crates/keyscore-app/tests/review_s4_t1_r2.rs` (11개. `brk_` 4개는 실행해서 실패했고 실패한 채로 둔다)
- 실행 환경: 사람 Mac(macOS 27.0.1, arm64), `rustc 1.100.1`, `main` = `8eed6a7`. 개별 시험 바이너리만 돌렸다(`CARGO_TARGET_DIR=target/review`). 전체 시험·`keyscore-midi` 시험·스케줄러·루프백 시험은 돌리지 않았다.

실행한 명령과 결과:

~~~
CARGO_TARGET_DIR=target/review cargo test -p keyscore-app --test review_s4_t1_r2
  11 tests: 7 passed, 4 failed (brk_ 4개)
CARGO_TARGET_DIR=target/review cargo test -p keyscore-app --test review_s4_t1_r1 --test arrangement --test arrangement_step
  review_s4_t1_r1 12 passed, arrangement 23 passed, arrangement_step 9 passed
CARGO_TARGET_DIR=target/review cargo clippy -p keyscore-app --test review_s4_t1_r2 -- -D warnings   경고 0
cargo fmt --all -- --check   통과
~~~

## 0. 리뷰 1 지적·제안의 처리 확인

| 리뷰 1 항목 | 대응 | 확인 | 결과 |
| --- | --- | --- | --- |
| 지적 1 `step_ghost` 막힌 고스트 끝 오버플로 | `167bc68` | `step_input.rs:261-279`: `map_or_else(|| start.saturating_add(bar_ticks), Tick::get)`, `end.max(start)`. `scene.rs:148` `saturating_sub`. r1 `brk_step_ghost_near_u64_end_does_not_overflow` 통과. 이 리뷰에서 커서 정확히 `u64::MAX`·박자표 7/8, u64 끝에 닿는 클립 끝의 이어 쓰기(넘침 → 막힘)도 `end ≥ start`, `end = u64::MAX`, 장면 고스트 폭 유한(`blocked_ghost_at_u64_max_with_odd_meter_stays_ordered` 통과) | 고쳐짐 |
| 지적 2 새 트랙 뒤 세로 따라가기 | `8cfb7dd` | `mod.rs:257-261` `admit_row`를 `ensure_visible`·`center`에서 부른다. r1 `brk_new_track_beyond_viewport_bottom_is_revealed` 통과. 이 리뷰에서 `NewBelow` 세 번, 그리기 없이 연속 둘, 맨 위 `NewAbove`, 되돌리기 뒤도 커서 행이 보임(`new_tracks_above_below_and_undo_keep_cursor_row_visible` 통과). 다만 같은 불변식이 `track::MoveUp/MoveDown`에서 깨진다(아래 지적 1). 또 `admit_row`의 `row + 1`이 공개 API에 새 패닉을 만들었다(제안 1) | 고쳐짐(그 길에 한해) |
| 지적 3 게이트(deny·벤치 기준값·release 프레임) | 문서(`8eed6a7`) | `benches/baseline.json`에 `arrangement/scene_64x200` 70381.94, `arrangement/scene_labels_5x36` 9952.507이 있다. report.md 「병합 뒤 확인」에 release 프레임 시험 중앙값 3.57 ms·최대 4.09 ms, `cargo deny check` ok(경고 1: 쓰이지 않는 ignore), fmt·clippy 통과가 적혀 있다. 이 리뷰는 deny·벤치·release를 다시 돌리지 않았다(지시 범위 밖). `13e4b38`의 `step_input.rs` 변경은 `map(..).unwrap_or_default()` → `map_or_default`뿐이라 동작이 같다 | 닫힘(기록 확인) |
| 제안 1 첫 마디 가사 정의 | `2ad4908`, plan.md:16 | 계획 1절이 「클립 시작부터 박자표 맵의 그 마디 끝까지」로 고쳐졌고 `tests/arrangement.rs` 시험 3에 마디 중간 시작 클립이 있다. 이 리뷰에서 마디 중간 박자표 변화(SMF 짧은 마디), 변화점 시작, 3/4 구간 마디 중간 시작, 경계 틱 바로 앞·위, 장면 마디 선과의 일치, u64 끝 근처 시작을 확인(`first_bar_lyric_stops_at_mid_bar_meter_change_and_matches_bar_line`, `first_bar_lyric_near_u64_end_does_not_panic` 통과). `ClipBlock::lyric`의 문서 주석(`scene.rs:31`)만 옛 정의 「클립 시작부터 한 마디」로 남았다(제안 2) | 고쳐짐 |
| 제안 2 라벨 벤치 | `2ad4908` | `benches/arrangement.rs`에 `scene_labels_5x36`, 기준값도 있다 | 고쳐짐 |
| 제안 3 숨은 피아노롤 따라가기 | 문서 | plan.md:24에 「따라가기는 두 뷰 모두, 줌만 가른다」 | 고쳐짐(문서) |
| 제안 4 `set_selection` 공개 범위 | `8cfb7dd` | `mod.rs:378` `pub(crate)`. 시험 파일에서 부를 수 없음을 컴파일로 확인(이 리뷰 시험은 쓰지 않는다) | 고쳐짐 |
| 제안 5 이어 쓰기 고스트 | `2ad4908` | `step_input.rs:246-260`. 클립 끝에서 쓰기, 클립 안에서 쓸 노트만 끝을 넘는 경우, 다음 클립 시작에서 잘리는 경우는 고스트 = 확정 결과(`step_ghost_inside_clip_overrun_without_push_matches_commit`, `step_ghost_extension_clipped_by_next_clip_matches_commit` 통과). 그러나 뒤 노트를 밀어 클립이 늘어나는 경우는 `ReplaceNotes { length }`라 고스트가 없다(아래 지적 2) | 일부 |
| 제안 6 세그먼트 버튼 이월 | 문서 | `plan/stages/14-S4-clips-and-arrangement.md:42` 이월 줄 | 고쳐짐(이월) |

## 1. 코드만 읽고 적은 「내가 검사할 것」

`arrangement/{mod,scene,element}.rs`, `arrangement_window.rs`, `step_input.rs`의 `step_ghost`·`plan_step_write`·`next_step_write`, `selection.rs`, `window.rs`의 `set_current_track`·`keep_current_track`·`document_changed`, `track_list.rs`, core `transform.rs`의 `splice`·`insert_notes`, `meter.rs`, `track.rs`의 `clips_ending_after`를 읽고, `tests/arrangement.rs`·`review_s4_t1_r1.rs`를 열기 전에 적었다.

1. `admit_row`는 `ensure_visible`·`center`가 불릴 때만 돈다. 현재 트랙 id는 그대로인데 행 번호만 바뀌는 문서 변경(`track::MoveUp/MoveDown`의 지우기+넣기, 그 되돌리기, 위쪽 트랙 삭제의 되돌리기)은 `set_current_track`의 `if self.current_track != track` 가드에 걸려 따라가기를 하지 않는다. `document_changed` → `keep_current_track`(window.rs:486-498)은 인덱스만 고친다. 커서 행이 뷰포트 밖에 남는가.
2. `admit_row`의 `row + 1`(mod.rs:259): `Cell`과 `ensure_visible`·`center`가 `pub`이라 `row = usize::MAX`면 debug 패닉. 리뷰 1 전에는 `row_f32`뿐이라 패닉이 없었다.
3. `admit_row`가 늘린 `rows`는 다음 `set_size`까지 남는다. 그리기 없이 새 트랙을 연달아 만들거나, 새 트랙을 만든 뒤 그리기 전에 되돌리면 `first_row`가 범위 밖에 남는가. 맨 위 `NewAbove`(행 0)·`NewBelow`(뷰포트 맨 아래)에서 커서 행이 보이는가.
4. 이어 쓰기 고스트는 `Edit::ExtendClip`만 찾는다(step_input.rs:249). core `splice`는 옮길 노트(`pairs`)가 있으면 `ExtendClip` 대신 `ReplaceNotes { length }`로 클립을 늘린다(transform.rs:365-376). 클립 안에서 Step 삽입이 뒤 노트를 클립 끝 밖으로 밀면 클립은 늘어나는데 고스트가 없을 것이다.
5. 이어 쓰기 고스트의 범위 = 확정 결과인가: 클립 끝에서 쓰기, 클립 안에서 쓸 노트만 넘기, 다음 클립 시작에서 잘린 늘림(`stop`).
6. 막힌 고스트의 포화: 커서 정확히 `u64::MAX`, 4/4가 아닌 박자표, u64 끝에 닿는 클립 끝의 이어 쓰기(`splice`의 `checked_add` 실패 → `Err`). `end ≥ start`, `end = u64::MAX`, 장면 고스트 폭 유한.
7. 마디 중간 시작 클립의 첫 마디 가사: SMF식 마디 중간 박자표 변화(`MeterMap::rebuild`의 `div_ceil`)가 클립 첫 마디 안에 있을 때 끝이 그 변화점인가, 장면의 마디 선과 같은가, 경계 틱 위의 노트는 빠지고 바로 앞은 드는가. u64 끝 근처 클립(`bar_start(bar + 1)` = `None`)에서 패닉 없는가.
8. 조합(옥타브 대기) 중 트랙이 바뀌면 `next_step_write`는 조합의 트랙을 쓰고 장면은 현재 트랙 행에 고스트를 그린다(scene.rs:111-129). 둘이 갈리는가.
9. `ClipBlock::lyric`·`step_ghost`의 문서 주석이 리뷰 1 뒤 정의와 맞는가.

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1. 행만 바뀌는 문서 변경 뒤 따라가기 | 없음 | r1 시험 2는 `cmd-t`만 |
| 2. `admit_row` 극단 행 | 없음 | r1 시험 12는 크기 전 상태 API만(`pending` 길이라 `admit_row`를 지나지 않는다) |
| 3. 연속 새 트랙·위에 새 트랙·되돌리기 | 없음 | |
| 4. 밀기로 늘어나는 클립의 고스트 | 없음 | `step_ghost_at_clip_end_shows_the_extension`은 클립 끝 자리만 |
| 5. 이어 쓰기 고스트 = 확정 결과 | 부분 | 위 시험은 고스트만 보고 확정하지 않는다. 다음 클립에 잘린 경우 없음 |
| 6. 포화 고스트 극단 | 부분 | r1 시험 1은 `u64::MAX − 100`, 4/4 |
| 7. 마디 중간 시작 가사 | 부분 | `tests/arrangement.rs` 시험 3은 4/4 셋째 박 시작 하나. 박자표 변화·장면 마디 선 대조 없음 |
| 8. 조합 중 트랙 변경 | 없음 | |
| 9. 문서 주석 | 해당 없음 | 코드 읽기 |

## 3. 깨뜨리기 시도

모두 `crates/keyscore-app/tests/review_s4_t1_r2.rs`에 있고 실제로 실행했다.

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | 트랙 40개, 현재 트랙 0에서 `track::MoveDown`을 (보이는 행 수 + 2)번 | 깨짐. 현재 트랙은 행 32로 갔는데 `first_row` 0 그대로(보이는 행 ≈ 30.1). 실패 출력: `Viewport { first_tick: 0.0, px_per_tick: 0.1, width: 1048.0, first_row: 0.0, row_height: 28.0, height: 843.5 }: 옮긴 현재 트랙(행 32)이 뷰포트 안이어야 한다(계획 끝의 정의 2)` | `brk_moving_current_track_below_viewport_is_revealed` |
| 2 | 같은 길의 위쪽: 마지막 트랙(행 39, 뷰포트 맨 아래)에서 `track::MoveUp` (보이는 행 수 + 2)번 | 깨짐. 현재 트랙 행 7, `first_row` 9.875 그대로. 실패 출력: `Viewport { …, first_row: 9.875, … }: 옮긴 현재 트랙(행 7)이 뷰포트 안이어야 한다` | `brk_moving_current_track_above_viewport_is_revealed` |
| 3 | `admit_row`가 덮는 길: 마지막 행 아래 `NewBelow` 3번, 그리기 없이 연속 2번(그리기 전·후), 맨 위 `NewAbove`, `NewBelow` 뒤 `cmd-z` | 못 깨뜨림. 모두 커서 행이 보이고 `first_row`는 유한·0 이상 | `new_tracks_above_below_and_undo_keep_cursor_row_visible` |
| 4 | 창의 배치 뷰 상태(크기 앎)에 `ensure_visible`·`center`(`Cell { row: Some(usize::MAX) }`) | 깨짐(debug 패닉). 실패 출력: `panicked at crates/keyscore-app/src/arrangement/mod.rs:259:39: attempt to add with overflow`. 키 입력으로는 닿지 않는다(`arrangement_cell`은 트랙 인덱스만 넘긴다) | `brk_ensure_visible_with_row_usize_max_does_not_panic` |
| 5 | 클립 `[0, 1마디)`에 4분음표 넷, 커서 3박(2880)에서 Step 삽입(계이름 `c enter`) | 깨짐. 확정하면 클립이 `(0, 7680)`으로 한 마디 늘어나는데(시험 안 단언 통과) 확정 전 고스트는 `None`, 장면 고스트도 `None`. 실패 출력: `assertion left == right failed: 늘어날 구간 [1마디, 2마디)가 고스트여야 한다(장면 고스트 None) / left: None / right: Some((3840, 7680, false))` | `brk_step_ghost_shows_extension_when_push_moves_notes_past_clip_end` |
| 6 | 클립 안에서 쓸 노트만 끝을 넘음(커서 3박 + 480, 뒤 노트 없음): 고스트와 확정 결과 | 못 깨뜨림. 고스트 `(3840, 7680)` = 확정 뒤 클립 끝 | `step_ghost_inside_clip_overrun_without_push_matches_commit` |
| 7 | 클립 끝에서 이어 쓰기가 다음 클립 시작(1마디 + 2박)에서 잘림 | 못 깨뜨림. 고스트 `(3840, 5760)` = 확정 뒤 클립 끝 | `step_ghost_extension_clipped_by_next_clip_matches_commit` |
| 8 | 7/8에서 커서 정확히 `u64::MAX`, u64 끝에 닿는 클립 끝의 이어 쓰기 | 못 깨뜨림. 막힌 고스트, `end = u64::MAX ≥ start`, 장면 고스트 폭 유한 | `blocked_ghost_at_u64_max_with_odd_meter_stays_ordered` |
| 9 | 4/4 → 2880에서 3/4(마디 중간 변화). 1920 시작 클립, 변화점 시작 클립, 3/4 구간 마디 중간 시작 클립의 가사. 경계 바로 앞·위 노트. 장면 마디 선 | 못 깨뜨림. `가 나`·`라 마`·`사 아`, 마디 선 `[0, 2880, 5760]` | `first_bar_lyric_stops_at_mid_bar_meter_change_and_matches_bar_line` |
| 10 | u64 끝 근처(`u64::MAX − 500`) 시작 클립의 가사 | 못 깨뜨림. `bar_start(bar + 1)` = `None` → 노트 전부, 패닉 없음 | `first_bar_lyric_near_u64_end_does_not_panic` |
| 11 | 트랙 0(틈)에서 조합(`c`) 중 `tab` | 못 깨뜨림. Step의 `tab`은 조합을 먼저 확정하고 현재 트랙은 0 그대로라 쓰는 트랙과 그리는 행이 갈리지 않는다(REQ 5.11 Step 줄과 같다) | `composing_then_tab_does_not_split_write_track_and_ghost_row` |

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 뷰포트가 커서 칸(틱·트랙 행)을 따라감(계획 끝의 정의 2) | 가능 | 메뉴 트랙 > 트랙 아래로/위로(`track::MoveDown/MoveUp`, 명령 팔레트). 시도 1·2. 지적 1 |
| 막힌 고스트 `end ≥ start`, 틱 산술 넘침 없음 | 불가 | 시도 8, r1 시도 1 |
| 이어 쓰기 고스트 = 다음 확정이 늘리는 구간 | 가능 | 밀기로 늘어나는 경우 고스트 없음. 시도 5. 지적 2 |
| 상태 API는 패닉하지 않음(r1 시험 12의 전제) | 가능(키로는 불가) | `ensure_visible`/`center`에 `row = usize::MAX`. 시도 4. 제안 1 |
| 선택은 존재하는 클립만, FSM 플래그 = 선택 유무 | 불가(공개 API) | `set_selection`이 `pub(crate)`가 되어 crate 밖의 길은 `set_clip_selection`뿐(리뷰 1 제안 4) |
| 커서 행은 `0..트랙 수` | 불가 | `arrangement_cell`의 `current_index` |
| 장면 계산은 문서를 바꾸지 않음, quad는 `paint_layer` 하나 | 불가 | 리뷰 1과 같음(리뷰 1 대응이 `element.rs`를 바꾸지 않았다) |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 5.10 전환 `v`, `Enter`로 진입, 나올 때도 `v` | 충족 | 리뷰 1과 같음. `tests/arrangement.rs` 시험 7 통과 |
| 5.10 배치 뷰 키 「(없음) 커서」·`Ctrl` 행 | 충족 | `arrangement_window.rs:62-127`, r1 시도 9, `tests/arrangement.rs` 시험 8 통과 |
| 5.10 클립 색은 트랙 색 기본 | 충족 | `scene.rs:183` |
| 5.10 「클립 밖 Step 입력 → 마디 단위 새 클립」(표시) | 충족 | `step_input.rs:237-244`, 시험 15 |
| 5.10 「입력이 클립 끝을 넘으면 클립이 마디 단위로 늘어난다」(표시, 리뷰 1 제안 5로 범위에 들임) | 부분 충족 | 쓸 노트가 넘는 경우는 고스트가 있다(시도 6·7). 뒤 노트를 밀어 넘는 경우는 없다(`step_input.rs:246-260`, 시도 5). 지적 2 |
| 5.10 `Cmd+T` 새 트랙(키 자체는 S4-T3 이전부터) 뒤 커서 행 보임 | 충족 | `mod.rs:257-261`, 시도 3, r1 시도 2 |
| 5.11 배치 뷰 `Tab`/`Shift+Tab` 다음·이전 트랙, 시간 유지 | 충족 | r1 시도 3 통과 |
| 5.11 Step `Tab` 조합 즉시 확정 | 충족(이 Task와 맞물리는 부분) | 시도 11 |
| 7.4 배치 뷰 마우스(클릭 → 커서·트랙, 휠·핀치) | 충족(이 Task 범위분) | `tests/arrangement.rs` 시험 16 통과. 클립 선택·러버밴드·드래그·더블클릭은 S4-T4(계획 「범위 밖」) |
| 7.6 세그먼트 버튼 | 범위 밖(이월) | `plan/stages/14-S4-clips-and-arrangement.md:42` |
| UI-3 60 fps | 충족 | report.md 「병합 뒤 확인」: release 중앙값 3.57 ms, 최대 4.09 ms. 벤치 기준값 `benches/baseline.json` |

「부분 충족」은 미충족으로 센다: 5.10 이어 쓰기 표시(지적 2). 이 표시는 리뷰 1 제안 5를 구현자가 받아 범위에 들인 것이라 판정에 넣는다.

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음. 리뷰 1 대응 커밋과 `13e4b38`은 `engine.rs`·`keyscore-midi`를 건드리지 않는다.
- 제품 코드의 `unwrap`/`expect`: 리뷰 1 대응분에 없음. `step_input.rs:264` `bar_start(bar).unwrap_or(at)`(마디 시작은 `position(at)`에서 와 늘 `Some`)은 리뷰 1과 같다. 대신 `mod.rs:259`의 `row + 1`이 새 산술 패닉 자리다(제안 1).
- 에러가 삼켜지는 곳: `step_input.rs:261` `Err(_)`는 리뷰 1과 같이 모든 계획 오류를 막힌 고스트로 뭉갠다(표시로는 맞다). `step_input.rs:247` `project.track(write_track)?.clip(id)?`는 `plan_step_write`가 방금 찾은 클립이라 `None`이 될 수 없다.

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 수정 | 현재 트랙을 옮기면(`track::MoveDown/MoveUp`, 메뉴 트랙 > 트랙 아래로/위로·명령 팔레트. 그 되돌리기도 같은 길로 보이나 시험하지 않았다) 커서 행이 뷰포트 밖으로 나가도 배치 뷰가 따라가지 않는다. `move_current`는 지우기+넣기로 트랙 id를 지키므로 `set_current_track`의 따라가기(`if self.current_track != track` 안)를 지나지 않고, `document_changed` → `keep_current_track`은 `current_index`만 고친다. 리뷰 1 지적 2의 대응 `admit_row`는 `ensure_visible`이 불릴 때만 돌아 이 길을 덮지 않는다. 계획 끝의 정의 2 「커서가 뷰포트 밖으로 가면 뷰포트가 따라간다」 위반. 고치는 길 예: `keep_current_track`(또는 `document_changed`)에서 배치 뷰이고 `current_index`가 바뀌었으면 `arrangement.ensure_visible(arrangement_cell)`. 재현: `brk_moving_current_track_below_viewport_is_revealed`, `brk_moving_current_track_above_viewport_is_revealed` | `track_list.rs:162-187`, `window.rs:470-479, 486-498` |
| 2 | 수정 | 이어 쓰기 고스트(리뷰 1 제안 5 대응)가 `Edit::ExtendClip`만 찾는다. core `splice`는 옮길 노트가 있으면 `ExtendClip` 대신 `ReplaceNotes { length }`로 클립을 늘리므로(transform.rs:365-376), 클립 안 Step 삽입이 뒤 노트를 클립 끝 밖으로 밀면 확정은 클립을 한 마디 늘리는데 고스트가 없다. 같은 「클립 안」에서도 쓸 노트만 넘으면 고스트가 있어(시도 6) 표시가 엇갈린다. 함수 주석 「클립 안이면 `None`」도 시도 6과 맞지 않는다. 고치는 길 예: `ExtendClip { length }`와 `ReplaceNotes { clip, length }` 둘 다에서 `length > clip.length()`면 `[clip.end(), clip.start() + length)`를 고스트로. 재현: `brk_step_ghost_shows_extension_when_push_moves_notes_past_clip_end` | `step_input.rs:213-260` |

제안(구현자가 거절할 수 있음. 거절 이유를 보고서에 적는다):

| # | 내용 | 파일:줄 |
| --- | --- | --- |
| 제안 1 | `admit_row`의 `row + 1`이 공개 API(`ArrangementState::ensure_visible`·`center`, `Cell`의 `pub` 필드)에 debug 패닉을 새로 만들었다(리뷰 1 전에는 어떤 `usize`도 받았다). 키 입력으로는 닿지 않는다. `row.saturating_add(1)`이면 된다. 재현: `brk_ensure_visible_with_row_usize_max_does_not_panic` | `arrangement/mod.rs:257-261` |
| 제안 2 | `ClipBlock::lyric`의 문서 주석이 옛 정의 「첫 마디(클립 시작부터 한 마디)」로 남았다. 계획 1절·`first_bar_lyric` 주석은 「그 마디 끝까지」다. 주석을 맞춘다 | `arrangement/scene.rs:31` |

## 8. 판정

- [ ] 병합 가능
- [x] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

리뷰 1의 지적 1–3과 제안 1–4·6은 고쳐졌고(r1 12개 통과, 기준값·release 프레임·deny 기록 확인), 제안 5는 일부만 고쳐졌다. 남은 것은 지적 2건이다. 지적 1은 리뷰 1 지적 2와 같은 불변식(따라가기)이 다른 길(트랙 옮기기)에서 깨지는 것이고, 지적 2는 구현자가 받아들인 이어 쓰기 고스트가 밀기 경우를 빠뜨린 것이다. 둘 다 표시·뷰포트 문제라 데이터 손실은 없다. Task는 이미 `main`에 병합되었으므로 고침은 후속 브랜치(예: `s4/t1-review-2-fixes`)로 하고, `review_s4_t1_r2`의 `brk_` 4개 가운데 지적 1·2의 3개가 통과하고(제안 1을 받으면 4개) 나머지 7개와 `review_s4_t1_r1` 12개·`arrangement` 23개·`arrangement_step` 9개가 회귀 없이 통과하는 것을 보인 뒤 재리뷰한다. S4-T2 이전에 닫기를 권한다(S4-T2의 `Shift+이동`·S4-T3의 트랙 키가 같은 따라가기 길을 쓴다).

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다
- [x] 깨뜨리는 테스트를 실제로 실행했다(사람 Mac, 개별 시험 바이너리)
- [x] REQ ID를 하나씩 대조했다(5.10 항목별, 5.11, 7.4, 7.6, UI-3)
- [x] `git diff`에 Task 범위 밖의 변경이 없다 — `git diff 481f76a^1 481f76a^2 --stat` 25개 파일. 범위 밖으로 보이는 것은 리뷰 1이 적은 `Cargo.lock`(yank 대응)과 `HANDOFF.md`뿐이고 보고서에 적혀 있다. `13e4b38`(툴체인)은 Task 밖의 별도 커밋이며 S4-T1 코드에는 `map_or_default` 바꿈만 있다
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다 — 삭제 `fn`은 리뷰 1이 확인한 이름 바꿈 1건뿐. 리뷰 1 대응 커밋은 시험을 더하기만 했다
- [x] 새 의존성이 있으면 라이선스를 확인했다 — 리뷰 1 뒤 새 의존성 없음
- [x] 스타일 지적을 적지 않았다
