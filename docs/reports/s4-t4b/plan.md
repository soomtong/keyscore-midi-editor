# Task 계획: S4-T4b 배치 뷰 클립 드래그 이동·조절

- 브랜치: `s4/t4b-clip-mouse-drag`
- 관련 REQ: 7.4(「배치 뷰 (클립)」 열: 드래그 이동, 끝 트림, `Alt` 복제), MS-1(고스트), MS-2(선택 전부 같은 양), MS-3(클립 스냅은 마디), MS-6(끝 영역), 5.10·7.5(겹치면 뒤로 밀기)
- 선행 Task: S4-T4a(배치 뷰 마우스 선택), S4-T2b·c(클립 계획 함수·키), S3-T6b(피아노롤 드래그)
- 관련 결정: `docs/decisions/2026-12-15-s4-t4-clip-mouse.md` 5절
- 관련 스파이크: 없음

## 끝의 정의 (내 말로)

Normal 모드 배치 뷰에서 선택된 클립을 마우스로 끌어 옮기고 길이를 조절한다. 결정 5절 그대로다.

1. 클립 블록의 끝 영역(`min(6 px, 폭/3)`)을 잡으면 끝(왼쪽은 시작) 조절, 그 밖은 본체 이동이다. 잡은 클립이 선택에 있으면 문턱(3 px)을 넘을 때의 선택 전부가 대상이다.
2. 본체: 시간은 잡은 클립 시작을 가장 가까운 마디선으로 스냅(`Cmd`는 스냅 없음), 트랙은 행 차. 0 앞·트랙 범위 밖으로 가지 않게 자른다. `Shift`는 한 축. 놓으면 대상을 뺀 트랙에서 붙여넣기 밀기 규칙으로 놓고(겹치는 대상 밖 클립을 뒤로 민다), 옮긴 클립은 id·숨긴 노트를 유지한다.
3. 끝 조절: 잡은 클립의 새 끝(시작)을 스냅한 차이를 대상 전부에 더한다. 1틱 미만이 되는 대상은 그대로, 대상 밖 클립과 겹치면 전체 거부.
4. `Alt`를 쥐고 놓으면(본체만) 원래 클립을 두고 사본을 놓는다(붙여넣기와 같은 규칙).
5. 끄는 동안 고스트(점선 블록)는 놓을 때 적용할 계획의 결과다(옮긴·복제한·조절한 클립과 밀려나는 클립). 거부되면 대상 고스트를 거부 색으로, 그 상태로 놓으면 편집 없이 상태줄에 이유.
6. 놓으면 undo 하나. 선택은 옮긴 클립(복제면 사본). 본체 이동이면 커서·현재 트랙이 잡은 클립을 따라간다. 출력이 다른 트랙으로 가면 `Alt+j/k`와 같은 경고.
7. `Esc`(`edit::CancelDrag`)·문서 변경·모드·뷰 전환은 취소. 누른 채 수식키만 바꿔도, 휠·줌으로 뷰가 바뀌어도 고스트를 다시 계산한다.

## 공개 인터페이스 초안

~~~rust
// keyscore-core: 여러 클립을 id 그대로 한 번에 옮긴다(원자적). 대상끼리·이웃과 자리가 엇갈려도 차례 문제가 없다.
pub struct ClipMove { pub from: TrackId, pub id: ClipId, pub to: TrackId, pub start: Tick }
Edit::MoveClips { moves: Vec<ClipMove> } // 역은 반대 방향의 MoveClips

// keyscore-core::arrange
pub struct DragPlan { pub edits: Vec<Edit>, pub moved: Vec<ClipRef>, pub changes: Vec<TrackChange> }
/// 본체 이동(결정 5절 7). 대상 시작 + dt, 트랙 순서 + dtrack, 대상 뺀 트랙에서 밀기.
pub fn plan_drag_move(project, targets, dt: i64, dtrack: i64) -> Result<DragPlan, ArrangeError>;
/// `Alt` 복제(5절 9): plan_place로 사본을 놓는다.
pub fn plan_drag_copy(project, targets, dt: i64, dtrack: i64) -> Result<(Vec<Edit>, Vec<Placement>, Vec<TrackChange>), ArrangeError>;
/// 끝(시작) 조절(5절 8): 같은 양, 1틱 미만이 되는 대상은 그대로.
pub fn plan_drag_trim(project, targets, delta: i64, start_side: bool) -> Result<Vec<Edit>, ArrangeError>;

// keyscore-app::arrangement::mouse (순수)
pub fn nearest_bar_line(meter: &MeterMap, tick: Tick) -> Tick;
pub struct ClipDragInput<'a> { meter, grip, grabbed: (start, end), earliest: u64, rows: (min, max, count), ticks: f64, rows_delta: i64, snap: bool, axis: Option<Axis> }
pub struct ClipShift { pub time: i64, pub tracks: i64 }
pub fn clip_drag_shift(input: &ClipDragInput) -> ClipShift;
/// 계획 편집에서 고스트 블록(트랙 행, 시작, 길이)을 뽑는다.
pub fn ghost_blocks(project: &Project, edits: &[Edit]) -> Vec<GhostBlock>;
~~~

## 테스트 목록

| # | 테스트 이름 | 종류 | 검사하는 것 |
| --- | --- | --- | --- |
| 1 | `move_clips_*` (core edit) | 단위 | 엇갈린 자리 바꾸기·트랙 건너기·실패 시 상태 불변·역편집 왕복 |
| 2 | `move_clips_round_trip` | 속성 | 임의 이동 묶음 적용 후 undo가 원래 프로젝트 |
| 3 | `plan_drag_move_*` | 단위 | 같은 트랙 이동, 트랙 건너기, 대상끼리 엇갈림, 한가운데 기준 밀기, 뒤 클립 밀기(간격 유지), id·숨긴 노트 유지, 0 앞·트랙 밖 오류, 출력 경고 쌍 |
| 4 | `plan_drag_move_result_applies` | 속성 | Ok면 적용이 성공하고 겹침 없음, 대상 상대 위치 유지 |
| 5 | `plan_drag_copy_*` | 단위 | 원래 클립 유지, 원래 클립도 대상 밖으로 밀기 |
| 6 | `plan_drag_trim_*` | 단위 | 같은 양, 1틱 미만 대상 그대로, 겹치면 거부, 줄였다 늘이면 숨긴 노트 복귀 |
| 7 | `nearest_bar_line_*` | 단위 | 가장 가까운 마디선, 같은 거리는 앞, 박자표 변경 |
| 8 | `clip_drag_shift_*` | 단위·속성 | 본체 스냅·자르기, `Shift` 한 축, 끝·시작 조절의 시작 이하 보정, 스냅 없음 |
| 9 | `drag_body_moves_selection_by_bars` | UI | 끌어 놓으면 마디 단위 이동, undo 하나 |
| 10 | `drag_body_to_other_track_follows_cursor` | UI | 트랙 옮김, 현재 트랙·커서 따라감, 선택 유지 |
| 11 | `drag_body_pushes_later_clips` | UI | 겹치면 뒤로 밀기 |
| 12 | `drag_right_edge_trims_all_by_same_amount` | UI | 끝 조절 같은 양 |
| 13 | `drag_left_edge_trims_start` | UI | 시작 조절 |
| 14 | `alt_drag_copies` | UI | 원래 유지, 사본 선택 |
| 15 | `cmd_drag_disables_snap` | UI | 스냅 없음 |
| 16 | `shift_drag_locks_axis` | UI | 한 축 |
| 17 | `drag_shows_ghost_and_escape_cancels` | UI | 고스트(밀려나는 클립 포함), `Esc` 뒤 놓아도 편집 없음 |
| 18 | `blocked_trim_shows_blocked_ghost_and_says_why` | UI | 거부 고스트, 상태줄 |
| 19 | `drag_unselected_after_cmd_toggle_does_nothing` | UI | `Cmd+클릭`으로 뺀 클립 끌기 |
| 20 | `modifier_change_during_drag_recomputes_ghost` | UI | `Alt` 누름만으로 고스트 바뀜 |
| 21 | `drag_to_other_channel_warns` | UI | 출력 경고 |

## 불변식

- 같은 트랙 클립 겹침 없음은 core가 지킨다. `Edit::MoveClips`는 적용 전에 모든 이동을 검사하고, 실패하면 프로젝트를 그대로 둔다(되돌림). 역편집은 같은 공개 변형이라 밖에서 만들어도 숨김 꼬리·원자성을 깨지 않는다(id 유지 이동일 뿐이다).
- 계획 함수는 `checked`로 사본에 적용해 본 것만 Ok를 돌려준다. 고스트와 놓을 때의 편집은 같은 함수의 결과다.
- 마우스 편집은 `.` 반복에 기억되지 않고 키 묶음과 묶이지 않는다(누름이 히스토리를 끊는다).

## 범위 밖

- 끄는 동안 뷰 가장자리 자동 스크롤(피아노롤에도 없다).
- 클립 끌기 미리듣기(결정 5절 13).
- 트랙 목록 쪽 드래그(트랙 순서 바꾸기)는 S4 범위가 아니다.

## 리스크·결정 요청

- core에 공개 편집 `Edit::MoveClips`를 더한다. 결정 5절 7 「옮긴 클립은 같은 클립(id·숨긴 노트 유지)」과 밀기를 함께 하려면 대상과 이웃이 엇갈리는 자리 바꾸기가 필요하고, 기존 `MoveClip`·`MoveClipToTrack`의 차례로는 중간 상태가 겹칠 수 있다. REQ 의미는 바꾸지 않는다.
- 벤치: 장면 빌드는 고스트 사각형만 는다. 계획은 Δ가 바뀔 때만 다시 세운다(피아노롤과 같다).
