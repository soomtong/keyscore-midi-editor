# 적대적 리뷰: S4-T5a 새 프로젝트 기본값과 세그먼트 버튼 (리뷰 1회차)

- 리뷰어 세션: 구현 세션과 다른 새 서브 에이전트 세션(구현 컨텍스트를 물려받지 않음)
- 대상 커밋: `8886dd2` (브랜치 `s4/t5a-new-project-defaults`, `git diff main...s4/t5a-new-project-defaults`)
- 리뷰 시험: `crates/keyscore-app/tests/review_s4_t5a_r1.rs`

## 1. 코드만 읽고 적은 「내가 검사할 것」

1. `Project::starter()`의 트랙 둘(이름·채널·색·포트·클립 없음), 120·4/4·조성 없음, 부를 때마다 새 트랙 id(두 창 사이 id 겹침 없음).
2. 「제목 없음」 창을 여는 모든 길(`file::New`, `lib::run` 첫 창, 복구 시트용 빈 창, 열기 실패 시트용 빈 창)이 `open_new_project_window`를 쓰는지, SMF 가져오기 새 창은 `Project::new()`/가져온 내용 그대로인지.
3. 새 창이 손대지 않은 창(`is_pristine`)인지: 닫기·끝내기에서 저장을 묻지 않음, 열기·가져오기·복구가 그 창을 대체, 자동 저장본을 만들지 않음.
4. 새 창의 현재 트랙이 Lead, 트랙 추가가 「트랙 3」 채널 2.
5. 세그먼트 버튼: 선택 모양이 뷰를 따라감, 누르면 뷰 전환, 같은 뷰면 그대로, Normal 밖에서 메뉴와 같은 결과.
6. 결정 3절 3 「누른 뒤의 키는 주 뷰로 간다」: 문서 포커스일 때뿐 아니라 텍스트 입력란(템포·인스펙터 이름·검색 막대)이나 팔레트에 포커스가 있을 때도. `focus_document_on_press`는 「버튼의 왼쪽 누름 + 입력란 포커스」면 아무것도 안 하고 버튼 클릭 처리기에 맡기는데, 세그먼트 버튼의 `on_click`은 `focus_document`를 부르지 않는다. 의심 지점.
7. 렌더 변경(주 뷰 위에 막대를 끼움)이 피아노롤·배치 뷰 마우스 좌표 계산을 어긋나게 하는지.
8. 세그먼트 누름이 문서를 바꾸지 않는지(pristine 유지).

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 starter 값·id 유일 | 있음 | core `starter_*` 3개 |
| 2 모든 새 창 길 | 부분 | New·복구·열기 실패 있음. `lib::run`은 같은 함수 호출로 덮음(하네스 밖) |
| 3 닫기 시트 없음, 열기 대체 | 있음 | `new_window_is_pristine_and_closes_without_prompt`, `open_replaces_new_starter_window` |
| 3 끝내기 시트 없음, 자동 저장본 없음 | 없음 | 리뷰 시험으로 보강(통과) |
| 4 현재 트랙·트랙 3 | 있음 | |
| 5 선택 모양·전환·같은 뷰·Step | 있음 | |
| 6 입력란·팔레트·검색 막대 포커스에서 누른 뒤 키 | 없음 | `segment_click_keeps_keys_on_main_view`는 처음부터 문서 포커스라 이 경로를 지나지 않는다 |
| 7 마우스 좌표 | 간접 | 피아노롤·배치 뷰 요소가 자기 `bounds.origin` 기준으로 지역 좌표를 낸다(`pianoroll/element.rs:392` 등). 기존 마우스 시험이 보고서 기준 통과 |
| 8 누름이 pristine 유지 | 없음 | 리뷰 시험으로 보강(통과) |

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | 템포 입력란 클릭 → 「배치 뷰」 누름 → 템포 포커스 여부, `v` | 깨짐: 뷰는 바뀌지만 템포 입력란이 포커스를 계속 쥔다 | `segment_click_while_tempo_field_focused_returns_keys_to_main_view` |
| 2 | 인스펙터 이름 입력란에 `x` 입력 중 「배치 뷰」 누름 → `v` | 깨짐: `v`가 입력란 글자로 들어가 뷰가 그대로 | `segment_click_while_inspector_name_focused_returns_keys_to_main_view` |
| 3 | 검색 막대 열고 「배치 뷰」 누름 → `v` | 깨짐: `v`가 검색 입력란으로 감 | `segment_click_with_search_bar_open_returns_keys_to_main_view` |
| 4 | 팔레트 열고 「배치 뷰」 누름 → 팔레트 닫힘, `v` | 못 깨뜨림(`on_mouse_down_out`이 닫고 포커스가 돌아옴) | `segment_click_with_palette_open_closes_palette_and_keys_reach_main_view` |
| 5 | 세그먼트 두 번 누른 뒤 `is_pristine` | 못 깨뜨림 | `segment_clicks_keep_new_window_pristine` |
| 6 | `file::New` 창, `AUTOSAVE_DELAY`+5초 뒤 자동 저장본 | 못 깨뜨림(저장본 없음) | `new_starter_window_writes_no_autosave` |
| 7 | 새 창 둘에서 `app::Quit` → 시트 | 못 깨뜨림(묻지 않음) | `quit_with_new_starter_windows_does_not_prompt` |

실행: `cargo test -p keyscore-app --test review_s4_t5a_r1` → 4 통과, 3 실패(1–3). `--test new_project` 11 통과. `cargo clippy -p keyscore-app --all-targets -- -D warnings` 경고 0, `cargo fmt --all -- --check` 통과.

원인: `window.rs`의 `focus_document_on_press`(1128–1142)는 「기본 동작이 막혔고(버튼) 포커스가 입력란이고 왼쪽 누름」이면 포커스를 그대로 두고 버튼의 클릭 처리기가 문서로 돌리기를 기대한다(주석 1120–1124). 다른 겹 바깥 버튼(인스펙터 `inspector.rs:70,77`, 트랙 목록 `track_list.rs:396`)은 그렇게 한다. 그런데 세그먼트 버튼의 `on_click`(`window.rs:1347–1351`)은 `view::Toggle`만 내고 `focus_document`를 부르지 않는다. `view::Toggle`은 입력란 포커스에서 디스패치돼도 루트 처리기가 받아 뷰는 바뀌므로, 겉보기에는 동작하고 키만 입력란에 남는다.

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 트랙 id 유일 | 아니오 | `Track::new`가 새 id. `starter_has_lead_and_drums_tracks`가 두 번 부름을 견줌 |
| 채널 1–16 | 아니오 | `Channel::ONE`·`DRUMS`는 crate 안 상수, 새 공개 생성자 없음 |
| 클립 겹침·노트는 클립 안 | 해당 없음 | 클립 없음 |
| 손대지 않은 창 판정 | 아니오 | 기본 트랙은 문서 생성 때 내용이라 undo·dirty 없음(시도 5–7) |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 2절 「새 프로젝트 기본값」 | 충족 | `keyscore-core/src/project.rs:30-37`, `keyscore-app/src/lib.rs:219-223`, `autosave.rs:197`, `files.rs:858`, `lib.rs:277` |
| 7.6 「피아노롤 ↔ 배치 뷰: 메인 영역 상단의 세그먼트 버튼」 | 부분 충족(미충족으로 셈) | 버튼은 있고 전환하지만, 결정 3절 3(누른 뒤 키는 주 뷰)이 입력란 포커스에서 깨진다(`window.rs:1347-1351`, 시도 1–3) |
| UI-11 | 충족 | 메뉴·`v`에 더해 세그먼트 버튼 |
| SEQ-7 | 충족 | Drums 채널 10, 새 트랙 채널 2(`add_track_in_new_project_gets_track_3_on_channel_2`) |

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음(변경이 UI·core 모델 생성뿐).
- 제품 코드의 `unwrap`/`expect`: 새로 더한 것 없음(`Channel::ONE` 등 상수로 피함).
- 에러가 삼켜지는 곳: 없음.

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 차단 | 텍스트 입력란(템포·인스펙터 이름·검색 막대)에 포커스가 있을 때 세그먼트 버튼을 누르면 뷰는 바뀌지만 포커스가 입력란에 남아, 뒤의 키(`v` 등 모드 키)가 입력란 글자로 들어간다. 결정 3절 3과 REQ 7.6 행의 의도(세그먼트·`v`가 같은 일) 불일치. `on_click`에서 `view::Toggle` 전에(또는 뒤에) `this.focus_document(window, cx)`를 불러야 한다(다른 겹 바깥 버튼과 같은 규약). 이미 그 뷰일 때도 포커스는 돌려야 한다. 리뷰 시험 3개를 PR에 넣는다 | `crates/keyscore-app/src/window.rs:1347-1351` |
| 2 | 수정 | 이 경로를 덮는 시험이 없다. `segment_click_keeps_keys_on_main_view`는 시작부터 문서 포커스여서 1128행의 「입력란 포커스면 그대로 둠」 분기를 지나지 않는다 | `crates/keyscore-app/tests/new_project.rs` |
| 3 | 제안 | `region`의 문서 주석(「자리표시자 영역. 내용은 S2-T5 이후 채운다.」)이 새 `render_view_segment` 주석 위로 붙어 버렸고 `region`은 주석을 잃었다 | `crates/keyscore-app/src/window.rs:1333` |
| 4 | 제안 | 지적 1을 고칠 때, 입력란의 치던 값이 확정·취소 중 무엇이 되는지(다른 버튼을 누를 때와 같은지)를 시험 하나로 못박기 | `crates/keyscore-app/src/fields.rs` |

## 8. 판정

- [ ] 병합 가능
- [x] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다
- [x] 깨뜨리는 테스트를 실제로 실행했다
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다(`plan/stages/14-S4-...`의 나눔 한 줄은 결정 1절의 기록)
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음, gpui-kit의 `Button` 사용)
- [x] 스타일 지적을 적지 않았다
