# 적대적 리뷰: S4-T1 배치 뷰 Element (리뷰 3회차)

- 리뷰어 세션: 구현 세션·리뷰 1·리뷰 2 세션과 다른 세션(구현 맥락 없이 계획·보고서·리뷰 1·2·REQ·코드만 읽고 시작). 서브 에이전트.
- 대상 커밋: `0ea559d`(브랜치 `s4/t1-review-2-fixes`, `main` 위 6개). 리뷰 2 대응 `2ba66d3`(트랙 순서 바꾸기 뒤 따라가기, `window.rs` `keep_current_track`), `f57c754`(`admit_row` 포화), `1b39b56`(`ClipBlock::lyric` 주석), `9f65a2a`(`step_ghost`가 `ExtendClip`·`ReplaceNotes`의 새 길이로 확장 고스트)와 문서 커밋 `0ea559d`. Task 본체는 병합 `481f76a`.
- 추가한 시험: `crates/keyscore-app/tests/review_s4_t1_r3.rs` (10개. 모두 통과. `brk_` 시험 없음)
- 실행 환경: 사람 Mac(macOS 27.0.1, arm64), `rustc 1.100.1`, HEAD = `0ea559d`. 개별 시험 바이너리만 돌렸다(`CARGO_TARGET_DIR=target/review`). 전체 시험·`keyscore-midi` 시험·재생 시험은 돌리지 않았다.

실행한 명령과 결과:

~~~
CARGO_TARGET_DIR=target/review cargo test -p keyscore-app --test review_s4_t1_r3
  10 passed
CARGO_TARGET_DIR=target/review cargo test -p keyscore-app --test review_s4_t1_r2
  11 passed (리뷰 2의 brk_ 4개 포함)
CARGO_TARGET_DIR=target/review cargo test -p keyscore-app --test review_s4_t1_r1 --test arrangement --test arrangement_step
  review_s4_t1_r1 12 passed, arrangement 23 passed, arrangement_step 9 passed
CARGO_TARGET_DIR=target/review cargo clippy -p keyscore-app --test review_s4_t1_r3 -- -D warnings   경고 0
cargo fmt --all -- --check   통과
~~~

## 0. 리뷰 2 지적·제안의 처리 확인

| 리뷰 2 항목 | 대응 | 확인 | 결과 |
| --- | --- | --- | --- |
| 지적 1 트랙 순서 바꾸기 뒤 따라가기 | `2ba66d3` | `window.rs:486-505`: `keep_current_track`이 (id, 행)의 전후를 비교해 바뀌었고 배치 뷰면 `ensure_visible(arrangement_cell)`. r2 `brk_moving_current_track_{below,above}_viewport_is_revealed` 통과. 이 리뷰에서 되돌리기·다시 실행 왕복(행이 한 칸씩 바뀌는 매 단계, `undo_redo_of_track_moves_keeps_cursor_row_visible`), 행이 안 바뀌는 편집이 비켜 둔 뷰포트를 건드리지 않음(`edits_that_keep_the_row_do_not_steal_a_scrolled_viewport`), 피아노롤 뷰에서 옮기면 숨은 배치 뷰는 그대로이고 `v`로 돌아올 때 드러남(`moving_track_in_piano_roll_leaves_arrangement_until_return`)을 확인했다 | 고쳐짐 |
| 지적 2 밀기로 늘어나는 클립의 고스트 | `9f65a2a` | `step_input.rs:248-268`: 같은 클립의 `ExtendClip`·`ReplaceNotes` 가운데 큰 `length`가 옛 길이보다 크면 `[옛 끝, 시작 + length)`. r2 `brk_step_ghost_shows_extension_when_push_moves_notes_past_clip_end` 통과. 이 리뷰에서 고스트를 실제 확정 결과와 대조하는 훑기(밀기·덮어쓰기 × 커서 자리, 다음 클립에 막힘·잘림, 숨김 꼬리 밀기, 마디 중간 시작 클립, u64 끝) 52갈래가 모두 맞았다(시도 5). `step_ghost`의 문서 주석은 여전히 「클립 끝에서 이어 쓰면 … `ExtendClip` … 클립 안이면 `None`」이다(제안 3) | 고쳐짐 |
| 제안 1 `admit_row`의 `row + 1` | `f57c754` | `arrangement/mod.rs:257-261` `saturating_add(1)`. r2 `brk_ensure_visible_with_row_usize_max_does_not_panic` 통과 | 고쳐짐 |
| 제안 2 `ClipBlock::lyric` 주석 | `1b39b56` | `arrangement/scene.rs:31`이 「클립 시작부터 박자표 맵의 그 마디 끝까지」로 계획 1절과 같다 | 고쳐짐 |

리뷰 2의 `brk_` 4개는 모두 통과하고 나머지 7개, r1 12개, `arrangement` 23개, `arrangement_step` 9개도 회귀 없이 통과한다(위 명령).

## 1. 코드만 읽고 적은 「내가 검사할 것」

`window.rs`의 `set_current_track`·`keep_current_track`·`document_changed`(문서 관찰자 `observe_in`), `arrangement/mod.rs`의 `ensure_visible`·`center`·`admit_row`·`reveal_on_entry`·`set_size`, `arrangement_window.rs`의 `in_arrangement`·`arrangement_cell`, `step_input.rs`의 `arrangement_step`·`step_ghost`·`plan_step_write`·`next_step_write`·`step_write`, `track_list.rs`의 `move_current`·`track_delete`·`insert_new_track` 호출부, core `transform.rs`의 `splice`(`ReplaceNotes`/`ExtendClip` 고르기, `need`의 꼬리 규칙, 다음 클립 `stop`), `edit.rs`의 `ReplaceNotes` 적용을 읽고 시험 파일을 열기 전에 적었다.

1. `keep_current_track`의 새 따라가기는 되돌리기·다시 실행(관찰자만 지남)에도 걸리는가. 트랙 옮기기의 되돌리기 왕복에서 매 단계 커서 행이 보이는가.
2. 반대로 원치 않는 때 걸리는가: 행이 그대로인 편집(뮤트·솔로, 그 되돌리기)이 휠로 비켜 둔 뷰포트를 커서로 끌어오는가. `before`가 (id, 행)이라 걸리지 않아야 한다.
3. 피아노롤 뷰에서 트랙을 옮기면 숨은 배치 뷰 뷰포트가 바뀌는가(`in_arrangement` 가드). `v`로 돌아올 때 `reveal_on_entry`가 커서 행을 드러내는가(`Inner::rows`가 낡은 채 `cell_visible`을 보면 어떤가).
4. 휠로 비켜 둔 뒤 행만 바뀌는 되돌리기(위쪽 트랙 삭제의 되돌리기)는 뷰포트를 커서 행으로 옮긴다. 되돌리기의 눈에 보이는 결과는 그때 어디에 있는가. 계획 2절 「커서가 뷰포트 밖으로 가면 따라간다」와의 관계.
5. 같은 동작 안에서 문서 편집 뒤 `set_current_track(같은 id)`가 `current_index`를 먼저 맞추면 관찰자의 `before == after`가 되어 따라가기를 놓치는가. 그런 호출부가 있는가(`set_current_track` 호출부 6곳).
6. `step_ghost`가 같은 묶음의 여러 편집 가운데 `max`를 집는데, 같은 묶음에 줄이는 편집이 있거나 다른 클립의 편집이 섞이는가. `splice`는 클립 하나에 `ReplaceNotes` 또는 `ExtendClip` 하나만 내고 클립은 줄이지 않는다(`transform.rs:268-384`).
7. 고스트와 확정 결과가 갈리는 다른 길: 덮어쓰기(`by = 0`, `remove`), 숨김 꼬리 밀기(`need`가 시작 + 1), 다음 클립이 붙음·반 박 뒤·두 박 뒤, 마디 중간 시작 클립, u64 끝(밀기 넘침 → `TickOverflow`).
8. 접근성 글(`arrangement_step`)이 새 고스트와 맞는가(밀기 확장 때 「안」뿐인가).

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1. 되돌리기·다시 실행 왕복의 따라가기 | 없음 | r2 시도 1·2는 `MoveDown/MoveUp`만 |
| 2. 행이 그대로인 편집과 비켜 둔 뷰포트 | 없음 | |
| 3. 피아노롤 뷰의 트랙 옮기기 | 없음 | |
| 4. 비켜 둔 뒤 행만 바뀌는 되돌리기 | 없음 | |
| 5. 같은 id `set_current_track`로 놓치는 따라가기 | 해당 없음 | 코드 읽기: 편집 뒤 같은 id로 부르는 호출부가 없다(아래 3절 시도 7) |
| 6·7. 고스트 = 확정 결과(여러 갈래) | 부분 | r2는 밀기 하나·쓸 노트만 넘김·잘린 이어 쓰기 셋. 덮어쓰기·꼬리·막힘·마디 중간·u64 끝 대조 없음 |
| 8. 접근성 글 | 없음 | `arrangement_step.rs`는 클립 끝 「이어 쓴다」까지 |

## 3. 깨뜨리기 시도

1–6은 모두 `crates/keyscore-app/tests/review_s4_t1_r3.rs`에 있고 실제로 실행했다.

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | 트랙 40개에서 `MoveDown` (보이는 행 + 2)번 뒤 `edit::Undo`를 같은 수만큼, 다시 `edit::Redo`를 같은 수만큼. 매 단계 커서 행이 보이는가 | 못 깨뜨림. 매 단계 행이 맞고 보인다 | `undo_redo_of_track_moves_keeps_cursor_row_visible` |
| 2 | `scroll_by(5000, 400)`로 커서 칸을 비켜 둔 뒤 `ToggleMute`·`ToggleSolo`·`Undo`·`Redo` | 못 깨뜨림. 뷰포트가 그대로(`Viewport` 전체 같음) | `edits_that_keep_the_row_do_not_steal_a_scrolled_viewport` |
| 3 | `v`로 피아노롤에 가서 `MoveDown` (보이는 행 + 4)번, 다시 `v` | 못 깨뜨림. 숨은 배치 뷰 뷰포트는 그대로, 돌아오면 커서 행이 보인다 | `moving_track_in_piano_roll_leaves_arrangement_until_return` |
| 4 | 트랙 5 삭제 → `ctrl-j`(행 38) → 휠로 맨 위·왼쪽 → `Undo`(트랙 5 되살림, 현재 트랙 행 39) | 동작 기록. 뷰포트가 커서 행 39로 옮겨지고 되살아난 행 5는 뷰포트 밖으로 나간다. 리뷰 2 대응 전에는 뷰포트가 그대로였다. 계획 2절의 정의(커서 행이 바뀌면 따라감)와 `Tab`·`ctrl-j`의 동작과는 맞으므로 지적이 아니라 제안 1로 둔다 | `undo_shifting_row_after_scrolling_away_moves_viewport_to_cursor` |
| 5 | 고스트 = 확정 결과 훑기. Step 진입(밀기) 또는 `mode::StepOverwrite`(덮어쓰기) 뒤 고스트를 읽고 `c enter`로 확정해 클립 범위 변화와 대조(고스트 없음 → 클립 범위 그대로, 막힘 → revision 그대로, 고스트 `[s, e)` → 클립 길이 합이 `e − s`만큼 늘고 `[s, e)`와 옛 클립이 새 클립 안). 갈래: (a) 4분음표 넷 한 마디 클립 × 커서 0, 1박, 3박, 3박 + 480, 마디 끝 − 1, 마디 끝, 마디 밖 × 두 모드(14), (b) 다음 클립이 1마디·1마디 + 480·1마디 + 2박 × 커서 1박·3박·마디 끝 − 1 × 두 모드(18), (c) 분할로 만든 숨김 꼬리 노트(3박 시작, 끝 > 클립 끝) × 커서 4자리 × 두 모드(8), (d) 2박에서 시작하는 클립 × 4자리 × 두 모드(8), (e) u64 끝 2마디 앞 클립 × 2자리 × 두 모드(4) | 못 깨뜨림. 52갈래 모두 고스트 = 확정 결과. 훑기가 빈 갈래만 지나지 않았음을 단언으로 확인: 밀기 1박 → `(3840, 7680)`(`ReplaceNotes` 길), 덮어쓰기 1박 → 없음, 붙은 다음 클립 → 막힘, 두 박 뒤 다음 클립 → `(3840, 5760)`, 꼬리 밀기 → `(3840, 7680)` | `ghost_matches_commit_full_bar_clip_insert_and_overwrite`, `ghost_matches_commit_with_next_clip_blocking_or_clipping`, `ghost_matches_commit_when_pushing_a_hidden_tail`, `ghost_matches_commit_for_clip_starting_mid_bar`, `ghost_matches_commit_near_u64_end` |
| 6 | 1박에서 밀기로 클립이 늘어날 때 접근성 글 | 동작 기록. 고스트는 `[1마디, 2마디)`인데 `arrangement_step().clip`은 「클립 … 안」뿐이다(클립 끝이면 「이어 쓴다」). 제안 2 | `arrangement_step_text_does_not_mention_push_extension` |

코드 읽기로만 확인한 것(실행 시험 없음, 판정 근거 아님):

- 시도 7(검사 5): `set_current_track` 호출부(`track_list.rs:45,80,319,336`, `selection.rs:759`, `search_bar.rs:232`) 가운데 문서 편집 뒤 같은 id로 부르는 곳은 없다. `track_delete`는 지운 뒤 다른 id(이웃)로, `insert_new_track`은 새 id로 부른다. 그래서 관찰자의 `before`가 미리 맞춰져 따라가기를 놓치는 길은 지금 없다.
- 검사 6: `splice`는 클립 하나에 `ReplaceNotes`(옮길 노트가 있을 때) 또는 `ExtendClip`(아닐 때) 하나만 내며 길이는 줄이지 않는다(`transform.rs:268-384`). `plan_step_write`의 클립 안 길은 `splice`만 쓰므로 묶음에 다른 클립·줄이는 편집이 섞이지 않는다. `ClipId` 비교는 `write_track`의 클립에 대해서만 한다.

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 뷰포트가 커서 칸(틱·트랙 행)을 따라감(계획 끝의 정의 2) | 불가(이 리뷰가 시도한 길) | 트랙 옮기기·그 되돌리기·다시 실행, 피아노롤에서 옮긴 뒤 돌아오기. 시도 1·3, r2 시도 1–3 |
| 행이 그대로면 사용자가 둔 스크롤 자리를 지킴 | 불가 | 시도 2 |
| 이어 쓰기 고스트 = 다음 확정이 늘리는 구간, 막힘 고스트 = 확정 실패 | 불가 | 시도 5(52갈래), r2 시도 5–8 |
| 막힌 고스트 `end ≥ start`, 틱 산술 넘침 없음 | 불가 | 시도 5(e), r2 시도 8 |
| 상태 API는 패닉하지 않음 | 불가 | `admit_row` 포화, r2 시도 4 |
| 장면 계산은 문서를 바꾸지 않음, quad는 `paint_layer` 하나 | 불가 | 리뷰 2 대응이 `element.rs`를 바꾸지 않았다 |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 5.10 전환 `v`, `Enter`로 진입, 나올 때도 `v` | 충족 | 리뷰 2와 같음. `tests/arrangement.rs` 통과, 시도 3 |
| 5.10 배치 뷰 키 「커서」 행(트랙 이동 뒤 따라가기 포함) | 충족 | `window.rs:470-479, 486-505`, 시도 1·3, r2 시도 1–3 |
| 5.10 「클립 밖 Step 입력 → 마디 단위 새 클립」(표시) | 충족 | `step_input.rs:240-247`, 시도 5(a)의 마디 밖 갈래 |
| 5.10 「입력이 클립 끝을 넘으면 클립이 마디 단위로 늘어난다」(표시) | 충족 | `step_input.rs:248-268`, 시도 5 전부, r2 시도 5–7 |
| 5.10 클립 색, 첫 마디 가사 | 충족 | 리뷰 2와 같음. `scene.rs:31` 주석도 정의와 같아졌다 |
| 5.11 배치 뷰 `Tab`/`Shift+Tab` 다음·이전 트랙, 시간 유지 | 충족 | r1 시도 3 통과(이번 변경이 건드리지 않음) |
| 7.4 배치 뷰 마우스(휠 스크롤 자리 유지) | 충족(이 Task 범위분) | 시도 2, `tests/arrangement.rs` 시험 16 통과 |
| UI-3 60 fps | 충족(기록) | 리뷰 2 대응은 그리기 경로(`element.rs`·`scene::build`)를 바꾸지 않았다. `step_ghost`는 프레임마다 `plan_step_write`를 한 번 부르는 것이 리뷰 2 전과 같다 |

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음. 리뷰 2 대응 커밋은 `engine.rs`·`keyscore-midi`를 건드리지 않는다.
- 제품 코드의 `unwrap`/`expect`: 리뷰 2 대응분에 없음. `step_input.rs:263`의 `.max()?`는 늘리는 편집이 없으면 `None`(고스트 없음)이라 맞다.
- 에러가 삼켜지는 곳: 리뷰 2와 같다(`step_ghost`의 `Err(_)`는 막힌 고스트로, 표시로는 맞다). 새로 생긴 곳 없음.

## 7. 지적 사항

지적(수정 필수): 없음.

제안(구현자가 거절할 수 있음. 거절 이유를 보고서에 적는다):

| # | 심각도 | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 제안 1 | 제안 | 휠로 비켜 둔 상태에서 행만 바뀌는 되돌리기·다시 실행(예: 위쪽 트랙 삭제의 되돌리기)이 이제 뷰포트를 커서 칸으로(세로와 가로 모두) 옮겨, 되돌리기가 바꾼 자리(되살아난 행)가 화면 밖으로 나간다. 계획 2절의 정의와 `Tab`·`ctrl-j`와는 맞으므로 결함은 아니다. 「되돌리기 뒤에도 커서 행을 따라간다」를 계획·보고서에 한 줄 적어 의도임을 남기기를 권한다. 재현(동작 기록): `undo_shifting_row_after_scrolling_away_moves_viewport_to_cursor` | `window.rs:499-504` |
| 제안 2 | 제안 | 클립 안 밀기·쓸 노트만 넘김으로 클립이 늘어날 때 고스트는 늘어날 구간을 그리지만 접근성 글(`arrangement_step().clip`)은 「클립 … 안」뿐이다(클립 끝이면 「이어 쓴다」). 화면 읽기 사용자에게 늘어남이 전해지지 않는다. `step_ghost`와 같은 판단(늘리는 편집의 `length`)으로 「…안: 입력하면 클립이 마디 a까지 늘어난다」처럼 붙이는 길이 있다. `tests/arrangement_step.rs`의 기대는 바꾸지 않아도 된다(그 시험은 이 갈래를 보지 않는다). 재현(동작 기록): `arrangement_step_text_does_not_mention_push_extension` | `step_input.rs:196-200` |
| 제안 3 | 제안 | `step_ghost`의 문서 주석이 아직 「클립 끝에서 이어 쓰면 클립이 늘어나는 구간(`ExtendClip`, 리뷰 1 제안 5) … 클립 안이면 `None`」이다. 리뷰 2 지적 2 대응 뒤에는 클립 안이라도 늘어나면 고스트가 있다(함수 안 주석은 고쳐졌다). 리뷰 2가 이 주석을 짚었으나 고쳐지지 않았다 | `step_input.rs:214-218` |

범위 밖 관찰(판정에 넣지 않음): 없음.

## 8. 판정

- [x] 병합 가능
- [ ] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

리뷰 2의 지적 2건과 제안 2건은 모두 고쳐졌고, r2 `brk_` 4개를 포함한 r1·r2·`arrangement`·`arrangement_step` 시험이 회귀 없이 통과한다. 새 따라가기(`keep_current_track`)는 되돌리기·다시 실행에도 맞게 걸리고, 행이 그대로인 편집과 피아노롤 뷰에서는 걸리지 않는다. 새 고스트는 밀기·덮어쓰기·꼬리·막힘·잘림·마디 중간·u64 끝의 52갈래에서 확정 결과와 같다. 이 리뷰는 깨뜨린 시험이 없고 남은 것은 제안 3건(의도 기록, 접근성 글, 주석)뿐이다.

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다
- [x] 깨뜨리는 테스트를 실제로 실행했다(사람 Mac, 개별 시험 바이너리)
- [x] REQ ID를 하나씩 대조했다(5.10 항목별, 5.11, 7.4, UI-3)
- [x] `git diff`에 Task 범위 밖의 변경이 없다 — `git diff main..HEAD --stat` 7개 파일. 제품 코드는 `arrangement/{mod,scene}.rs`, `step_input.rs`, `window.rs`뿐이고 나머지는 리뷰 2 시험·문서다
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다 — 대응 커밋은 제품 코드와 보고서만 바꿨다(`review_s4_t1_r2.rs`는 리뷰 2 커밋 `d3c0b2f`에서 더해진 그대로)
- [x] 새 의존성이 있으면 라이선스를 확인했다 — 새 의존성 없음(`Cargo.toml`·`Cargo.lock` 변경 없음)
- [x] 스타일 지적을 적지 않았다
