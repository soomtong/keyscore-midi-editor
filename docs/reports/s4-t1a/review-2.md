# 적대적 리뷰: S4-T1a 배치 뷰 Element (리뷰 2회차)

- 리뷰어 세션: 구현 세션·1회차 리뷰 세션과 다른 새 서브 에이전트 세션. 구현 컨텍스트를 물려받지 않았다.
- 대상 커밋: `00a7021`(브랜치 `s4/t1a-arrangement-element`, `main...HEAD`의 `crates/` 변경). 1회차 지적 수정은 `6afdebd`(지적 1), `ff5e440`(지적 2), `f2e1b50`(지적 3)
- 빌드: `CARGO_TARGET_DIR=target/review`. 깨뜨리기 시험은 `crates/keyscore-app/tests/review_s4_t1a_r2.rs`

## 1. 코드만 읽고 적은 「내가 검사할 것」

`arrangement/{mod,element}.rs`, `arrangement_window.rs`, `window.rs`·`selection.rs`·`pianoroll_window.rs` 변경분과 커서·현재 트랙을 바꾸는 모든 곳(`pianoroll.set_cursor(`, `current_track = `)을 읽고 시험 파일을 열기 전에 적었다.

1. 지적 1 수정(`apply_mode_event`의 `entered_arrangement`)의 형제 길: 배치 뷰 Element가 「다시 보이게 되는」 길이 `v` 말고도 있는가. 배치 뷰 Step은 Element 대신 글 표시를 그리고 커서 틱을 나아가게 한다(`step_move_to`). Normal로 돌아올 때 뷰는 그대로라 `entered_arrangement`가 거짓이다.
2. 지적 1 수정의 따라가기는 마지막으로 그린 크기(`Inner::width/height`)를 쓴다. 피아노롤에 있는 동안 배치 뷰는 그려지지 않는다. 그 사이 패널(인스펙터·트랙 목록·하단) 토글로 주 뷰 크기가 바뀌면 낡은 크기로 따라가고, `set_size`는 첫 크기에서만 미뤄 둔 요청을 적용한다.
3. 지적 2 수정(`ensure_visible`·`center`에서 `rows`를 커서 줄까지 늘림)의 형제 길: 현재 트랙 id는 그대로인데 줄 번호가 바뀌는 문서 편집(`track::MoveUp/MoveDown`, 위 트랙의 삭제·undo). 따라가기는 `set_current_track`(id가 바뀔 때)과 커서 이동에만 걸려 있다. `keep_current_track`도 `current_track`을 직접 바꾸고 따라가지 않는다.
4. 지적 2 수정의 회귀: 늘린 `rows`가 undo로 트랙이 줄어든 뒤 남아 스크롤 한계·장면 줄이 실제보다 커지지 않는가.
5. 지적 3 수정(`one_line`)이 `\r\n`, 줄바꿈만 있는 이름, U+2028을 받는가. 시험용 `painted_labels`도 같은 글을 적는가.
6. `select::All`(메뉴에도 있다)이 배치 뷰에서 Normal이 아닌 모드(Step 등)에서도 클립 선택을 만드는가. 그때 FSM 선택과 클립 선택이 어긋나는가.
7. 줌·`CenterCursor`가 크기를 알기 전(`!sized`)에 오면 `zoom`은 배율만 바꾸고 따라가기 요청을 남기지 않는다. 창이 배치 뷰로 열리므로 닿는 길이 있는가.

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 배치 뷰 Step 뒤 Normal | 없음 | 깨짐(시도 1) |
| 2 피아노롤에 있는 동안 크기 변화 | 없음 | 깨짐(시도 3) |
| 3 현재 트랙 줄이 편집으로 바뀜 | 없음 | 깨짐(시도 2) |
| 4 새 트랙 → undo 뒤 한계 | 없음 | 시도 4, 못 깨뜨림 |
| 5 줄바꿈 변형 | 일부 | `brk_newline_in_clip_name_or_lyric_paints`는 `\n`만. 시도 5, 못 깨뜨림(gpui `shape_line`의 검사는 `'\n'`만이다) |
| 6 Step의 `select::All` | 없음 | 시도 6, 못 깨뜨림 |
| 7 크기 전 줌 | 없음 | 창은 열자마자 배치 뷰를 그려 UI 경로로 닿지 않는다. 시도하지 않았다 |

1회차 시험 `review_s4_t1a.rs`(7), `arrangement.rs`(13), `arrangement_ui.rs`(8)는 이 커밋에서 모두 통과한다. 수정 커밋들의 회귀는 찾지 못했다.

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | 트랙 3, 배치 뷰에서 `Enter(Step)` → 계이름 `c enter` 60번(4분음표 60개 = 15마디) → `ToNormal`. 배치 뷰에 커서 막대가 있는가 | 깨짐. 커서 (0, 57600), 뷰포트 `first_tick` 0·폭 1048 px(약 11마디) 그대로. `scene.cursor` `None` | `brk2_cursor_after_step_input_in_arrangement_is_visible` |
| 2 | 트랙 60, 현재 트랙 줄 0에서 `track::MoveDown` 40번(현재 트랙이 줄 40). 커서 줄이 보이는가 | 깨짐. `first_row` 0(보이는 줄 약 21), `scene.cursor_row` `None` | `brk2_moving_current_track_down_is_followed` |
| 3 | 인스펙터를 접어 넓은 주 뷰(1308 px)에서 `v` → 피아노롤 `ctrl-l` 11번(11마디 = 1056 px) → 인스펙터 펴기(주 뷰 1048 px) → `v`. 커서 막대가 보이는가 | 깨짐. 따라가기는 낡은 폭 1308로 판단해 움직이지 않고, 그린 폭은 1048. `scene.cursor` `None` | `brk2_follow_on_v_uses_current_width` |
| 4 | 트랙 60, `ctrl-j` → `track::New` → `cmd-z` → `ctrl-k`. 늘린 `rows`가 남는가 | 못 깨뜨림. `first_row` ≤ 60 − 보이는 줄, 장면 줄 < 60, 맨 위로 돌아감 | `brk2_new_track_then_undo_restores_row_limit` |
| 5 | 이름 `"A\r\nB\u{2028}C"`와 `"\n"`인 클립 둘을 그림 | 못 깨뜨림. 패닉 없음, 그린 글에 `\n`·`\r` 없음 | `brk2_crlf_and_newline_only_names_paint` |
| 6 | 트랙 2, 배치 뷰 `Enter(Step)` → `select::All` 디스패치 → `ToNormal`. FSM 선택 유무와 클립 선택이 같은가 | 못 깨뜨림(Step·Normal 모두 일치) | `brk2_select_all_in_arrangement_step_keeps_fsm_consistent` |

실행: `CARGO_TARGET_DIR=target/review cargo test -p keyscore-app --test review_s4_t1a_r2` → 3 통과, 3 실패(시도 1·2·3). 시험 파일은 `cargo fmt`·`cargo clippy -p keyscore-app --test review_s4_t1a_r2 -- -D warnings`를 통과한다.

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 클립 겹침 없음·노트는 클립 안·채널 1–16 | 아니오 | 이 Task는 문서를 읽기만 한다 |
| 선택은 문서에 있는 클립만 | 아니오 | `selection_document_changed` → `arrangement_document_changed` |
| FSM 선택 유무 = 노트 선택 ∨ 클립 선택 | 찾지 못함 | 1회차 시도 5와 같은 길. 수정 커밋들은 이 길을 바꾸지 않았다 |
| 배치 뷰(Normal)가 보일 때 커서가 보인다(계획 「끝의 정의」 「커서가 움직이면 뷰포트가 따라간다」, 결정 2절) | 예 | 시도 1(배치 뷰 Step), 시도 2(현재 트랙 순서 바꾸기), 시도 3(피아노롤에 있는 동안 크기 변화) |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 5.10 배치 뷰 격자, 클립 색(없으면 트랙 색) | 충족 | `arrangement/scene.rs`, 단위 시험 3 |
| 5.10 클립 이름·첫 소절 가사 | 충족 | `arrangement/element.rs:297` `one_line`, 1회차 시도 3·이번 시도 5 |
| 5.10 `v` 전환, `Enter` 진입 | 충족 | 시험 14 |
| 5.10 표 `h/l`·`j/k`·`Ctrl+h/l`·`Ctrl+j/k` | 충족 | `arrangement_window.rs`, 시험 16 |
| 5.11 `Tab` 다음 트랙·시간 유지 | 충족 | 시험 16 |
| 5.11·결정 2절 커서(트랙, 틱)가 보이게 따라감 | 부분 충족 | `v` 진입(지적 1 수정)·새 트랙(지적 2 수정)은 됨. 배치 뷰 Step 뒤, 현재 트랙 순서 바꾸기, 피아노롤에 있는 동안 크기 변화 뒤에는 따라가지 않음(지적 1·2·3) |
| 7.4 휠/`Shift+휠` 스크롤, `Cmd+휠`·핀치 줌 | 충족 | `arrangement/element.rs` `register_mouse`, 시험 19 |
| MS-5 클릭 → 커서 | 부분 충족(결정 대기) | 결정 7절 1에 사람 질문으로 올라갔다. 판정 근거에서 뺀다 |
| MS-7 두 손가락 스크롤, 핀치 줌 | 충족 | 시험 19 |
| A13 `Esc`: 선택 해제, 뷰 유지 | 충족 | `selection.rs` `select_clear`, 시험 14·18 |
| UI-4 재생 헤드 | 충족 | 시험 21 |
| 단계 게이트: 벤치 트랙 64 × 클립 200 | 충족(보고) | `benches/arrangement.rs`. 리뷰에서 다시 재지 않았다 |

부분 충족(5.11 따라가기)은 미충족으로 센다.

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음. `keyscore-midi`·엔진 스케줄러 변경 없음(`git diff main...HEAD -- crates/`).
- 제품 코드의 `unwrap`/`expect`: 없음.
- 에러가 삼켜지는 곳: `arrangement/element.rs` `let _ = label.line.paint(...)`(1회차에서 받아들임). 새로 생긴 곳 없음.
- 패닉 경로: 1회차 지적 3의 `shape_line` 패닉은 사라졌다(시도 5).

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 수정 | 배치 뷰 Step에서 음을 쓰며 커서가 나아간 뒤 Normal로 돌아오면 배치 뷰가 커서를 따라가지 않는다(1회차 지적 1의 형제 길). 재현: 시도 1. 기대: 커서 막대가 보인다. 실제: `first_tick` 0 그대로, `scene.cursor` `None`. `step_move_to`·`step_enter`의 커서 이동은 `cursor_moved`를 거치지 않아 `follow_arrangement_cursor`를 부르지 않고, Step → Normal은 뷰가 같아 `entered_arrangement`도 거짓이다. Step 격자 표시(S4-T1b)와 별개로, 다시 그려지는 Normal 배치 뷰의 따라가기는 이 Task의 「끝의 정의」다. 고칠 자리의 예: 배치 뷰 Element가 다시 보이게 되는 모드 전이(Step → 다른 모드)에서도 따라가기 | `window.rs:343`, `step_input.rs:367`, `arrangement_window.rs:69` |
| 2 | 수정 | 현재 트랙 id는 그대로이고 줄 번호만 바뀌는 문서 편집 뒤 따라가지 않는다(1회차 지적 2의 형제 길). 재현: 시도 2(`track::MoveDown` 40번, 메뉴·팔레트로 닿는다). 위 트랙을 지운 것의 undo, 위 트랙 삽입(`NewAbove`가 아닌 다른 창·undo)도 같은 길이다. 기대: 현재 트랙 줄이 보인다. 실제: `first_row` 0, `cursor_row` `None`. 따라가기가 `set_current_track`(id가 바뀔 때)에만 걸려 있다. 고칠 자리의 예: `document_changed`에서 배치 뷰이고 커서 줄이 바뀌었으면 따라가기 | `track_list.rs:162`, `window.rs:459`, `window.rs:446-452` |
| 3 | 수정 | 지적 1 수정의 따라가기는 마지막으로 그린 크기를 쓴다. 피아노롤에 있는 동안 패널 토글로 주 뷰가 좁아진 뒤 `v`로 오면 낡은 폭으로 판단해 커서가 화면 밖에 남는다. 재현: 시도 3(인스펙터 접힘 1308 px → 펼침 1048 px, 커서 11마디). 기대: 커서 막대가 보인다. 실제: `scene.cursor` `None`. `set_size`는 첫 크기에서만 미뤄 둔 요청을 적용한다. 고칠 자리의 예: 뷰 진입 따라가기를 다음 `set_size`(실제 크기·트랙 수)에서 적용하도록 미뤄 두기. 이렇게 하면 지적 2 수정의 `rows` 늘리기도 필요 없어진다 | `arrangement/mod.rs:327`, `:377-390`, `window.rs:343` |
| 4 | 제안 | 1회차 시도 1·2·3을 고친 커밋은 시험을 1회차 리뷰 파일(`review_s4_t1a.rs`)에만 두었다. 형제 길(지적 1·2·3)이 빠진 것은 수정 범위를 「재현 시험 하나」로 잡았기 때문이다. 다음 수정은 「배치 뷰 Element가 보이는 상태로 바뀌는 길」과 「커서 줄이 바뀌는 길」을 목록으로 적고 각각 시험한다 | `docs/reports/s4-t1a/report.md` |

## 8. 판정

- [ ] 병합 가능
- [x] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

지적 1·2·3(수정)을 고치고 `review_s4_t1a_r2.rs`의 실패 시험 셋(시도 1·2·3)을 PR에 넣어 통과시킨 뒤 재리뷰한다. 1회차 지적 1·2·3의 수정 자체는 각 재현 경로에서 실제로 동작하고 회귀는 찾지 못했다(시도 4·5, 기존 시험 28개 통과).

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다
- [x] 깨뜨리는 테스트를 실제로 실행했다
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다(`Cargo.lock`·`deny.toml`은 `main`의 정비 병합분)
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음)
- [x] 스타일 지적을 적지 않았다
