//! 배치 뷰(S4-T1a, REQ 5.10, 5.11, 7.4). 트랙 × 시간 격자의 뷰포트·선택 상태와 자체 `Element`.
//!
//! 피아노롤(`crate::pianoroll`)과 같은 짜임이다. 장면 계산(`scene`)은 GPUI와 무관한 순수 함수이고, `element`는
//! 그 결과를 `paint_layer` 하나 안에서 그린다(`docs/spikes/sp2-element-instancing.md` 분기 A). 커서의 틱은
//! 피아노롤 커서와 하나다(결정 `2026-12-09-s4-t1-arrangement-view.md` 2절 1). 이 모듈은 뷰포트와 클립 선택만
//! 든다.

pub mod element;
pub mod scene;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use keyscore_core::{Clip, ClipId, MeterMap, Project, Tick, Track, TrackId};

use crate::pianoroll::{MAX_PX_PER_TICK, MIN_PX_PER_TICK, px_f32, tick_f, tick_u};

/// 기본 배율: 4분음표(960틱) = 24 px, 4/4 한 마디 96 px(결정 6절).
pub const DEFAULT_PX_PER_TICK: f64 = 0.025;
/// 기본 트랙 줄 높이.
pub const DEFAULT_ROW_HEIGHT: f32 = 40.0;
/// 글(이름·가사)을 그리는 클립 블록의 최소 폭(결정 4절 3).
pub const LABEL_MIN_WIDTH: f32 = 24.0;
/// 가사 둘째 줄을 그리는 최소 줄 높이.
pub const LYRIC_ROW_HEIGHT: f32 = 32.0;
/// 첫 소절 가사의 최대 글자 수(결정 4절 2).
pub const LYRIC_MAX_CHARS: usize = 64;

/// 보이는 범위. 줄 번호는 프로젝트의 트랙 순서(위가 0)다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// 왼쪽 끝 틱.
    pub first_tick: f64,
    pub px_per_tick: f64,
    pub width: f32,
    /// 위쪽 끝 줄(소수 가능).
    pub first_row: f32,
    pub row_height: f32,
    pub height: f32,
}

impl Viewport {
    /// 틱의 x 좌표(뷰 기준).
    #[must_use]
    pub fn x_of(&self, tick: f64) -> f32 {
        px_f32((tick - self.first_tick) * self.px_per_tick)
    }

    /// 줄의 y 좌표(뷰 기준).
    #[must_use]
    pub fn y_of(&self, row: f32) -> f32 {
        (row - self.first_row) * self.row_height
    }

    /// 오른쪽 끝 틱(배타).
    #[must_use]
    pub fn last_tick(&self) -> f64 {
        self.first_tick + f64::from(self.width) / self.px_per_tick
    }

    /// 보이는 줄 수(소수 가능).
    #[must_use]
    pub fn rows_visible(&self) -> f32 {
        if self.row_height > 0.0 {
            self.height / self.row_height
        } else {
            0.0
        }
    }

    /// 뷰 기준 좌표의 (줄, 틱). 뷰포트 밖이거나 줄이 `rows` 이상(트랙이 없는 자리)이면 `None`.
    #[must_use]
    pub fn cell_at(&self, x: f32, y: f32, rows: usize) -> Option<(usize, Tick)> {
        if x < 0.0 || y < 0.0 || x >= self.width || y >= self.height || self.row_height <= 0.0 {
            return None;
        }
        let tick = (self.first_tick + f64::from(x) / self.px_per_tick).floor();
        let row = (self.first_row + y / self.row_height).floor();
        if tick < 0.0 || row < 0.0 {
            return None;
        }
        let row = row_index(row);
        (row < rows).then(|| (row, Tick::new(tick_u(tick))))
    }
}

/// 배치 뷰의 클립 선택: (트랙, 클립) 집합. 피아노롤의 노트 선택(`pianoroll::Selection`)과 따로다. 뷰를 바꾸면
/// 모드 FSM이 둘 다 비운다(S2-T3).
///
/// 트랙마다 정렬한 `ClipId` 목록으로 든다. 장면 계산이 줄마다 목록을 한 번 찾고 클립마다 이진 탐색하므로 전부
/// 선택한 트랙 64 × 클립 200에서도 프레임 비용이 작다(`(트랙, 클립)` `BTreeSet`은 벤치에서 열 배 느렸다).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClipSelection {
    /// 빈 목록은 두지 않는다.
    tracks: BTreeMap<TrackId, Vec<ClipId>>,
}

impl ClipSelection {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.tracks.values().map(Vec::len).sum()
    }

    #[must_use]
    pub fn contains(&self, track: TrackId, clip: ClipId) -> bool {
        self.in_track(track).binary_search(&clip).is_ok()
    }

    /// 그 트랙의 선택된 클립(정렬됨).
    #[must_use]
    pub fn in_track(&self, track: TrackId) -> &[ClipId] {
        self.tracks.get(&track).map_or(&[], Vec::as_slice)
    }

    pub fn iter(&self) -> impl Iterator<Item = (TrackId, ClipId)> + '_ {
        self.tracks
            .iter()
            .flat_map(|(t, clips)| clips.iter().map(move |c| (*t, *c)))
    }

    /// 프로젝트의 모든 클립(`Cmd+A`).
    #[must_use]
    pub fn all(project: &Project) -> ClipSelection {
        let mut tracks = BTreeMap::new();
        for t in project.tracks() {
            let mut clips: Vec<ClipId> = t.clips().map(|(id, _)| id).collect();
            if clips.is_empty() {
                continue;
            }
            clips.sort_unstable();
            tracks.insert(t.id(), clips);
        }
        ClipSelection { tracks }
    }

    pub fn clear(&mut self) {
        self.tracks.clear();
    }

    /// 문서에 더 없는 (트랙, 클립)을 뺀다. 바뀌었으면 참.
    pub fn retain_existing(&mut self, project: &Project) -> bool {
        let before = self.len();
        self.tracks.retain(|track, clips| {
            let Some(t) = project.track(*track) else {
                return false;
            };
            clips.retain(|c| t.clip(*c).is_some());
            !clips.is_empty()
        });
        self.len() != before
    }
}

/// 배치 뷰 커서의 시간 이동(결정 2절 2·3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrangementMove {
    /// 현재 트랙의 이전 클립 경계(시작 또는 끝)
    PrevBoundary,
    /// 다음 클립 경계
    NextBoundary,
    /// 한 마디 뒤(마디 중간이면 그 마디 시작)
    PrevBar,
    /// 다음 마디 시작
    NextBar,
}

/// `tick`을 `delta`만큼 옮긴 틱. 경계가 더 없으면 그대로다.
#[must_use]
pub fn moved_tick(
    track: Option<&Track>,
    tick: Tick,
    delta: ArrangementMove,
    meter: &MeterMap,
) -> Tick {
    match delta {
        ArrangementMove::PrevBoundary | ArrangementMove::NextBoundary => {
            let Some(track) = track else {
                return tick;
            };
            let at = tick.get();
            let edges = track.clips().flat_map(|(_, c)| [c.start().get(), c.end()]);
            let found = if delta == ArrangementMove::NextBoundary {
                edges.filter(|&e| e > at).min()
            } else {
                edges.filter(|&e| e < at).max()
            };
            found.map_or(tick, Tick::new)
        }
        ArrangementMove::PrevBar => {
            let bar = meter.position(tick).bar();
            let start = meter.bar_start(bar).unwrap_or(Tick::ZERO);
            // 마디 중간이면 그 마디 시작, 시작이면 앞 마디 시작(피아노롤 `moved`와 같다)
            if tick > start {
                start
            } else {
                meter.bar_start(bar.saturating_sub(1)).unwrap_or(Tick::ZERO)
            }
        }
        ArrangementMove::NextBar => {
            let bar = meter.position(tick).bar();
            meter.bar_start(bar + 1).unwrap_or(tick)
        }
    }
}

/// 클릭한 틱의 커서 자리: 그 마디 시작, 다만 누른 자리가 클립 안이고 마디 시작이 클립 시작보다 앞이면 클립
/// 시작(결정 5절 1).
#[must_use]
pub fn click_tick(track: Option<&Track>, tick: Tick, meter: &MeterMap) -> Tick {
    let bar = meter.position(tick).bar();
    let start = meter.bar_start(bar).unwrap_or(Tick::ZERO);
    let host = track.and_then(|t| {
        t.clips()
            .map(|(_, c)| c)
            .find(|c| c.start() <= tick && tick.get() < c.end())
    });
    match host {
        Some(c) if c.start() > start => c.start(),
        _ => start,
    }
}

/// 첫 소절 가사(결정 4절 2): 클립 시작부터 다음 마디선(또는 클립 끝)까지 시작하는 노트의 가사를 공백으로 잇고
/// [`LYRIC_MAX_CHARS`]자에서 자른다.
#[must_use]
pub fn first_bar_lyrics(clip: &Clip, meter: &MeterMap) -> String {
    let start = clip.start();
    let bar = meter.position(start).bar();
    let bar_end = meter.bar_start(bar + 1).map_or(u64::MAX, Tick::get);
    // 노트 시작은 클립 기준이다. 첫 마디선(또는 클립 끝)까지의 길이
    let span = bar_end.min(clip.end()).saturating_sub(start.get());
    let mut text = String::new();
    let mut chars = 0;
    for note in clip.notes() {
        if note.start().get() >= span {
            break;
        }
        let Some(lyric) = note.lyric() else {
            continue;
        };
        if !text.is_empty() {
            // 구분 공백으로 끝나지 않게, 공백 뒤에 글자가 들어갈 자리가 없으면 멈춘다
            if chars + 1 >= LYRIC_MAX_CHARS {
                return text;
            }
            text.push(' ');
            chars += 1;
        }
        for ch in lyric.chars() {
            if chars >= LYRIC_MAX_CHARS {
                return text;
            }
            text.push(ch);
            chars += 1;
        }
    }
    text
}

/// 0 이상의 f32 줄 번호를 정수로(`as`의 포화 규칙).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn row_index(row: f32) -> usize {
    row.max(0.0) as usize
}

/// 줄 번호를 f32로. 트랙 수는 2^24보다 훨씬 작다.
#[allow(clippy::cast_precision_loss)]
pub(crate) fn row_f(row: usize) -> f32 {
    row as f32
}

/// 창 하나의 배치 뷰 상태. `Element`와 공유하므로 `Rc<RefCell>`이다.
#[derive(Clone)]
pub struct ArrangementState {
    inner: Rc<RefCell<Inner>>,
}

pub(crate) struct Inner {
    pub(crate) first_tick: f64,
    pub(crate) px_per_tick: f64,
    pub(crate) first_row: f32,
    pub(crate) row_height: f32,
    /// 마지막으로 그린 크기. 그리기 전에는 0.
    pub(crate) width: f32,
    pub(crate) height: f32,
    /// 마지막으로 그린 트랙 수(세로 스크롤 한계).
    pub(crate) rows: usize,
    pub(crate) selection: ClipSelection,
    pub(crate) scene: scene::Scene,
    /// 마지막 `paint`가 그린 클립 수와 글(시험용).
    pub(crate) painted: usize,
    pub(crate) painted_labels: Vec<String>,
    /// 크기를 알기 전에 온 따라가기 요청.
    pending: Option<Follow>,
    /// 마지막 그리기 때의 커서(줄, 틱). 그릴 때 커서가 이것과 다르면 따라간다(`observe_cursor`).
    last_cursor: Option<(usize, Tick)>,
    /// 다음 그리기에서 커서가 같아도 따라간다(배치 뷰에 다시 들어올 때).
    follow_next: bool,
}

/// 크기를 알기 전에 미뤄 둔 뷰포트 요청.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Follow {
    Visible((usize, Tick)),
    Center((usize, Tick)),
}

impl Inner {
    fn viewport(&self) -> Viewport {
        Viewport {
            first_tick: self.first_tick,
            px_per_tick: self.px_per_tick,
            width: self.width,
            first_row: self.first_row,
            row_height: self.row_height,
            height: self.height,
        }
    }

    fn sized(&self) -> bool {
        self.width > 0.0 && self.height > 0.0
    }

    /// 커서 줄과 틱이 보이게 최소한으로 옮긴다. 틱은 오른쪽 끝에서 한 마디쯤(뷰 폭의 1/8) 안쪽을 남긴다.
    fn ensure_visible(&mut self, cursor: (usize, Tick)) {
        if !self.sized() {
            self.pending = Some(Follow::Visible(cursor));
            return;
        }
        self.pending = None;
        // 커서 줄은 트랙이 있는 줄이다. 마지막으로 그린 뒤 트랙이 늘었으면(새 트랙, undo) 그 수로 자르면 새 줄이
        // 화면 밖에 남는다(S4-T1a 리뷰 1 지적 2). 다음 그리기의 `set_size`가 실제 수로 다시 맞춘다.
        self.rows = self.rows.max(cursor.0 + 1);
        let vp = self.viewport();
        let tick = tick_f(cursor.1.get());
        let span = f64::from(vp.width) / vp.px_per_tick;
        let margin = span / 8.0;
        if tick < vp.first_tick {
            self.first_tick = (tick - margin).max(0.0);
        } else if tick >= vp.last_tick() - margin {
            self.first_tick = (tick + margin - span).max(0.0);
        }
        let row = row_f(cursor.0);
        let visible = vp.rows_visible();
        if row < self.first_row {
            self.first_row = row;
        } else if row + 1.0 > self.first_row + visible {
            self.first_row = row + 1.0 - visible;
        }
        self.clamp_rows();
    }

    fn center(&mut self, cursor: (usize, Tick)) {
        if !self.sized() {
            self.pending = Some(Follow::Center(cursor));
            return;
        }
        self.pending = None;
        // 커서 줄은 트랙이 있는 줄이다. 마지막으로 그린 뒤 트랙이 늘었으면(새 트랙, undo) 그 수로 자르면 새 줄이
        // 화면 밖에 남는다(S4-T1a 리뷰 1 지적 2). 다음 그리기의 `set_size`가 실제 수로 다시 맞춘다.
        self.rows = self.rows.max(cursor.0 + 1);
        let span = f64::from(self.width) / self.px_per_tick;
        self.first_tick = (tick_f(cursor.1.get()) - span / 2.0).max(0.0);
        self.first_row = row_f(cursor.0) + 0.5 - self.viewport().rows_visible() / 2.0;
        self.clamp_rows();
    }

    fn clamp_rows(&mut self) {
        let rows = row_f(self.rows);
        let max_first = (rows - self.viewport().rows_visible()).max(0.0);
        self.first_row = self.first_row.clamp(0.0, max_first);
    }

    /// 그릴 때(`set_size` 뒤): 커서가 마지막 그리기 때와 다르거나 다시 들어온 직후면 지금 크기로 따라간다.
    ///
    /// 커서(현재 트랙 줄, 공유 틱)를 바꾸는 길은 키·Step 입력·트랙 순서 바꾸기·undo·피아노롤 등 여럿이다. 길마다
    /// 따라가기를 부르면 빠지는 길이 생기므로(S4-T1a 리뷰 1·2) 그리는 자리 한곳에서 본다. 휠 스크롤은 커서를
    /// 바꾸지 않아 되돌리지 않는다.
    pub(crate) fn observe_cursor(&mut self, cursor: Option<(usize, Tick)>) {
        if (self.follow_next || cursor != self.last_cursor)
            && let Some(c) = cursor
        {
            self.ensure_visible(c);
        }
        self.follow_next = false;
        self.last_cursor = cursor;
    }

    /// 그릴 때: 크기와 트랙 수를 적고, 처음 크기를 알면 미뤄 둔 요청을 적용한다.
    pub(crate) fn set_size(&mut self, width: f32, height: f32, rows: usize) {
        let first = !self.sized();
        self.width = width;
        self.height = height;
        self.rows = rows;
        if first && self.sized() {
            match self.pending.take() {
                Some(Follow::Visible(c)) => self.ensure_visible(c),
                Some(Follow::Center(c)) => self.center(c),
                None => {}
            }
        }
        self.clamp_rows();
    }
}

impl Default for ArrangementState {
    fn default() -> Self {
        Self::new()
    }
}

impl ArrangementState {
    #[must_use]
    pub fn new() -> Self {
        ArrangementState {
            inner: Rc::new(RefCell::new(Inner {
                first_tick: 0.0,
                px_per_tick: DEFAULT_PX_PER_TICK,
                first_row: 0.0,
                row_height: DEFAULT_ROW_HEIGHT,
                width: 0.0,
                height: 0.0,
                rows: 0,
                selection: ClipSelection::default(),
                scene: scene::Scene::default(),
                painted: 0,
                painted_labels: Vec::new(),
                pending: None,
                last_cursor: None,
                follow_next: false,
            })),
        }
    }

    #[must_use]
    pub fn viewport(&self) -> Viewport {
        self.inner.borrow().viewport()
    }

    #[must_use]
    pub fn selection(&self) -> ClipSelection {
        self.inner.borrow().selection.clone()
    }

    pub fn set_selection(&self, selection: ClipSelection) {
        self.inner.borrow_mut().selection = selection;
    }

    /// 커서 틱의 x를 유지하며 배율을 `factor`배 한다(상한·하한 안).
    pub fn zoom(&self, factor: f64, cursor: (usize, Tick)) {
        let mut inner = self.inner.borrow_mut();
        let old = inner.px_per_tick;
        let new = (old * factor).clamp(MIN_PX_PER_TICK, MAX_PX_PER_TICK);
        if !new.is_finite() || (new - old).abs() < f64::EPSILON {
            return;
        }
        let tick = tick_f(cursor.1.get());
        let x = (tick - inner.first_tick) * old;
        inner.px_per_tick = new;
        if inner.sized() {
            inner.first_tick = (tick - x / new).max(0.0);
            inner.ensure_visible(cursor);
        }
    }

    pub fn zoom_reset(&self, cursor: (usize, Tick)) {
        let mut inner = self.inner.borrow_mut();
        inner.px_per_tick = DEFAULT_PX_PER_TICK;
        inner.ensure_visible(cursor);
    }

    /// 포인터 x 아래 틱을 제자리에 두고 가로 배율을 `factor`배 한다. 커서를 따라가지 않는다.
    pub fn zoom_at(&self, factor: f64, x: f32) {
        let mut inner = self.inner.borrow_mut();
        let old = inner.px_per_tick;
        let new = (old * factor).clamp(MIN_PX_PER_TICK, MAX_PX_PER_TICK);
        if !new.is_finite() || (new - old).abs() < f64::EPSILON {
            return;
        }
        let tick = inner.first_tick + f64::from(x) / old;
        inner.px_per_tick = new;
        inner.first_tick = (tick - f64::from(x) / new).max(0.0);
    }

    /// 픽셀만큼 스크롤(양수 = 오른쪽·아래). 왼쪽 끝은 0틱, 위아래는 트랙 줄 안.
    pub fn scroll_by(&self, dx: f32, dy: f32) {
        let mut inner = self.inner.borrow_mut();
        inner.first_tick = (inner.first_tick + f64::from(dx) / inner.px_per_tick).max(0.0);
        if inner.row_height > 0.0 {
            inner.first_row += dy / inner.row_height;
        }
        inner.clamp_rows();
    }

    /// 커서(줄, 틱)가 보이도록. 크기를 모르면 처음 크기를 알 때 한다.
    pub fn ensure_visible(&self, cursor: (usize, Tick)) {
        self.inner.borrow_mut().ensure_visible(cursor);
    }

    /// 다음 그리기에서 커서를 보이게 한다. 그때의 크기로 판단한다(배치 뷰가 숨어 있는 동안 크기가 바뀔 수 있다,
    /// S4-T1a 리뷰 2 지적 3).
    pub fn follow_on_next_paint(&self) {
        self.inner.borrow_mut().follow_next = true;
    }

    /// 지금 커서를 따라가기 없이 본 것으로 둔다(클릭처럼 이미 보이는 자리로 옮겼을 때).
    pub fn accept_cursor(&self, cursor: (usize, Tick)) {
        let mut inner = self.inner.borrow_mut();
        inner.last_cursor = Some(cursor);
        inner.follow_next = false;
    }

    /// 커서를 가운데로.
    pub fn center(&self, cursor: (usize, Tick)) {
        self.inner.borrow_mut().center(cursor);
    }

    /// 마지막 `paint`가 그린 클립 블록 수.
    #[must_use]
    pub fn painted_clips(&self) -> usize {
        self.inner.borrow().painted
    }

    /// 마지막 `paint`가 그린 글(이름·가사, 그린 순).
    #[must_use]
    pub fn painted_labels(&self) -> Vec<String> {
        self.inner.borrow().painted_labels.clone()
    }

    /// 마지막 장면(시험용).
    #[must_use]
    pub fn scene(&self) -> scene::Scene {
        self.inner.borrow().scene.clone()
    }

    pub(crate) fn inner(&self) -> &Rc<RefCell<Inner>> {
        &self.inner
    }
}
