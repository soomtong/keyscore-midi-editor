# Task 계획: S4-T2b 배치 계획 함수

- 브랜치: `s4/t2b-arrange-planners`
- 관련 REQ: 5.10(배치 뷰 키 표와 목록), 7.5(`Cmd+V` 「클립은 겹치면 뒤로 밀기」, `Cmd+D`), SEQ-2
- 선행 Task: S4-T2a(병합 3626512)
- 관련 결정: `docs/decisions/2026-12-11-s4-t2-clip-operations.md` 4절(사람 승인), `2026-10-26-duplicate-offset-grid.md` B
- 관련 스파이크: 없음

## 끝의 정의 (내 말로)

core에 순수 모듈 `keyscore_core::arrange`가 있어, 배치 뷰 키 하나가 낼 편집 묶음(`Vec<Edit>`)을 프로젝트와 대상 클립만으로 계획한다. 앱(S4-T2c)은 대상을 고르고 결과를 한 undo 단위로 적용하기만 한다. 계획 함수는 실패를 이유가 담긴 `ArrangeError`로 돌려주며, 성공한 계획은 그대로 적용하면 반드시 성공한다(속성 시험).

1. 마디선: 틱 뒤의 첫 마디 시작, 앞의 마지막 마디 시작(박자표 맵 기준).
2. 밀기(`Alt+h/l`): 대상 가운데 가장 이른 시작을 기준으로, 그 다음(앞) 마디선까지의 차이를 모든 대상에 똑같이 더한다(상대 위치 유지, 결정 4절 1·2. 마디 중간에서 시작하면 먼저 마디선으로 붙는다). 대상끼리 지나가며 겹치지 않게 편집 순서를 정한다. 대상 밖 클립과 겹치거나 0 앞이면 전체 거부.
3. 트랙 옮기기(`Alt+j/k`): 대상마다 바로 아래(위) 트랙의 같은 시작으로 `MoveClipToTrack`. 맨 아래(위)를 넘거나 겹치면 전체 거부. 채널·포트가 달라지는 (출발, 도착) 트랙 쌍을 함께 돌려준다(경고용, 결정 4절 3).
4. 끝 트림(`Alt+Shift+h/l`): 대상마다 끝을 다음(앞) 마디선으로. 줄여서 시작 이하가 되면 전체 거부(「한 마디보다 짧아짐」).
5. 시작 트림(`Alt+Ctrl+h/l`): 대상마다 시작을 앞(다음) 마디선으로. 끝 이상이 되거나 0 앞이면 전체 거부.
6. 지우기: 대상마다 `RemoveClip`.
7. 분할(`/`): 트랙에서 틱을 품은 클립을 그 틱에서. 클립 경계·밖이면 거부(결정 4절 6).
8. 합치기(`Cmd+J`): 대상이 둘 이상이면 트랙마다 「바로 이웃한 대상 클립」의 연속 구간을 하나로(사이에 대상 밖 클립이 있으면 끊음). 대상이 하나 이하면 그 클립(커서 클립)과 다음 클립. 합칠 것이 없으면 거부(결정 4절 7).
9. 놓기(붙여넣기·복제의 공통, 결정 4절 4): 놓을 클립들(트랙, 절대 시작이 정해진 사본)을 받아, 기준 자리(가장 이른 시작)가 어느 목적지 트랙에서 클립 한가운데이면 그 클립 끝으로 옮기고(다시 걸리지 않을 때까지) 모두를 같은 양만큼 민다. 그다음 트랙마다 놓을 클립의 가장 늦은 끝이 기준 자리 뒤 첫 기존 클립의 시작을 넘으면 그 트랙의 기준 자리 뒤 기존 클립 전부를 넘는 만큼 민다. 놓인 자리(트랙, 시작)를 돌려준다.
10. 복제 간격(결정 B, 배치 뷰의 한 스텝 = 한 마디): 대상 범위(가장 이른 시작 ~ 가장 늦은 끝)의 폭이 그 시작이 든 마디 길이 이상이면 마디 길이의 배수로 올리고, 짧으면 폭 그대로. 복제(`Cmd+D`)·반복(`r`)은 대상 사본을 그만큼 뒤에 놓기(9)로 계획한다.

단계 파일과 다른 점: 단계 파일 S4-T2의 키·UI 시험은 S4-T2c(이 Task는 core만). T2a 리뷰 1 제안 4(proptest에 노트 편집·묶음 섞기)는 이 Task의 무작위 수열 속성 시험에 넣는다.

## 공개 인터페이스 초안

~~~rust
pub mod arrange {
    pub type ClipRef = (TrackId, ClipId);

    #[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
    pub enum ArrangeError {
        #[error(transparent)] Model(#[from] ModelError),
        #[error("대상 클립이 없다")] NoClips,
        #[error("곡 처음 앞으로는 옮길 수 없다")] BeforeStart,
        #[error("그쪽에 트랙이 없다")] NoTrack,
        #[error("클립이 한 마디보다 짧아진다")] TooShort,
        #[error("커서가 클립 안쪽(시작·끝이 아닌 곳)에 있어야 한다")] NotInsideClip,
        #[error("합칠 이웃 클립이 없다")] NothingToJoin,
    }

    pub fn next_bar_line(meter: &MeterMap, tick: Tick) -> Option<Tick>;
    pub fn prev_bar_line(meter: &MeterMap, tick: Tick) -> Option<Tick>;
    pub fn plan_nudge(project: &Project, targets: &[ClipRef], later: bool) -> Result<Vec<Edit>, ArrangeError>;
    pub struct TrackChange { pub from: TrackId, pub to: TrackId }
    pub fn plan_move_track(project: &Project, targets: &[ClipRef], down: bool)
        -> Result<(Vec<Edit>, Vec<TrackChange>), ArrangeError>;
    pub fn plan_trim_end(project: &Project, targets: &[ClipRef], longer: bool) -> Result<Vec<Edit>, ArrangeError>;
    pub fn plan_trim_start(project: &Project, targets: &[ClipRef], earlier: bool) -> Result<Vec<Edit>, ArrangeError>;
    pub fn plan_delete(project: &Project, targets: &[ClipRef]) -> Result<Vec<Edit>, ArrangeError>;
    pub fn plan_split(project: &Project, track: TrackId, at: Tick) -> Result<Vec<Edit>, ArrangeError>;
    pub fn plan_join(project: &Project, targets: &[ClipRef]) -> Result<Vec<Edit>, ArrangeError>;
    pub struct Placement { pub track: TrackId, pub start: Tick }
    pub fn plan_place(project: &Project, items: Vec<(TrackId, Clip)>)
        -> Result<(Vec<Edit>, Vec<Placement>), ArrangeError>;
    pub fn duplicate_offset(meter: &MeterMap, start: Tick, end: u64) -> u64;
    pub fn plan_duplicate(project: &Project, targets: &[ClipRef])
        -> Result<(Vec<Edit>, Vec<Placement>), ArrangeError>;
}
~~~

## 테스트 목록

| # | 테스트 이름 | 종류 | 검사하는 것 |
| --- | --- | --- | --- |
| 1 | `bar_lines_follow_meter_changes_and_tick_edges` | 단위 | 마디선 위·가운데, 박자표 변화, 0과 u64 끝에서 `None` |
| 2 | `nudge_moves_all_targets_by_the_anchor_bar_delta` | 단위 | 기준 클립의 마디선 차이가 모두에 같게, 마디 중간 시작은 먼저 붙음, 서로 지나가는 대상 순서 |
| 3 | `nudge_rejects_overlap_with_others_and_before_zero` | 단위 | 대상 밖 겹침·0 앞·없는 클립 거부 |
| 4 | `move_track_moves_each_target_and_reports_channel_changes` | 단위 | 위·아래, 여러 트랙 대상의 순서, 채널·포트 다른 쌍만 보고, 끝 트랙·겹침 거부 |
| 5 | `trim_end_and_start_by_bar_lines_and_reject_too_short` | 단위 | 네 방향, 숨긴 노트가 실제로 생김, 짧아짐·0 앞 거부 |
| 6 | `split_at_cursor_inside_clip_only` | 단위 | 안쪽만, 경계·밖 거부 |
| 7 | `join_runs_of_adjacent_targets_per_track_or_cursor_and_next` | 단위 | 연속 구간 묶기, 대상 밖 클립에서 끊김, 하나면 다음과, 없으면 거부 |
| 8 | `place_moves_anchor_out_of_straddled_clip_and_ripples_later_clips` | 단위 | 기준 자리 옮기기(여러 트랙 연쇄), 뒤 클립 간격 유지하며 밀기, 안 겹치면 안 밂 |
| 9 | `duplicate_offset_rounds_to_bars_only_when_span_reaches_a_bar` | 단위 | B 규칙(마디 이상 → 배수, 짧으면 그대로), 박자표 변화 |
| 10 | `duplicate_places_copies_after_selection_with_hidden_notes` | 단위 | 사본이 숨긴 노트까지, 겹치면 밀기 |
| 11 | `arrange_plans_apply_cleanly_and_keep_invariants` | 속성 | 임의 프로젝트·대상에서 각 계획이 Ok면 적용도 Ok, 겹침 없음, 밀기는 같은 차이, 트림·분할·합치기는 숨긴 노트 포함 절대 내용 보존(합치기는 안쪽 숨긴 노트 제외) |
| 12 | `place_keeps_existing_order_and_places_every_item` | 속성 | 놓기 뒤 모든 항목이 돌려준 자리에, 기존 클립은 하나도 잃지 않고 순서·간격 유지, 기준 자리 앞 클립 불변 |
| 13 | `duplicate_offset_properties` | 속성 | offset ≥ 폭, 폭 ≥ 마디면 마디 배수, 아니면 = 폭 |
| 14 | `arrange_random_sequence_with_note_edits_undo_all_restores` | 속성 | 계획 함수와 노트 편집(`ReplaceNotes`·`RemoveNote`·`ReplaceNote`), 여러 편집 묶음을 섞은 수열의 전체 undo = 처음(T2a 리뷰 제안 4) |

## 불변식

- 계획 함수는 프로젝트를 바꾸지 않는다(`&Project`). 돌려준 편집 묶음은 그 프로젝트에 적용하면 성공한다(속성 11).
- 편집은 모두 공개 `Edit`이라 모델 불변식은 S4-T2a의 타입이 지킨다.
- 대상 목록의 중복은 `Model(DuplicateClipId)`, 없는 클립은 `Model(UnknownClip)`로 거부한다(조용히 건너뛰지 않음). (리뷰 1 제안 6으로 고침)

## 범위 밖

- 키·처리기·선택 앵커·클립 클립보드·상태줄 문구·채널 경고 표시(S4-T2c), 피아노롤 `duplicate_offset` B(S4-T2c, 앱 함수), vim(S4-T2d), 마우스(S4-T4).

## 리스크·결정 요청

- 밀기의 「같은 양」과 「마디 단위」가 박자표가 바뀌는 곳에서 어긋날 수 있다(기준 클립은 마디선에 맞지만 다른 대상은 아닐 수 있음). 결정 4절 1(같은 양)을 우선한다.
- 놓기의 기준 자리 이동은 여러 트랙에 걸친 붙여넣기에서 한 트랙의 클립 때문에 모든 트랙이 뒤로 간다. 결정 4절 4 그대로다.
