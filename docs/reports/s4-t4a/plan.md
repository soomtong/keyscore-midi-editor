# Task 계획: S4-T4a 배치 뷰 마우스 선택

- 브랜치: `s4/t4a-clip-mouse-select`
- 관련 REQ: 7.4(선택 표의 「배치 뷰 (클립)」 열, MS-1 러버밴드 미리보기, MS-5, MS-7), 5.10(「마우스로 클립을 러버밴드로 골라」), UI-9
- 선행 Task: S4-T1(배치 뷰 Element, 휠·핀치), S4-T2c(클립 선택·`Shift+이동`), S4-T2d(배치 뷰 비주얼), S3-T6a(피아노롤 마우스 선택)
- 관련 결정: `docs/decisions/2026-12-15-s4-t4-clip-mouse.md`(이 Task는 1–3절)
- 관련 스파이크: 없음

## 끝의 정의 (내 말로)

Normal 모드 배치 뷰에서 마우스로 클립을 고른다. 결정 2–3절 그대로다.

1. 클릭은 그 클립 하나, 이미 선택된 클립 클릭은 뗄 때 하나로 줄임, 빈 곳 클릭은 선택 해제.
2. `Cmd+클릭`은 넣기·빼기, `Shift+클릭`은 같은 트랙의 시간 범위 확장(기준은 마지막으로 클릭한 클립).
3. 빈 곳(트랙 아래 빈 자리 포함)에서 끌면 러버밴드: 트랙 × 시간 직사각형과 겹치는 클립 전부, `Cmd+드래그`는 더하기. 끄는 동안 선택이 실시간으로 바뀌고 직사각형을 그린다. 누른 점은 내용 위치라 누른 채 스크롤·줌해도 따라간다. `Esc`(`edit::CancelDrag`)는 누르기 전 선택으로 되돌린다. 문서가 바뀌거나 모드·뷰가 바뀌면 조작을 버린다.
4. 더블클릭: 클립 위는 그 클립을 고르고 `clip::Open`(피아노롤로), 빈 곳은 누른 틱이 든 마디(이웃이 걸치면 빈 구간으로 줄임)에 빈 클립을 만든다(undo 하나, 새 클립 선택).
5. 휠·`Cmd+휠`·핀치(S4-T1에 있음)를 시험으로 고정한다.
6. Step 등 다른 모드의 누름은 지금처럼 커서만 옮긴다.

드래그 이동·조절(본체·끝·`Alt` 복제)은 S4-T4b다. 이 Task에서 선택된 클립을 끌면 러버밴드가 아니라 아무 일도 없다(뗄 때 줄이지 않는다).

## 공개 인터페이스 초안

~~~rust
// crates/keyscore-app/src/arrangement/mouse.rs — GPUI와 무관한 순수 계산
pub use crate::pianoroll::mouse::{DRAG_THRESHOLD, past_threshold};
/// 내용 위의 한 점: 절대 틱(소수)과 트랙 행(소수).
pub struct Anchor { pub tick: f64, pub row: f32 }
/// 뷰 기준 점의 내용 위치. 점은 뷰포트 안으로, 행은 `[0, rows)` 안으로 자른다.
pub fn anchor_at(viewport: &Viewport, at: (f32, f32), rows: usize) -> Anchor;
/// 러버밴드 범위: 트랙 행 `top..=bottom`, 틱 `[lo, hi)`.
pub struct Band { pub top: usize, pub bottom: usize, pub lo: Tick, pub hi: Tick }
pub fn band_between(a: Anchor, b: Anchor, rows: usize) -> Option<Band>;
/// 러버밴드 안의 클립(= `ClipSelection::rubber_band`).
pub fn band_selection(project: &Project, band: Band) -> ClipSelection;
/// `tick`을 품은 클립.
pub fn clip_at(track: &Track, tick: Tick) -> Option<ClipId>;
/// `Shift+클릭`: 트랙에서 `[from, to)`에 걸치는 클립.
pub fn clips_in_range(track: &Track, from: u64, to: u64) -> Vec<ClipId>;
/// 더블클릭 빈 곳: 누른 틱이 든 마디에서 누른 틱을 품은 빈 구간 (시작, 길이). 누른 틱이 클립 안이면 `None`.
pub fn new_clip_span(meter: &MeterMap, track: &Track, tick: Tick) -> Option<(Tick, u64)>;

// crates/keyscore-app/src/arrangement/element.rs
impl ArrangementElement {
    pub fn on_drag(self, handler: impl Fn((f32, f32), Modifiers, &mut Window, &mut App) + 'static) -> Self;
    pub fn on_release(self, handler: impl Fn((f32, f32), Modifiers, &mut Window, &mut App) + 'static) -> Self;
}
// scene::Scene에 `band: Option<Rect>`(러버밴드 직사각형)

// crates/keyscore-app/src/arrangement_mouse.rs — 창 처리기(누름·끌기·뗌·뷰 변경·취소)
~~~

## 테스트 목록

순수 계산은 `tests/arrangement_mouse_pure.rs`, 창은 `tests/arrangement_mouse_select.rs`(헤드리스 창에 마우스 사건).

| # | 테스트 이름 | 종류 | 검사하는 것 |
| --- | --- | --- | --- |
| 1 | `anchor_at_clamps_to_viewport_and_track_rows` | 단위 | 뷰포트 밖·트랙 아래 점의 자르기 |
| 2 | `band_between_covers_rows_and_widens_zero_width` | 단위 | 행 양끝 포함, 틱 내림·올림, 폭 0은 한 틱, 트랙 0개면 `None` |
| 3 | `band_selection_takes_every_overlapping_clip_across_tracks` | 단위 | 여러 트랙·여러 클립, 걸침 기준 |
| 4 | `clips_in_range_and_clip_at` | 단위 | 반열린 구간 경계 |
| 5 | `new_clip_span_is_the_bar_or_the_free_gap_in_it` | 단위 | 빈 마디 = 마디 전체, 이웃이 걸치면 빈 구간, 클립 안이면 `None`, 박자표 바뀐 마디 |
| 6 | `band_rect_and_selection_are_independent_of_gpui` | 속성(proptest) | 임의 두 점: 고른 클립은 모두 직사각형과 겹치고, 겹치는 클립은 모두 골라짐 |
| 7 | `click_selects_only_that_clip_and_moves_cursor` | UI | 클릭 → 그 클립 하나, 현재 트랙·커서 틱이 누른 칸 |
| 8 | `click_on_selected_clip_collapses_on_release` | UI | 둘 선택 뒤 하나를 누르면 그대로, 떼면 하나 |
| 9 | `click_on_empty_clears_selection` | UI | 빈 곳·트랙 아래 클릭은 선택 해제 |
| 10 | `cmd_click_toggles_across_tracks` | UI | 다른 트랙 클립을 더하고 다시 누르면 뺌, 빈 곳 `Cmd+클릭`은 그대로 |
| 11 | `shift_click_extends_on_the_same_track` | UI | 마지막 클릭 기준 시간 범위, 다른 트랙 선택 유지, 좁히지 않음, 기준 없으면 보통 클릭 |
| 12 | `rubber_band_selects_tracks_by_time_live_and_draws_rect` | UI | 끄는 동안 선택·직사각형, 뗀 뒤 FSM 선택 |
| 13 | `cmd_rubber_band_adds_to_selection` | UI | 누를 때 선택에 더함 |
| 14 | `rubber_band_from_below_tracks` | UI | 트랙 아래에서 시작한 밴드, 커서·현재 트랙 그대로 |
| 15 | `escape_cancels_rubber_band_and_restores_selection` | UI | `Esc` 뒤 원래 선택, 뗌은 아무 일 없음, 수식키 쥔 `Esc`도 |
| 16 | `rubber_band_follows_scroll_and_zoom` | UI | 누른 채 휠·`Cmd+휠` 뒤 선택 다시 계산, 뗀 선택 = 그린 직사각형 |
| 17 | `document_change_or_view_switch_cancels_band` | UI | 누른 채 `cmd-z`·`v` 뒤 끌기·뗌 무시 |
| 18 | `double_click_clip_opens_it_in_piano_roll` | UI | 피아노롤, 그 클립 선택, 커서가 누른 칸 |
| 19 | `double_click_empty_creates_bar_clip_with_one_undo` | UI | 마디 클립, 선택, 이웃 걸침이면 빈 구간, `cmd-z` 한 번에 없어짐 |
| 20 | `mouse_selection_drives_clip_keys` | UI | 러버밴드 뒤 `alt-l`·`x`가 고른 클립 전부에 작용, 선택 뒤 `shift-l`은 새 기준 |
| 21 | `step_mode_press_only_moves_cursor` | UI | Step 모드 클릭·끌기는 선택을 바꾸지 않음 |
| 22 | `vim_visual_ends_on_press` | UI | vim `v` 비주얼 중 누르면 비주얼 끝, 마우스 선택 |
| 23 | `wheel_pinch_and_cmd_wheel_zoom_keep_pointer_tick` | UI | S4-T1 동작 고정 |

## 불변식

- 선택은 존재하는 클립만 가리킨다(`retain_existing`, 기존).
- 마우스 선택은 문서를 바꾸지 않는다(더블클릭 생성만 편집 하나).
- 오퍼레이터 대기와 선택은 함께 있지 않다(기존 `sync_selection_mode`).
- 진행 중 조작은 Normal 배치 뷰에서만 산다. 모드·뷰 전환, 문서 변경, `Esc`, 새 누름이 버린다.

## 범위 밖

- 드래그 이동·끝 조절·`Alt` 복제·고스트(S4-T4b).
- 트랙 목록 끌어서 순서 바꾸기(REQ 7.4에 없음).
- 러버밴드 자동 스크롤(피아노롤과 같이 없음).

## 리스크·결정 요청

결정 문서의 에이전트 해석(여러 트랙 선택, 더블클릭 빈 구간 줄이기, 트랙 아래 밴드)이 사람 뜻과 다를 수 있다. Task를 막지 않고 사람 확인 대기로 둔다.
