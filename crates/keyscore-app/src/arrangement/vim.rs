//! 배치 뷰의 vim 오퍼레이터·텍스트 객체·비주얼 선택 계산(S4-T2d, REQ 5.8.1). GPUI와 무관한 순수 함수다.
//! 규칙은 결정 `docs/decisions/2026-12-11-s4-t2-clip-operations.md` 6절: 트랙이 글의 줄이고 시간이 줄 안의 글자
//! 자리다. 클립은 시간 구간과 겹치면 대상이 된다(커서가 클립 가운데 있어도 그 클립이 걸린다).

use keyscore_core::arrange::ClipRef;
use keyscore_core::{Project, Tick, TrackId};

use super::ClipSelection;
use crate::pianoroll::vim::{Reach, TextObject, VisualKind};

/// 오퍼레이터 + 모션의 대상(6절 2): `track`에서 `from`과 `to` 사이 시간 구간과 겹치는 클립(시작 순).
/// `Reach::Exclusive`는 [앞, 뒤), 그 밖(포함 모션)은 [앞, 뒤]다. `Reach::Pitch`는 범위가 없어 빈 목록.
#[must_use]
pub fn motion_clips(
    project: &Project,
    track: TrackId,
    from: Tick,
    to: Tick,
    reach: Reach,
) -> Vec<ClipRef> {
    let (lo, hi) = (from.min(to).get(), from.max(to).get());
    let hi = match reach {
        Reach::Pitch => return Vec::new(),
        Reach::Exclusive => hi,
        Reach::Inclusive | Reach::FromClipStart | Reach::ToClipEnd => hi.saturating_add(1),
    };
    overlapping(project, track, lo, hi)
}

/// `track`에서 [`lo`, `hi`)와 겹치는 클립(시작 순).
fn overlapping(project: &Project, track: TrackId, lo: u64, hi: u64) -> Vec<ClipRef> {
    let Some(t) = project.track(track).filter(|_| lo < hi) else {
        return Vec::new();
    };
    t.clips()
        .filter(|(_, c)| c.start().get() < hi && c.end() > lo)
        .map(|(id, _)| (track, id))
        .collect()
}

/// 텍스트 객체의 대상(6절 5). `a c` = `at`을 품은 클립, `i b` = `at`이 든 마디와 겹치는 클립. `i n`은 클립에 맞지
/// 않아 `None`. 트랙이 없거나 해당 클립이 없으면 빈 목록.
#[must_use]
pub fn object_clips(
    project: &Project,
    track: TrackId,
    at: Tick,
    object: TextObject,
) -> Option<Vec<ClipRef>> {
    let at = at.get();
    Some(match object {
        TextObject::InnerNote => return None,
        TextObject::AroundClip => overlapping(project, track, at, at.saturating_add(1)),
        TextObject::InnerBar => {
            let meter = project.meter_map();
            let bar = meter.position(Tick::new(at)).bar();
            let lo = meter.bar_start(bar).map_or(0, Tick::get);
            let hi = meter.bar_start(bar + 1).map_or(u64::MAX, Tick::get);
            overlapping(project, track, lo, hi)
        }
    })
}

/// 비주얼 선택(6절 6). 칸은 (트랙 행, 틱). 끝 틱은 넣는다.
#[must_use]
pub fn visual_clips(
    project: &Project,
    anchor: (usize, Tick),
    cursor: (usize, Tick),
    kind: VisualKind,
) -> ClipSelection {
    // (행, 틱) 순서로 앞·뒤 칸
    let (first, last) = if (anchor.0, anchor.1) <= (cursor.0, cursor.1) {
        (anchor, cursor)
    } else {
        (cursor, anchor)
    };
    let (lo_row, hi_row) = (anchor.0.min(cursor.0), anchor.0.max(cursor.0));
    let (lo_tick, hi_tick) = (
        anchor.1.min(cursor.1).get(),
        anchor.1.max(cursor.1).get().saturating_add(1),
    );
    let mut out = ClipSelection::default();
    for (row, t) in project.tracks().iter().enumerate() {
        if row < lo_row || row > hi_row {
            continue;
        }
        // 이 줄에서 고르는 틱 구간 [lo, hi)
        let (lo, hi) = match kind {
            VisualKind::Time => (0, u64::MAX),
            VisualKind::Block => (lo_tick, hi_tick),
            VisualKind::Note => {
                let lo = if row == first.0 { first.1.get() } else { 0 };
                let hi = if row == last.0 {
                    last.1.get().saturating_add(1)
                } else {
                    u64::MAX
                };
                (lo, hi)
            }
        };
        for (track, clip) in overlapping(project, t.id(), lo, hi) {
            out.insert(track, clip);
        }
    }
    out
}
