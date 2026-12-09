//! 배치 뷰 장면: 뷰포트 안의 트랙 줄·마디선·클립 블록·커서. GPUI를 모르는 순수 계산이라 벤치·단위 시험이 바로
//! 돈다.

use keyscore_core::{ClipId, MeterMap, Tick, Track, TrackColor, TrackId};

pub use crate::pianoroll::scene::{GridLine, LineKind, Rect};

use super::{ClipSelection, LABEL_MIN_WIDTH, LYRIC_ROW_HEIGHT, Viewport, row_f, row_index};
use crate::pianoroll::{px_f32, tick_f, tick_u};

/// 박 선을 그리는 최소 박 간격(px). 더 좁으면 마디선만 그린다.
pub const BEAT_MIN_PX: f64 = 8.0;
/// 클립 블록의 위아래 여백(px).
pub const CLIP_INSET: f32 = 2.0;

/// 트랙 줄 하나의 배경.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowBand {
    pub row: usize,
    pub rect: Rect,
}

/// 클립 블록.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipRect {
    pub rect: Rect,
    pub row: usize,
    pub track: TrackId,
    pub clip: ClipId,
    /// 클립 색, 없으면 트랙 색(5.10).
    pub color: TrackColor,
    pub selected: bool,
    /// 커서가 든 클립(커서 트랙의 그 틱을 품은 클립).
    pub current: bool,
}

/// 글을 그릴 자리. 글 자체는 그릴 때 모델에서 읽는다(프레임마다 문자열을 만들지 않게).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelSlot {
    /// 블록의 보이는 부분(뷰포트로 자른 것).
    pub rect: Rect,
    pub row: usize,
    pub clip: ClipId,
    /// 가사 둘째 줄을 그릴 높이가 되는가.
    pub lyric_line: bool,
}

/// 한 프레임의 장면. 버퍼는 프레임마다 재사용한다.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub rows: Vec<RowBand>,
    /// 커서 트랙 줄(옅게 칠함).
    pub cursor_row: Option<Rect>,
    pub lines: Vec<GridLine>,
    pub clips: Vec<ClipRect>,
    pub labels: Vec<LabelSlot>,
    /// 커서 틱의 세로 막대(커서 줄 높이).
    pub cursor: Option<Rect>,
    /// 재생 헤드의 x. 뷰포트 밖이면 `None`.
    pub playhead: Option<f32>,
}

/// 장면 입력.
pub struct SceneInput<'a> {
    pub tracks: &'a [Track],
    pub meter: &'a MeterMap,
    /// (줄, 틱). 트랙이 없으면 `None`.
    pub cursor: Option<(usize, Tick)>,
    pub selection: &'a ClipSelection,
    pub playhead: Option<Tick>,
    pub viewport: Viewport,
}

/// 장면을 `out`에 채운다. 이전 내용은 버린다(버퍼 재사용).
pub fn build(input: &SceneInput<'_>, out: &mut Scene) {
    out.rows.clear();
    out.cursor_row = None;
    out.lines.clear();
    out.clips.clear();
    out.labels.clear();
    out.cursor = None;
    out.playhead = None;
    let vp = input.viewport;
    if vp.width <= 0.0 || vp.height <= 0.0 || vp.px_per_tick <= 0.0 || vp.row_height <= 0.0 {
        return;
    }
    let (first, last) = visible_rows(&vp, input.tracks.len());
    for row in first..last {
        out.rows.push(RowBand {
            row,
            rect: row_rect(&vp, row),
        });
    }
    build_lines(input, out);
    for row in first..last {
        build_clips(input, row, out);
    }
    if let Some((row, tick)) = input.cursor
        && (first..last).contains(&row)
    {
        out.cursor_row = Some(row_rect(&vp, row));
        let x = vp.x_of(tick_f(tick.get()));
        if (0.0..vp.width).contains(&x) {
            out.cursor = Some(Rect {
                x: x - 1.0,
                y: vp.y_of(row_f(row)),
                w: 2.0,
                h: vp.row_height,
            });
        }
    }
    if let Some(playhead) = input.playhead {
        let x = vp.x_of(tick_f(playhead.get()));
        if (0.0..vp.width).contains(&x) {
            out.playhead = Some(x);
        }
    }
}

/// 보이는 줄 범위 `[first, last)`(트랙 수 안).
fn visible_rows(vp: &Viewport, rows: usize) -> (usize, usize) {
    let first = vp.first_row.max(0.0).floor();
    let last = (vp.first_row + vp.rows_visible()).ceil().max(0.0);
    (row_index(first).min(rows), row_index(last).min(rows))
}

fn row_rect(vp: &Viewport, row: usize) -> Rect {
    Rect {
        x: 0.0,
        y: vp.y_of(row_f(row)),
        w: vp.width,
        h: vp.row_height,
    }
}

fn build_lines(input: &SceneInput<'_>, out: &mut Scene) {
    let vp = input.viewport;
    let last_tick = vp.last_tick();
    let first_tick = vp.first_tick.max(0.0);
    let meter = input.meter;
    let mut bar = meter.position(Tick::new(tick_u(first_tick))).bar();
    while let Some(start) = meter.bar_start(bar) {
        let start_f = tick_f(start.get());
        if start_f >= last_tick {
            break;
        }
        if start_f >= first_tick {
            out.lines.push(GridLine {
                x: vp.x_of(start_f),
                tick: start,
                kind: LineKind::Bar,
            });
        }
        let sig = meter.signature_at(start);
        let next = meter.bar_start(bar + 1);
        // 박이 좁으면 마디선만 그린다(선이 빽빽하면 클립 경계가 묻힌다)
        if tick_f(sig.beat_ticks()) * vp.px_per_tick >= BEAT_MIN_PX {
            for beat in 1..u64::from(sig.numerator()) {
                let Ok(tick) = start.checked_add(beat * sig.beat_ticks()) else {
                    break;
                };
                // 박자표가 마디 중간에 바뀌면(SMF) 그 앞 마디는 짧다
                if next.is_some_and(|n| tick >= n) {
                    break;
                }
                let beat_f = tick_f(tick.get());
                if beat_f >= last_tick {
                    break;
                }
                if beat_f >= first_tick {
                    out.lines.push(GridLine {
                        x: vp.x_of(beat_f),
                        tick,
                        kind: LineKind::Beat,
                    });
                }
            }
        }
        if next.is_none() {
            break;
        }
        bar += 1;
    }
}

fn build_clips(input: &SceneInput<'_>, row: usize, out: &mut Scene) {
    let Some(track) = input.tracks.get(row) else {
        return;
    };
    let vp = input.viewport;
    let last_tick = vp.last_tick();
    let cursor_tick = input
        .cursor
        .filter(|(r, _)| *r == row)
        .map(|(_, t)| t.get());
    let selected = input.selection.in_track(track.id());
    let y = vp.y_of(row_f(row)) + CLIP_INSET;
    let h = (vp.row_height - 2.0 * CLIP_INSET).max(1.0);
    for (id, clip) in track.clips() {
        let start = clip.start().get();
        let start_f = tick_f(start);
        // 클립은 시작 순이다. 오른쪽 끝을 넘으면 뒤는 모두 밖이다
        if start_f >= last_tick {
            break;
        }
        if tick_f(clip.end()) <= vp.first_tick {
            continue;
        }
        let rect = Rect {
            x: vp.x_of(start_f),
            y,
            w: px_f32((tick_f(clip.length()) * vp.px_per_tick - 1.0).max(1.0)),
            h,
        };
        out.clips.push(ClipRect {
            rect,
            row,
            track: track.id(),
            clip: id,
            color: clip.color().unwrap_or_else(|| track.color()),
            selected: selected.binary_search(&id).is_ok(),
            current: cursor_tick.is_some_and(|t| start <= t && t < clip.end()),
        });
        let x0 = rect.x.max(0.0);
        let x1 = (rect.x + rect.w).min(vp.width);
        if x1 - x0 >= LABEL_MIN_WIDTH {
            out.labels.push(LabelSlot {
                rect: Rect {
                    x: x0,
                    y,
                    w: x1 - x0,
                    h,
                },
                row,
                clip: id,
                lyric_line: vp.row_height >= LYRIC_ROW_HEIGHT,
            });
        }
    }
}
