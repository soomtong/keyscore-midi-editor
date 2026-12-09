# Task 계획: S4-T1a 배치 뷰 Element

- 브랜치: `s4/t1a-arrangement-element`
- 관련 REQ: 5.10, 5.11, 7.4(MS-5, MS-7), UI-3, UI-4, A13
- 선행 Task: S3(출구 서명 2026-11-04)
- 관련 스파이크: `docs/spikes/sp2-element-instancing.md`(분기 A: `paint_layer` 하나 안에서 `paint_quad`)
- 결정: `docs/decisions/2026-12-09-s4-t1-arrangement-view.md`(에이전트 해석, 나눔 포함)

## 끝의 정의 (내 말로)

배치 뷰 자리표시자(「배치 뷰」 글)가 실제 격자로 바뀐다. 트랙마다 한 줄, 가로는 시간이다. 마디선(넓으면 박 선), 클립 블록(클립 색 또는 트랙 색, 이름, 첫 소절 가사 흐리게), 커서(트랙 줄 강조 + 틱 막대 + 커서 클립 테두리), 선택된 클립, 재생 헤드를 `paint_layer` 하나 안에서 그린다. 줌·스크롤(키·휠·핀치)은 배치 뷰 자기 뷰포트를 바꾸고, 커서가 움직이면 뷰포트가 따라간다. `h`/`l` 클립 경계, `j`/`k` 트랙, `Ctrl+h/l` 마디, `Ctrl+j/k` 끝 트랙으로 커서가 움직인다. `Cmd+A`는 클립 전부를 고르고 `Esc`는 선택만 지운다. `v`·`Enter`·`Esc`의 전이는 UI 시험이 고정한다. 장면 계산 벤치(트랙 64 × 클립 200)를 기준값에 더한다.

단계 파일과 다른 점

- 이월 줄 가운데 마크 메뉴·`PlayFromCursor`·Step 격자 표시는 S4-T1b로 뗀다(결정 1절). 배치 뷰 Step 모드는 이 Task에서는 지금의 글 표시 그대로다.
- `Esc 복귀`는 A13 결정(뷰를 바꾸지 않음)을 따른다(결정 3절).
- 「커서」에 기본 이동(수식키 없음·`Ctrl` 행)을 넣는다. 커서가 움직이지 않으면 격자 위 커서·`Enter`를 시험할 수 없다. `Shift`·`Alt` 행과 클립 조작은 S4-T2.
- `select::All`(S3-T2 이월)은 선택 모양을 시험하는 첫 경로라 여기서 한다.

## 공개 인터페이스 초안

~~~rust
// crates/keyscore-app/src/arrangement/mod.rs
pub const DEFAULT_PX_PER_TICK: f64 = 0.025;
pub const DEFAULT_ROW_HEIGHT: f32 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport { pub first_tick: f64, pub px_per_tick: f64, pub width: f32,
                      pub first_row: f32, pub row_height: f32, pub height: f32 }
impl Viewport {
    pub fn x_of(&self, tick: f64) -> f32;
    pub fn y_of(&self, row: f32) -> f32;
    pub fn last_tick(&self) -> f64;
    pub fn rows_visible(&self) -> f32;
    /// (트랙 줄, 틱). 줄이 `rows` 이상이거나 뷰포트 밖이면 None.
    pub fn cell_at(&self, x: f32, y: f32, rows: usize) -> Option<(usize, Tick)>;
}

/// 배치 뷰의 클립 선택: (트랙, 클립) 집합.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClipSelection { /* BTreeSet<(TrackId, ClipId)> */ }
impl ClipSelection {
    pub fn is_empty(&self) -> bool; pub fn len(&self) -> usize;
    pub fn contains(&self, track: TrackId, clip: ClipId) -> bool;
    /// 그 트랙의 선택된 클립(정렬). 장면이 줄마다 한 번 찾는다(벤치 때문에 더함).
    pub fn in_track(&self, track: TrackId) -> &[ClipId];
    pub fn iter(&self) -> impl Iterator<Item = (TrackId, ClipId)>;
    pub fn all(project: &Project) -> ClipSelection;
    pub fn clear(&mut self);
    /// 문서에 더 없는 클립을 뺀다. 바뀌었으면 참.
    pub fn retain_existing(&mut self, project: &Project) -> bool;
}

/// 커서 이동(결정 2절).
pub enum ArrangementMove { PrevBoundary, NextBoundary, PrevBar, NextBar }
/// 현재 트랙 클립 경계·마디로 옮긴 틱.
pub fn moved_tick(track: Option<&Track>, tick: Tick, delta: ArrangementMove, meter: &MeterMap) -> Tick;
/// 클릭 자리의 커서 틱(결정 5절 1).
pub fn click_tick(track: Option<&Track>, tick: Tick, meter: &MeterMap) -> Tick;
/// 첫 소절 가사(결정 4절 2).
pub fn first_bar_lyrics(clip: &Clip, meter: &MeterMap) -> String;

#[derive(Clone)] pub struct ArrangementState { /* Rc<RefCell<Inner>> */ }
impl ArrangementState {
    pub fn new() -> Self;
    pub fn viewport(&self) -> Viewport;
    pub fn selection(&self) -> ClipSelection;
    pub fn set_selection(&self, selection: ClipSelection);
    pub fn zoom(&self, factor: f64, cursor: (usize, Tick));
    pub fn zoom_reset(&self, cursor: (usize, Tick));
    pub fn zoom_at(&self, factor: f64, x: f32);
    /// 세로 한계는 마지막으로 그린 트랙 수(`set_size`가 적음).
    pub fn scroll_by(&self, dx: f32, dy: f32);
    pub fn ensure_visible(&self, cursor: (usize, Tick));
    pub fn center(&self, cursor: (usize, Tick));
    pub fn painted_clips(&self) -> usize;          // 시험용
    pub fn painted_labels(&self) -> Vec<String>;   // 시험용: 그린 글
    pub fn scene(&self) -> scene::Scene;           // 시험용
}

// crates/keyscore-app/src/arrangement/scene.rs
pub use crate::pianoroll::scene::{Rect, LineKind, GridLine};
pub struct ClipRect { pub rect: Rect, pub row: usize, pub track: TrackId, pub clip: ClipId,
                      pub color: TrackColor, pub selected: bool, pub current: bool }
pub struct LabelSlot { pub rect: Rect, pub row: usize, pub clip: ClipId, pub lyric_line: bool }
pub struct Scene { pub rows: Vec<(usize, Rect)>, pub cursor_row: Option<Rect>, pub lines: Vec<GridLine>,
                   pub clips: Vec<ClipRect>, pub labels: Vec<LabelSlot>,
                   pub cursor: Option<Rect>, pub playhead: Option<f32> }
pub struct SceneInput<'a> { pub tracks: &'a [Track], pub meter: &'a MeterMap,
                            pub cursor: Option<(usize, Tick)>, pub selection: &'a ClipSelection,
                            pub playhead: Option<Tick>, pub viewport: Viewport }
pub fn build(input: &SceneInput<'_>, out: &mut Scene);

// crates/keyscore-app/src/arrangement/element.rs
pub struct ArrangementElement { /* state, document, cursor, playhead, palette, on_press, on_view_change */ }

// ProjectWindow
pub fn arrangement(&self) -> &ArrangementState;
pub fn arrangement_cursor(&self, cx: &App) -> Option<(usize, Tick)>;
pub fn clip_selection(&self) -> ClipSelection;
~~~

## 테스트 목록

| # | 테스트 이름 | 종류 | 검사하는 것 |
| --- | --- | --- | --- |
| 1 | `scene_rows_follow_tracks_and_viewport` | 단위 | 보이는 트랙 줄만, y = (줄 − 첫 줄) × 높이 |
| 2 | `scene_clip_rects_match_ticks_and_rows` | 단위 | 클립 사각형 x·w·y, 뷰포트 밖 클립 제외, 일부만 보이는 클립 포함 |
| 3 | `scene_clip_color_falls_back_to_track_color` | 단위 | 클립 색 없으면 트랙 색 |
| 4 | `scene_marks_selected_and_current_clip` | 단위 | 선택 표시, 커서가 든 클립만 `current` |
| 5 | `scene_bar_lines_and_beats_when_wide` | 단위 | 마디선, 박이 8 px 넘을 때만 박 선, 박자표 바뀜 |
| 6 | `scene_cursor_and_playhead_positions` | 단위 | 커서 막대·트랙 줄, 재생 헤드, 밖이면 None |
| 7 | `scene_labels_only_for_wide_clips` | 단위 | 24 px 미만 블록은 글 없음, 줄 높이에 따른 가사 줄 |
| 8 | `scene_degenerate_viewport_is_empty` | 단위 | 크기 0이면 빈 장면 |
| 9 | `first_bar_lyrics_joins_first_bar_only` | 단위 | 첫 마디선까지, 클립 중간 시작, 64자 자르기, 숨김 꼬리 제외 |
| 10 | `moved_tick_steps_over_clip_boundaries` | 단위 | 시작·끝 경계, 끝에서 멈춤, 트랙 없음 |
| 11 | `click_tick_snaps_to_bar_within_clip` | 단위 | 마디 시작, 클립 시작으로 올림 |
| 12 | `clip_selection_all_and_retain_existing` | 단위 | 모든 클립, 지운 클립 빠짐 |
| 13 | `viewport_cell_at_maps_rows_and_ticks` | 단위 | 좌표 → (줄, 틱), 밖이면 None |
| 14 | `arrangement_v_enter_esc_transitions` | UI | `v` 왕복, `Enter` 진입, 배치 뷰 `Esc`는 뷰 유지·선택만 해제(게이트) |
| 15 | `arrangement_paints_clips_with_names_and_lyrics` | UI | 실제 창이 그린 블록 수·글 |
| 16 | `arrangement_keys_move_cursor_and_follow` | UI | `h l j k ctrl-h ctrl-l ctrl-j ctrl-k`·`tab`, 뷰포트 따라감 |
| 17 | `arrangement_zoom_keys_do_not_touch_piano_roll` | UI | 배치 뷰 줌은 배치 뷰만, 피아노롤 줌은 피아노롤만(이월 S3-T1 제안 7) |
| 18 | `arrangement_select_all_and_escape` | UI | `Cmd+A` 전부, `Esc` 해제, 컨텍스트 `Selection`, 뷰 전환이 선택을 비움, undo로 사라진 클립 빠짐 |
| 19 | `arrangement_wheel_scrolls_and_pinch_zooms` | UI | 휠 세로 = 트랙 줄, `Shift+휠` 가로, `Cmd+휠` 줌 |
| 20 | `arrangement_click_moves_cursor` | UI | 클릭 → 현재 트랙·마디 시작 |
| 21 | `arrangement_playhead_follows_transport` | UI | 재생 중 재생 헤드 그림 |
| 22 | `arrangement/scene_64x200` | 벤치 | 트랙 64 × 클립 200 장면 계산(게이트) |

## 불변식

- 모델은 건드리지 않는다. 배치 뷰는 읽기만 한다(클립 조작은 S4-T2). 문서 변경 경로가 없으므로 모델 불변식을 깰 새 공개 API가 없다.
- 장면 계산은 할당을 프레임마다 버퍼 재사용으로 줄인다(`Scene` 재사용).
- 선택은 문서에 있는 클립만 담는다(문서 관찰자가 `retain_existing`).
- 모드 FSM의 선택 유무 = 지금 뷰의 선택(피아노롤 노트 또는 배치 뷰 클립)이 있는가.

## 범위 밖

- 클립 조작 키(`Shift`·`Alt` 행, `x`, `Cmd+X/C/V/D`, `r`, `/`, `Cmd+J`), vim 오퍼레이터·카운트의 클립 적용: S4-T2.
- 트랙 추가·삭제·`Tab` 규칙 손질: S4-T3.
- 러버밴드·드래그·더블클릭: S4-T4.
- 우클릭 마크 메뉴, `PlayFromCursor`, Step 격자 표시: S4-T1b.
- 배치 뷰의 트랙 머리(이름 칸). 왼쪽 트랙 목록 패널이 이미 있다.

## 리스크·결정 요청

- 결정 `2026-12-09-s4-t1-arrangement-view.md`는 에이전트 해석이다. REQ와 어긋나는 것은 없다.
- 글 그리기(`shape_line`)를 `paint_layer` 안에서 한다. 보이는 블록이 많을 때 비용은 24 px 하한으로 줄인다. 벤치는 장면 계산만 잰다(S3-T1과 같은 기준).
