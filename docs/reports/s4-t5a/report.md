# Task 보고: S4-T5a 새 프로젝트 기본값과 세그먼트 버튼

- PR: 브랜치 `s4/t5a-new-project-defaults`
- 계획 파일: docs/reports/s4-t5a/plan.md
- 계획 대비 달라진 점:
  - 시험 #15 `open_failure_without_window_opens_starter_window`를 더했다(열기 실패 시트용 빈 창, `files.rs`의 `Settled::NeedWindow`).
  - 시험용 접근자 `ProjectWindow::view_segment_selected()`를 더했다. 마지막으로 그린 버튼의 선택 모양이라, 모드 상태가 아니라 그려진 것을 본다.
  - `starter_round_trips_through_ksq`는 프로젝트 값 대신 다시 쓴 글로 견준다(트랙 id는 파일에 쓰지 않는다).

## 구현 요약

- `keyscore-core/src/project.rs`: `Project::starter()`(Lead 채널 1·색 0, Drums 채널 10·색 1, 기본 가상 포트, 120, 4/4, 조성 없음, 클립 없음). `Project::new()` 문서를 「빈 프로젝트」로 고쳤다.
- `keyscore-core/src/track.rs`: crate 안 상수 `Channel::ONE`, `TrackColor::FIRST`·`SECOND`(`unwrap` 없이 만들려고).
- `keyscore-app/src/lib.rs`: `open_new_project_window`. `file::New` 처리기와 앱 시작 첫 창이 쓴다.
- `keyscore-app/src/files.rs`·`autosave.rs`: 시트를 띄우려고 여는 빈 창도 `open_new_project_window`.
- `keyscore-app/src/window.rs`: `render_view_segment`·`with_view_segment`. 주 뷰 위 막대에 「피아노롤」「배치 뷰」 버튼(`view-segment-pianoroll`·`view-segment-arrangement`), 지금 뷰가 `selected`. 누르면 지금 뷰와 다를 때만 `view::Toggle`을 낸다. 막대는 모드 키 컨텍스트 겹 바깥이고 `content`의 누름 처리기가 포커스를 문서로 돌린다.

## 테스트 결과

~~~
cargo test --workspace --no-fail-fast: 3276 통과, 12 실패
실패 12는 모두 CoreMIDI `-304`(review_s2_t5c 4, transport_bar 2, keyscore-midi os_ports 6).
세 바이너리를 따로 다시 돌리면 23·6·6 모두 통과.
keyscore-core starter: 3 통과, keyscore-app new_project: 11 통과, autosave 새 시험 1 통과
~~~

| 계획의 테스트 # | 실제 테스트 이름 | 상태 |
| --- | --- | --- |
| 1 | `project::tests::starter_has_lead_and_drums_tracks` | 통과 |
| 2 | `project::tests::starter_has_default_tempo_meter_and_no_key` | 통과 |
| 3 | `project::tests::starter_round_trips_through_ksq` | 통과 |
| 4 | `new_project::new_action_opens_lead_and_drums_window` | 통과 |
| 5 | `new_project::new_window_is_pristine_and_closes_without_prompt` | 통과 |
| 6 | `new_project::open_replaces_new_starter_window` | 통과(구현 전에도 통과: 기존 동작을 지키는 시험) |
| 7 | `new_project::add_track_in_new_project_gets_track_3_on_channel_2` | 통과 |
| 8 | `new_project::new_window_is_not_a_recent_file` | 통과(구현 전에도 통과: 기존 동작을 지키는 시험) |
| 9 | `new_project::segment_marks_current_view` | 통과 |
| 10 | `new_project::segment_click_switches_view` | 통과 |
| 11 | `new_project::segment_click_on_current_view_keeps_view` | 통과 |
| 12 | `new_project::segment_click_keeps_keys_on_main_view` | 통과 |
| 13 | `new_project::segment_click_outside_normal_matches_menu` | 통과 |
| 14 | `autosave::recovery_without_window_opens_starter_window` | 통과(구현 줄을 되돌려 실패 확인) |
| 15 | `new_project::open_failure_without_window_opens_starter_window` | 통과(구현 줄을 되돌려 실패 확인) |

계획에 있었지만 쓰지 않은 테스트: 없음. 앱 시작의 첫 창(`lib::run`)은 시험 하네스가 부르지 않는다. 같은 함수(`open_new_project_window`)를 부르는 것으로 덮는다.

## 자동 게이트

- [x] fmt
- [x] clippy -D warnings
- [x] test (`-304` 12개는 따로 통과)
- [x] deny
- [x] `scripts/check-deps.sh`, `scripts/check-deps.test.sh`, `scripts/bench-check.test.sh`

## 알려진 한계

- 창 간·앱 간 클립보드는 S4-T5b.
- 세그먼트 버튼에는 키보드 포커스가 가지 않는다(키는 `v`, 메뉴는 보기 > 배치 뷰).
- Step 등 Normal 밖에서 버튼을 누르면 메뉴와 같이 모드 FSM이 무시한다(뷰가 그대로). 상태줄 안내는 메뉴에도 없어 더하지 않았다.

## 리뷰어에게

- 새 창 기본 트랙은 편집이 아니라 문서 생성 때의 내용이다. 「손대지 않은 창」 판정(`is_pristine`)과 열기 대체, 닫기 시트 없음이 그대로인지 본다.
- 버튼 누름이 포커스를 주 뷰에 남기는지(`segment_click_keeps_keys_on_main_view`), Step에서의 결과가 메뉴와 같은지 본다.
- `Project::new()`로 여는 길(SMF 가져오기 새 창, 시험)은 그대로 빈 프로젝트다.

## 리뷰 1 대응

| # | 심각도 | 대응 | 커밋 |
| --- | --- | --- | --- |
| 1 | 차단 | 고침. 세그먼트 버튼의 `on_click`이 먼저 `focus_document`를 부른다(이미 그 뷰여도). 인스펙터·트랙 목록 버튼과 같은 방식이다. 리뷰어 시험 `review_s4_t5a_r1` 실패 3이 통과로 바뀌었다(7/7). | 0650d14 |
| 2 | 수정 | 고침. 리뷰어 시험 셋이 입력란 포커스 경로를 덮는다. 고침을 빼면 새 시험 `segment_click_treats_typed_name_like_other_panel_buttons`가 실패한다. | 0650d14 |
| 3 | 제안 | 받아들임. `region`의 문서 주석을 제자리로 돌렸다. | 42d5363 |
| 4 | 제안 | 받아들임. `segment_click_treats_typed_name_like_other_panel_buttons`: 이름 입력란에 친 글은 세그먼트를 누를 때와 `track-add`를 누를 때 같은 결과이고, 누른 뒤의 `v`는 주 뷰로 간다. | 0650d14 |

수정 뒤 `new_project` 12/12, `review_s4_t5a_r1` 7/7, clippy·fmt 통과.

## 리뷰 2 대응

판정 「병합 가능」. 제안 2(리뷰 시험을 PR에 넣기)는 받아들여 `review_s4_t5a_r2.rs`(8/8)를 커밋했다. 제안 1(비활성 창의 패널 버튼 누름은 치던 값이 화면에 남는다, 이 Task 전부터 모든 패널 버튼이 같음)은 범위 밖이라 HANDOFF의 후속 항목에 올린다. 실제 앱에서 재현되면 별도 Task로 연다.
