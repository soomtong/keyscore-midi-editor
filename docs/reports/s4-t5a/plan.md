# Task 계획: S4-T5a 새 프로젝트 기본값과 세그먼트 버튼

- 브랜치: `s4/t5a-new-project-defaults`
- 관련 REQ: 2절 결정 표 「새 프로젝트 기본값」, 7.6 대응표 「피아노롤 ↔ 배치 뷰」(메인 영역 상단의 세그먼트 버튼), UI-11, SEQ-7, IO-5(최근 파일은 확인만)
- 선행 Task: S2-T7a(새로 만들기·열기·최근 파일), S4-T3(트랙 추가 채널), S4-T1(배치 뷰)
- 관련 결정: `docs/decisions/2026-12-16-s4-t5-new-project-and-clipboard.md` 1–3절
- 관련 스파이크: 없음

## 끝의 정의 (내 말로)

1. 「제목 없음」 새 창(`Cmd+N`, 앱 시작 첫 창, 복구·실패 시트용 빈 창)은 Lead(ch1)·Drums(ch10) 트랙 둘, 120 BPM, 4/4, 조성 없음, 클립 없음으로 열린다. 현재 트랙은 Lead.
2. 그 창은 손대지 않은 창이다. 파일을 열면 그 창이 연 파일 창으로 바뀌고, 닫을 때 저장을 묻지 않는다.
3. 주 뷰 위 막대에 「피아노롤」「배치 뷰」 버튼이 있고 지금 뷰가 선택 모양이다. 누르면 `view::Toggle`과 같이 뷰가 바뀐다(이미 그 뷰면 그대로). 누른 뒤 키는 주 뷰로 간다.
4. 최근 파일은 S2-T7a가 만들었다(`tests/files.rs` 「최근 파일」 절). 이 Task는 새 창이 최근 파일에 들어가지 않는 것만 시험으로 확인한다.

단계 파일과 다른 점: 단계 파일의 S4-T5를 T5a(이 Task)와 T5b(창 간·앱 간 클립보드)로 나눴다(결정 1절).

## 공개 인터페이스 초안

~~~rust
// keyscore-core
impl Project {
    /// 새 프로젝트 기본값(REQ 2): Lead ch1, Drums ch10, 120, 4/4, 조성 없음, 클립 없음.
    pub fn starter() -> Self;
}

// keyscore-app::lib: 「제목 없음」 새 창을 기본값으로 연다(New, 첫 창, 시트용 빈 창이 쓴다).
pub fn open_new_project_window(cx: &mut App) -> OpenWindowTask;
// 세그먼트 버튼 요소 id: "view-segment-pianoroll", "view-segment-arrangement"
~~~

## 테스트 목록

| # | 테스트 이름 | 종류 | 검사하는 것 |
| --- | --- | --- | --- |
| 1 | `starter_has_lead_and_drums_tracks` (core) | 단위 | 이름·채널·색·포트·클립 없음 |
| 2 | `starter_has_default_tempo_meter_and_no_key` (core) | 단위 | 120, 4/4, 조성 없음 |
| 3 | `starter_round_trips_through_ksq` (core) | 단위 | `.ksq` 쓰기·읽기 같음 |
| 4 | `new_action_opens_lead_and_drums_window` | UI | `Cmd+N` 창의 트랙 둘, 현재 트랙 Lead |
| 5 | `new_window_is_pristine_and_closes_without_prompt` | UI | undo 0, 바뀜 없음, 닫기 시트 없음 |
| 6 | `open_replaces_new_starter_window` | UI | 손대지 않은 새 창을 연 파일 창으로 바꿈 |
| 7 | `add_track_in_new_project_gets_track_3_on_channel_2` | UI | 이름 「트랙 3」, 채널 2 |
| 8 | `new_window_is_not_a_recent_file` | UI | 최근 파일 목록 그대로 |
| 9 | `segment_marks_current_view` | UI | 선택 모양이 뷰를 따라감(`v` 뒤도) |
| 10 | `segment_click_switches_view` | UI | 피아노롤 → 배치 뷰 → 피아노롤 |
| 11 | `segment_click_on_current_view_keeps_view` | UI | 같은 뷰 버튼은 그대로 |
| 12 | `segment_click_keeps_keys_on_main_view` | UI | 누른 뒤 `v`가 주 뷰에 감 |
| 13 | `segment_click_outside_normal_matches_menu` | UI | Step에서 누르면 메뉴 `view::Toggle`과 같은 결과 |

앱 시작 첫 창과 시트용 빈 창은 `lib::run`·`autosave`·`files`의 호출을 `open_new_project_window`로 바꾸는 것으로 덮는다. 복구 시트용 빈 창은 시험 #14 `recovery_without_window_opens_starter_window`(autosave)로 본다.

## 불변식

- 기본 트랙은 `Track::new`로 만들어 트랙 id가 유일하다. `Document::new`가 검사한다.
- 기본값 창은 편집 이력을 만들지 않는다(문서 생성 때 이미 있는 트랙).

## 범위 밖

- 창 간·앱 간 클립보드(S4-T5b).
- 세그먼트 버튼의 키보드 포커스 이동(키는 `v`가 있다).
- 기본 트랙의 GM 프로그램(드럼은 채널 10이 정한다).

## 리스크·결정 요청

- `New`·첫 창이 빈 프로젝트라고 기대하던 기존 시험이 있으면 기대값을 바꾼다(커밋 본문에 이유). 바꾸는 시험은 보고서에 모두 적는다.
- 결정 요청 없음(결정 문서는 에이전트 해석).
