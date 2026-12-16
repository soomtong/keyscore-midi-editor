//! 배치 뷰 마우스 선택·드래그의 순수 계산(S4-T4a·b, REQ 7.4 「배치 뷰 (클립)」 열). GPUI와 무관하다. 규칙은
//! `docs/decisions/2026-12-15-s4-t4-clip-mouse.md` 2–3·5절. 피아노롤(`crate::pianoroll::mouse`)의 클립판이다.

use std::rc::Rc;

use keyscore_core::arrange::{self, ClipRef};
use keyscore_core::{ClipId, Edit, MeterMap, Project, Tick, Track};

use super::scene::Rect;
use super::{ClipSelection, Viewport};
/// `Axis::Pitch`는 배치 뷰에서 트랙 축이다.
pub use crate::pianoroll::mouse::{
    Axis, DRAG_THRESHOLD, Grip, dominant_axis, grip_at, past_threshold,
};
use crate::pianoroll::tick_u;

/// 내용 위의 한 점: 절대 틱(소수)과 트랙 행(소수, 위가 0). 러버밴드의 누른 점은 이렇게 들어 스크롤·줌 뒤에도
/// 같은 내용에 붙어 있다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    pub tick: f64,
    pub row: f32,
}

/// 러버밴드 범위: 트랙 행 `top..=bottom`, 틱 `[lo, hi)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Band {
    pub top: usize,
    pub bottom: usize,
    pub lo: Tick,
    pub hi: Tick,
}

/// 뷰 기준 점의 내용 위치. 점은 뷰포트 안으로 자른다. 행은 트랙 수로 자르지 않는다: 트랙 아래 빈 자리에서 누른
/// 러버밴드의 직사각형은 누른 점에서 시작해야 한다(S4-T4a 리뷰 1 지적 2). 트랙 행으로 자르는 것은
/// [`band_between`]이다.
#[must_use]
pub fn anchor_at(viewport: &Viewport, at: (f32, f32)) -> Anchor {
    let x = at.0.clamp(0.0, viewport.width.max(0.0));
    let y = at.1.clamp(0.0, viewport.height.max(0.0));
    let row = if viewport.row_height > 0.0 {
        viewport.first_row + y / viewport.row_height
    } else {
        viewport.first_row
    };
    let px = viewport.px_per_tick.max(f64::MIN_POSITIVE);
    Anchor {
        tick: (viewport.first_tick + f64::from(x) / px).max(0.0),
        row: row.max(0.0),
    }
}

/// 두 내용 위치의 러버밴드 범위. 틱은 `[내림, 올림)`이고 폭이 0이면 한 틱으로 넓힌다. 행은 양끝 포함이고
/// `[0, rows)` 안으로 자른다. 트랙이 없거나 두 점이 모두 트랙 아래라 직사각형이 어느 트랙에도 닿지 않으면 `None`
/// (S4-T4a 리뷰 2 지적 3).
#[must_use]
pub fn band_between(a: Anchor, b: Anchor, rows: usize) -> Option<Band> {
    if rows == 0 {
        return None;
    }
    let hi = tick_u(a.tick.max(b.tick).ceil()).max(tick_u(a.tick.min(b.tick)).saturating_add(1));
    let lo = tick_u(a.tick.min(b.tick)).min(hi.saturating_sub(1));
    let row = |r: f32| -> usize {
        // 음수는 0으로, 행 수 안으로 자른다
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let r = r.max(0.0).floor() as usize;
        r.min(rows - 1)
    };
    // 위쪽 점이 마지막 트랙 아래면 직사각형이 트랙에 닿지 않는다
    let unclamped = |r: f32| -> usize {
        // 음수는 0으로. 행 번호는 usize 범위 안이다
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let r = r.max(0.0).floor() as usize;
        r
    };
    if unclamped(a.row.min(b.row)) >= rows {
        return None;
    }
    let (ra, rb) = (row(a.row), row(b.row));
    Some(Band {
        top: ra.min(rb),
        bottom: ra.max(rb),
        lo: Tick::new(lo),
        hi: Tick::new(hi),
    })
}

/// 러버밴드 안의 클립: 트랙 범위 × 틱 범위와 겹치는 클립 전부(키 `Shift+이동`과 같은 계산).
#[must_use]
pub fn band_selection(project: &Project, band: Band) -> ClipSelection {
    ClipSelection::rubber_band(project, band.top..=band.bottom, band.lo, band.hi)
}

/// `tick`을 품은 클립(시작 ≤ 틱 < 끝).
#[must_use]
pub fn clip_at(track: &Track, tick: Tick) -> Option<ClipId> {
    track
        .clips_ending_after(tick.get())
        .next()
        .filter(|(_, c)| c.start() <= tick)
        .map(|(id, _)| id)
}

/// 트랙에서 `[from, to)`에 걸치는 클립(시간 순).
#[must_use]
pub fn clips_in_range(track: &Track, from: u64, to: u64) -> Vec<ClipId> {
    track
        .clips_ending_after(from)
        .take_while(|(_, c)| c.start().get() < to)
        .map(|(id, _)| id)
        .collect()
}

/// 더블클릭(빈 곳)으로 만들 클립의 (시작, 길이): 누른 틱이 든 마디 `[마디 시작, 다음 마디 시작)`에서 누른 틱을
/// 품은 빈 구간(결정 3절 6). 누른 틱이 클립 안이면 `None`.
#[must_use]
pub fn new_clip_span(meter: &MeterMap, track: &Track, tick: Tick) -> Option<(Tick, u64)> {
    if clip_at(track, tick).is_some() {
        return None;
    }
    let bar = meter.position(tick).bar();
    let bar_start = meter.bar_start(bar).map_or(0, Tick::get);
    let bar_end = bar
        .checked_add(1)
        .and_then(|next| meter.bar_start(next))
        .map_or(u64::MAX, Tick::get);
    // 앞 클립 끝(누른 틱 이하)과 뒤 클립 시작(누른 틱 초과)
    let prev_end = track
        .clips()
        .map(|(_, c)| c.end())
        .filter(|&e| e <= tick.get())
        .max()
        .unwrap_or(0);
    let next_start = track
        .clips_ending_after(tick.get())
        .next()
        .map_or(u64::MAX, |(_, c)| c.start().get());
    let start = bar_start.max(prev_end);
    let end = bar_end.min(next_start);
    (end > start).then(|| (Tick::new(start), end - start))
}

/// `tick`에서 가장 가까운 마디선(박자표 맵의 마디 시작). 거리가 같으면 앞쪽(결정 5절 4).
#[must_use]
pub fn nearest_bar_line(meter: &MeterMap, tick: Tick) -> Tick {
    let bar = meter.position(tick).bar();
    let floor = meter.bar_start(bar).unwrap_or(Tick::ZERO);
    let Some(ceil) = bar.checked_add(1).and_then(|next| meter.bar_start(next)) else {
        return floor;
    };
    if ceil.get() - tick.get() < tick.get() - floor.get() {
        ceil
    } else {
        floor
    }
}

/// 클립 드래그 양 계산의 입력(결정 5절 3–6).
#[derive(Clone, Copy, Debug)]
pub struct ClipDragInput<'a> {
    pub meter: &'a MeterMap,
    pub grip: Grip,
    /// 잡은 클립의 시작·끝(절대 틱).
    pub start: u64,
    pub end: u64,
    /// 대상 가운데 가장 이른 시작.
    pub earliest: u64,
    /// 대상 트랙 행의 (가장 위, 가장 아래).
    pub rows: (usize, usize),
    pub track_count: usize,
    /// 원시 시간 Δ(틱, 소수).
    pub ticks: f64,
    /// 행 Δ(내린 행의 차, 아래로 끌면 양수).
    pub rows_delta: i64,
    /// 마디선 스냅(`Cmd`를 누르고 있으면 거짓).
    pub snap: bool,
    /// `Shift` 한 축(본체만 뜻이 있다). `Axis::Pitch`가 트랙 축이다.
    pub axis: Option<Axis>,
}

/// 클립 드래그 양. 본체는 (시간, 트랙) Δ, 끝 조절은 `time`이 끝(시작) Δ이고 `tracks`는 0이다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ClipShift {
    pub time: i64,
    pub tracks: i64,
}

impl ClipShift {
    #[must_use]
    pub fn is_zero(self) -> bool {
        self == Self::default()
    }
}

/// 드래그 양: 잡은 클립을 스냅하고 0 앞·트랙 범위 밖으로 가지 않게 자른다(결정 5절 3–6).
#[must_use]
pub fn clip_drag_shift(input: &ClipDragInput<'_>) -> ClipShift {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "끄는 거리는 곡 길이(u64) 안이다"
    )]
    let raw = input.ticks.round() as i128;
    let snap = |at: i128| -> i128 {
        let t = u64::try_from(at.max(0)).unwrap_or(u64::MAX);
        if input.snap {
            i128::from(nearest_bar_line(input.meter, Tick::new(t)).get())
        } else {
            i128::from(t)
        }
    };
    let narrow = |v: i128| i64::try_from(v).unwrap_or(if v < 0 { i64::MIN } else { i64::MAX });
    let (start, end) = (i128::from(input.start), i128::from(input.end));
    let earliest = i128::from(input.earliest);
    match input.grip {
        Grip::Body => {
            let mut time = (snap(start + raw) - start).max(-earliest);
            let last = i64::try_from(input.track_count.saturating_sub(1)).unwrap_or(i64::MAX);
            let (top, bottom) = (
                i64::try_from(input.rows.0).unwrap_or(0),
                i64::try_from(input.rows.1).unwrap_or(0),
            );
            let mut tracks = input.rows_delta.clamp(-top, (last - bottom).max(-top));
            match input.axis {
                Some(Axis::Time) => tracks = 0,
                Some(Axis::Pitch) => time = 0,
                None => {}
            }
            ClipShift {
                time: narrow(time),
                tracks,
            }
        }
        Grip::End => {
            let mut new_end = snap(end + raw);
            if new_end <= start {
                new_end = if input.snap {
                    let next = u64::try_from(start)
                        .ok()
                        .and_then(|s| arrange::next_bar_line(input.meter, Tick::new(s)))
                        .map_or(end, |t| i128::from(t.get()));
                    next.min(end)
                } else {
                    start + 1
                };
            }
            ClipShift {
                time: narrow(new_end - end),
                tracks: 0,
            }
        }
        Grip::Start => {
            let mut new_start = snap(start + raw);
            if new_start >= end {
                new_start = if input.snap {
                    let prev = u64::try_from(end)
                        .ok()
                        .and_then(|e| arrange::prev_bar_line(input.meter, Tick::new(e)))
                        .map_or(start, |t| i128::from(t.get()));
                    prev.max(start)
                } else {
                    end - 1
                };
            }
            ClipShift {
                time: narrow((new_start - start).max(-earliest)),
                tracks: 0,
            }
        }
    }
}

/// 고스트 블록 하나: 트랙 행, 틱 `[start, end)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GhostBlock {
    pub row: usize,
    pub start: u64,
    pub end: u64,
}

/// 계획한 편집이 놓을 클립 자리(옮긴·복제한·조절한·밀려나는 클립). 고스트는 놓을 때 적용할 계획과 같은 편집에서
/// 뽑는다(결정 5절 10).
#[must_use]
pub fn ghost_blocks(project: &Project, edits: &[Edit]) -> Vec<GhostBlock> {
    let row = |t| project.track_index(t);
    let length = |t, id| -> Option<u64> { Some(project.track(t)?.clip(id)?.length()) };
    let mut out = Vec::new();
    for edit in edits {
        let block = match edit {
            Edit::MoveClips { moves } => {
                out.extend(moves.iter().filter_map(|m| {
                    Some(GhostBlock {
                        row: row(m.to)?,
                        start: m.start.get(),
                        end: m.start.get().checked_add(length(m.from, m.id)?)?,
                    })
                }));
                None
            }
            Edit::MoveClip { track, id, to } => length(*track, *id).and_then(|l| {
                Some(GhostBlock {
                    row: row(*track)?,
                    start: to.get(),
                    end: to.get().checked_add(l)?,
                })
            }),
            Edit::InsertClip { track, clip } => row(*track).map(|r| GhostBlock {
                row: r,
                start: clip.start().get(),
                end: clip.end(),
            }),
            Edit::SetClipBounds {
                track,
                start,
                length,
                ..
            } => row(*track).and_then(|r| {
                Some(GhostBlock {
                    row: r,
                    start: start.get(),
                    end: start.get().checked_add(*length)?,
                })
            }),
            _ => None,
        };
        out.extend(block);
    }
    out
}

/// 클립 위 누름이 잡은 것(결정 5절 1).
#[derive(Clone, Copy, Debug)]
pub(crate) struct ClipGrab {
    pub(crate) clip: ClipRef,
    pub(crate) grip: Grip,
    /// 누른 내용 위치.
    pub(crate) anchor: Anchor,
}

/// 끄는 중인 클립 이동·조절(결정 5절). 누른 점은 내용 위치, 지금 점은 화면 위치다.
#[derive(Clone, Debug)]
pub(crate) struct ClipDrag {
    pub(crate) grab: ClipGrab,
    /// 대상: 문턱을 넘을 때의 선택(잡은 클립 포함).
    pub(crate) targets: Rc<[ClipRef]>,
    pub(crate) now: (f32, f32),
    pub(crate) modifiers: gpui_kit::Modifiers,
    /// 마지막으로 계산한 (양, 복제). 같으면 다시 계산하지 않는다.
    pub(crate) key: Option<(ClipShift, bool)>,
    pub(crate) ghost: Rc<[GhostBlock]>,
    /// 계획이 거부됐다.
    pub(crate) blocked: bool,
}

/// 진행 중인 배치 뷰 마우스 조작. 누름 하나에 하나이고 뗄 때 없어진다.
#[derive(Clone, Debug)]
pub(crate) enum Gesture {
    /// 클립 위 누름. `collapse`가 있으면 끌지 않고 뗄 때 선택을 그 클립 하나로 줄인다(이미 선택된 클립을 누름).
    Clip {
        origin: (f32, f32),
        collapse: Option<ClipRef>,
        grab: ClipGrab,
    },
    /// 끄는 중인 클립 이동·조절(S4-T4b).
    Move(Box<ClipDrag>),
    /// 빈 곳 누름(아직 끌지 않음). 끌면 러버밴드가 된다.
    Empty {
        origin: (f32, f32),
        anchor: Anchor,
        add: bool,
        before: ClipSelection,
    },
    /// 러버밴드. 누른 점은 내용 위치(`anchor`), 지금 점은 화면 점(`now`).
    Band {
        anchor: Anchor,
        now: (f32, f32),
        add: bool,
        before: ClipSelection,
    },
    /// `Esc`나 문서 변경으로 취소됨. 뗄 때까지 움직임을 무시한다.
    Cancelled,
}

impl Gesture {
    /// 취소되지 않은 조작인가.
    #[must_use]
    pub(crate) fn is_live(&self) -> bool {
        !matches!(self, Gesture::Cancelled)
    }

    /// 그릴 드래그 고스트(뷰 기준 px)와 거부 여부. 끄는 중이 아니면 비었다.
    pub(crate) fn ghost_rects(&self, viewport: &Viewport, out: &mut Vec<super::scene::Ghost>) {
        out.clear();
        let Gesture::Move(drag) = self else {
            return;
        };
        let block_h = (viewport.row_height - 1.0).max(1.0);
        for g in drag.ghost.iter() {
            #[allow(clippy::cast_precision_loss, reason = "틱·행은 화면 좌표로만 쓴다")]
            let (start, end, row) = (g.start as f64, g.end as f64, g.row as f32);
            let rect = Rect {
                x: viewport.x_of(start),
                y: viewport.y_of(row),
                w: crate::pianoroll::px_f32(((end - start) * viewport.px_per_tick).max(1.0)),
                h: block_h,
            };
            if rect.overlaps(viewport.width, viewport.height) {
                out.push(super::scene::Ghost {
                    rect,
                    blocked: drag.blocked,
                });
            }
        }
    }

    /// 그릴 러버밴드 직사각형(뷰 기준 px, 뷰포트 안으로 자름).
    #[must_use]
    pub(crate) fn band_rect(&self, viewport: &Viewport) -> Option<Rect> {
        match self {
            Gesture::Band { anchor, now, .. } => {
                let origin = (viewport.x_of(anchor.tick), viewport.y_of(anchor.row));
                Some(crate::pianoroll::mouse::clipped_rect(
                    origin,
                    *now,
                    viewport.width,
                    viewport.height,
                ))
            }
            _ => None,
        }
    }
}
