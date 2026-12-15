//! 배치 뷰 마우스 선택의 순수 계산(S4-T4a, REQ 7.4 「배치 뷰 (클립)」 열). GPUI와 무관하다. 규칙은
//! `docs/decisions/2026-12-15-s4-t4-clip-mouse.md` 2–3절. 피아노롤(`crate::pianoroll::mouse`)의 클립판이다.

use keyscore_core::arrange::ClipRef;
use keyscore_core::{ClipId, MeterMap, Project, Tick, Track};

use super::scene::Rect;
use super::{ClipSelection, Viewport};
pub use crate::pianoroll::mouse::{DRAG_THRESHOLD, past_threshold};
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

/// 진행 중인 배치 뷰 마우스 조작. 누름 하나에 하나이고 뗄 때 없어진다.
#[derive(Clone, Debug)]
pub(crate) enum Gesture {
    /// 클립 위 누름. `collapse`가 있으면 끌지 않고 뗄 때 선택을 그 클립 하나로 줄인다(이미 선택된 클립을 누름).
    Clip {
        origin: (f32, f32),
        collapse: Option<ClipRef>,
    },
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
