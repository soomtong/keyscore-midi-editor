# 적대적 리뷰: S4-T1a 배치 뷰 Element (리뷰 3회차)

- 리뷰어 세션: 구현 세션, 1·2회차 리뷰 세션과 다른 새 서브 에이전트 세션. 구현 컨텍스트를 물려받지 않았다.
- 대상 커밋: `bb14241`(브랜치 `s4/t1a-arrangement-element`, `main...HEAD`의 `crates/` 변경). 2회차 지적 수정은 `783f9a3`
- 빌드: `CARGO_TARGET_DIR=target/review`. 깨뜨리기 시험은 `crates/keyscore-app/tests/review_s4_t1a_r3.rs`

## 1. 코드만 읽고 적은 「내가 검사할 것」

`arrangement/{mod,element,scene}.rs`, `arrangement_window.rs`, `window.rs`·`selection.rs`·`pianoroll_window.rs` 변경분과 커서·현재 트랙을 바꾸는 곳(`set_cursor(`, `current_track = `, `cursor_moved`, `set_current_track`)을 읽고 시험 파일을 열기 전에 적었다.

1. `observe_cursor`는 커서가 바뀌었을 때만 따라간다. 커서를 바꾸지 않는 `CenterCursor`가 그 뒤 그리기에서 `ensure_visible`에 덮이지 않는가(특히 `follow_next`가 켜진 직후).
2. 뷰만 바꾸는 입력(휠, `Shift+휠`, `Cmd+휠`·핀치의 `zoom_at`, `Cmd+A`, `Esc`, 패널 토글로 폭 변화)과 단순 다시 그리기 뒤에 뷰포트가 커서로 되돌아가지 않는가.
3. `set_size`의 미뤄 둔 요청(`pending`) 적용과 같은 프레임의 `observe_cursor`가 겹칠 때(처음 그리기, 크기 0) 순서가 맞는가. `Center` 뒤 `ensure_visible`이 다시 옮기지 않는가.
4. 길마다 부르던 따라가기(`arrangement_cursor_moved`, `set_current_track`, `cursor_moved_quietly`)가 그대로 남았다. 이 즉시 따라가기가 낡은 크기를 쓰거나 그리기 때 따라가기와 어긋나는 길이 있는가.
5. `ensure_visible`의 오른쪽 여유(뷰 폭 1/8)가 클릭에도 걸린다. 이미 보이는 칸을 눌러도 뷰포트가 밀리는가.
6. 이 Task가 창 뿌리에 붙인 배치 뷰 처리기(`cursor::PrevClipBoundary`/`NextClipBoundary`/`TrackUp`/`TrackDown`)는 뷰를 가리지 않는다. 명령 팔레트(명령 표에 있다)로 피아노롤에서 실행하면 피아노롤 커서가 따라가지 않은 채 옮겨지는가.
7. 재생 중 매 프레임 그리기(`request_animation_frame`)가 커서를 바꾸는 길이 있는가(재생이 커서를 옮기면 매 프레임 되돌림).
8. `rows = max(rows, cursor.0 + 1)`이 `observe_cursor` 뒤에 남아 스크롤 한계를 키우는가.

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 `CenterCursor`가 덮이지 않음 | 없음 | 시도 1, 못 깨뜨림 |
| 2 뷰만 바꾸는 입력 뒤 되돌리지 않음 | 일부 | `arrangement_follows_cursor_changes_but_not_unrelated_edits`는 `Shift+휠`과 트랙 이름 편집만. 시도 2, 못 깨뜨림 |
| 3 `pending`과 `observe_cursor` 순서 | 없음 | 코드로 확인. `set_size`가 먼저 미뤄 둔 요청을 적용하고 `observe_cursor`가 뒤따른다. `Center` 뒤의 `ensure_visible`은 커서가 이미 보여 움직이지 않는다(보이는 줄이 1 미만인 높이만 예외). 창은 열자마자 그려 UI 경로로 닿지 않는다 |
| 4 즉시 따라가기와 그리기 때 따라가기 | 일부 | 즉시 따라가기는 배치 뷰가 보일 때만 불리고(`in_arrangement`) 그 크기는 지금 크기다. 배치 뷰 Step(글 표시)에서도 주 뷰 크기는 같다. 어긋남을 찾지 못했다 |
| 5 보이는 칸 클릭 | 없음 | 시도 3, 깨짐 |
| 6 피아노롤에서 배치 뷰 커서 Action | 없음 | 시도 4, 깨짐 |
| 7 재생 중 커서 | 코드로 확인 | `set_cursor`·`current_track =`를 부르는 곳에 transport·engine이 없다. 재생은 커서를 바꾸지 않는다. MIDI 시험은 돌리지 않았다 |
| 8 `rows` 늘리기 잔류 | 2회차 시도 4 | `observe_cursor`는 `set_size` 뒤라 `rows`가 실제 트랙 수다. 잔류 없음 |

기존 시험: `arrangement`(13), `arrangement_ui`(재생 헤드 시험 1개를 빼고 8), `review_s4_t1a`(7), `review_s4_t1a_r2`(6) 모두 통과. 2회차의 실패 시험 셋은 이제 통과한다.

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | 트랙 60, 커서 (30, 40마디). 휠로 왼쪽 위 끝까지 → 그리기 두 번 → `view::CenterCursor` → 그리기 두 번 | 못 깨뜨림. 휠 뒤 되돌리지 않고, 가운데 맞춤(x = 폭/2, 가운데 줄 30.5)이 다시 그려도 남는다 | `brk3_center_cursor_after_wheel_is_kept_across_paints` |
| 2 | 트랙 60, 커서 (0, 20마디). 휠로 오른쪽 아래 멀리 → 핀치 → `Cmd+휠` → `select::All` → `select::Clear` → `ToggleInspector` | 못 깨뜨림. 각 단계 뒤 커서가 계속 화면 밖이고 `first_tick`·`first_row`가 입력이 정한 값 그대로 | `brk3_view_only_inputs_never_yank_back_to_cursor` |
| 3 | 트랙 3, 처음 뷰(폭 1048 px). 줄 1의 오른쪽 끝에서 4 px 안쪽을 클릭 | 깨짐. 커서 (1, 38400)는 처음부터 x 960에 보였는데 `first_tick` 0 → 1720(43 px 밀림) | `brk3_click_on_visible_cell_near_right_edge_does_not_scroll` |
| 4 | 트랙 3, 첫 트랙 [40, 42마디) 클립. `v`(피아노롤) → `cursor::NextClipBoundary` 디스패치(명령 팔레트 「다음 클립 경계」와 같은 길) | 깨짐. 피아노롤 커서 153600 → 161280, 피아노롤 뷰포트 148840..159320 그대로라 커서가 화면 밖 | `brk3_clip_boundary_action_in_piano_roll_keeps_cursor_visible` |

실행: `CARGO_TARGET_DIR=target/review cargo test -p keyscore-app --test review_s4_t1a_r3` → 2 통과, 2 실패(시도 3·4). 시험 파일은 `rustfmt`·`cargo clippy -p keyscore-app --test review_s4_t1a_r3 -- -D warnings`를 통과한다.

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 클립 겹침 없음·노트는 클립 안·채널 1–16 | 아니오 | 이 Task는 문서를 읽기만 한다 |
| 선택은 문서에 있는 클립만 | 아니오 | `selection_document_changed` → `arrangement_document_changed` |
| FSM 선택 유무 = 노트 선택 ∨ 클립 선택 | 찾지 못함 | 시도 2에서 `All`·`Clear` 뒤 클립 선택이 맞게 바뀐다 |
| 배치 뷰(Normal)가 보일 때 커서가 바뀌면 커서가 보인다 | 아니오 | 2회차 시도 1·2·3 통과, `observe_cursor` |
| 커서가 그대로면 뷰만 바꾸는 입력의 뷰포트를 되돌리지 않는다 | 아니오 | 시도 1·2 |
| 피아노롤이 보일 때 피아노롤 커서가 보인다(S3-T1 규칙) | 예 | 시도 4. 이 Task가 붙인 처리기 |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 5.10 배치 뷰 격자, 클립 색(없으면 트랙 색) | 충족 | `arrangement/scene.rs` `build_clips`, 단위 시험 |
| 5.10 클립 이름·첫 소절 가사 | 충족 | `arrangement/element.rs` `one_line`, 1·2회차 시도 |
| 5.10 `v` 전환, `Enter` 진입 | 충족 | `arrangement_v_enter_esc_transitions` |
| 5.10 표 (없음)·`Ctrl` 행의 `h/l`·`j/k` | 충족(배치 뷰 안) | `arrangement_window.rs`, `arrangement_keys_move_cursor_and_follow`. 같은 Action을 피아노롤에서 실행하면 지적 2 |
| 5.11 `Tab` 다음 트랙·시간 유지 | 충족 | 시험 16 |
| 5.11·결정 2절 커서(트랙, 틱)가 보이게 따라감 | 충족 | `arrangement/mod.rs:385` `observe_cursor`, 2회차 시험 셋·시도 1·2 |
| 7.4 휠/`Shift+휠` 스크롤, `Cmd+휠`·핀치 줌 | 충족 | `element.rs` `register_mouse`, 시도 2 |
| MS-5 클릭 → 커서 | 결정 대기(결정 7절 1) | 판정 근거에서 뺀다. 클릭 뒤 뷰포트 밀림은 지적 1(제안) |
| MS-7 두 손가락 스크롤, 핀치 줌 | 충족 | 시도 2 |
| A13 `Esc`: 선택 해제, 커서·뷰 유지 | 충족 | 시도 2(`select::Clear` 뒤 뷰포트 그대로) |
| UI-4 재생 헤드 | 충족(이번에 돌리지 않음) | `arrangement_playhead_follows_transport`. 재생이 커서를 바꾸지 않아 매 프레임 그리기가 되돌리지 않음을 코드로 확인 |
| 단계 게이트: 벤치 트랙 64 × 클립 200 | 충족(보고) | `benches/arrangement.rs`. 다시 재지 않았다 |

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음. `keyscore-midi`·엔진 스케줄러 변경 없음.
- 제품 코드의 `unwrap`/`expect`: 없음(`git diff main...HEAD -- crates/keyscore-app/src`의 추가 줄 검색).
- 에러가 삼켜지는 곳: `arrangement/element.rs` `let _ = label.line.paint(...)`(1회차에서 받아들임). 새로 생긴 곳 없음.

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 제안 | 이미 보이는 칸을 클릭해도 뷰포트가 밀린다. 재현: 시도 3(줄 1, 오른쪽 끝 4 px 안쪽). 기대: 누른 칸이 보였으면 뷰포트 그대로(피아노롤 클릭과 같다. 피아노롤 따라가기에는 여유가 없다). 실제: `first_tick` 0 → 1720, 누른 자리 아래 내용이 43 px 왼쪽으로 간다. 클릭은 `arrangement_cursor_moved` → `ensure_visible`을 거치고 그 오른쪽 여유(뷰 폭 1/8)가 키 이동용이라 클릭에도 걸린다. 지금은 화면이 살짝 튀는 정도지만, 7.4 더블클릭(클립 안으로 들어감·빈 클립 생성, S4-T4)의 둘째 누름이 다른 칸에 떨어지는 원인이 된다. 고칠 자리의 예: 클릭 경로는 여유 없이 「보이게만」. 받아들이지 않으면 이유를 보고서에 적고 시도 3 시험을 지금 동작에 맞게 바꾼다 | `arrangement_window.rs:154-172`, `arrangement/mod.rs:331-356` |
| 2 | 수정 | 이 Task가 붙인 배치 뷰 커서 처리기(`PrevClipBoundary`·`NextClipBoundary`·`TrackUp`·`TrackDown`)가 피아노롤에서도 실행된다. 기본 키맵은 `Normal > Arrangement`에만 묶지만 처리기는 창 뿌리(`pianoroll_window.rs:34`)에 뷰를 가리지 않고 붙고, 명령 팔레트는 명령 표의 모든 줄(「다음 클립 경계」·「위 트랙으로」…)을 실행할 수 있다. 사용자 키맵으로도 닿는다. 재현: 시도 4. 기대: 피아노롤에서는 아무것도 하지 않거나(`in_arrangement`가 아니면 전파), 옮겼으면 피아노롤 뷰포트가 커서를 보인다. 실제: 피아노롤 커서가 153600 → 161280(클립 끝)으로 옮겨지고 피아노롤 뷰포트(148840..159320)는 따라가지 않는다. `arrangement_cursor_moved`는 배치 뷰만 따라간다. `TrackUp`/`TrackDown`도 같은 길로 피아노롤 `Tab` 규칙(5.11 음높이 옮기기)을 거치지 않고 트랙을 바꾼다. 이 Task 전에는 처리기가 없어 아무 일도 없었다 | `arrangement_window.rs:44-53`, `:61-66`, `:76-105` |

`observe_cursor`로 모은 따라가기 설계 자체는 이번 시도에서 깨지지 않았다. 따라가야 할 길(2회차 셋, 1회차 둘, 키·클릭·새 트랙·순서 바꾸기)은 모두 따라가고, 뷰만 바꾸는 입력(휠, `Cmd+휠`, 핀치, `Cmd+A`, `Esc`, 패널 토글, 다시 그리기)은 되돌리지 않으며, `CenterCursor`의 가운데 맞춤도 덮이지 않는다.

## 8. 판정

- [ ] 병합 가능
- [x] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

지적 2(수정)를 고치고 시도 4 시험을 PR에 넣어 통과시킨다. 지적 1(제안)은 받아들이면 시도 3 시험을 함께 넣고, 거절하면 이유를 보고서에 적는다. 이번이 3회차라 다음 리뷰에서도 판정이 안 나면 프로토콜 [8]에 따라 결정 요청으로 바꾼다. 남은 지적은 작고 따라가기 설계와 무관하므로 재리뷰는 지적 2의 수정과 그 형제(같은 처리기를 다른 뷰·모드에서 실행하는 길)만 보면 된다.

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다
- [x] 깨뜨리는 테스트를 실제로 실행했다
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다(`Cargo.lock`·`deny.toml`은 `main`의 정비 병합분, `review_s2_t6f_r3`·`review_s3_t1_r2`·`review_s3_t2`는 `a260baf`의 전제 갱신)
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음)
- [x] 스타일 지적을 적지 않았다
