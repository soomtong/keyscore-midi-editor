//! S4-T4a 배치 뷰 마우스 선택의 순수 계산(REQ 7.4, 결정 `docs/decisions/2026-12-15-s4-t4-clip-mouse.md` 3절).
#![allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]

use keyscore_app::arrangement::Viewport;
use keyscore_app::arrangement::mouse::{
    Anchor, Band, anchor_at, band_between, band_selection, clip_at, clips_in_range, new_clip_span,
};
use keyscore_core::{
    Channel, Clip, ClipId, MeterMap, Project, Tick, TimeSignature, Track, TrackColor, TrackId,
};
use proptest::prelude::*;

const QUARTER: u64 = 960;
const BAR: u64 = QUARTER * 4;

fn track(clips: &[(u64, u64)]) -> Track {
    let mut t = Track::new("T", Channel::new(1).unwrap(), TrackColor::new(0).unwrap());
    for &(start, len) in clips {
        t.insert_clip(Clip::new(Tick::new(start), len).unwrap())
            .unwrap();
    }
    t
}

fn project(tracks: &[&[(u64, u64)]]) -> Project {
    let mut p = Project::new();
    for clips in tracks {
        p.push_track(track(clips)).unwrap();
    }
    p
}

fn ids(t: &Track) -> Vec<ClipId> {
    t.clips().map(|(id, _)| id).collect()
}

/// 틱 0부터 0.01 px/틱(한 마디 = 38.4 px), 맨 위 행 0, 행 28 px, 800×280(10행).
fn viewport() -> Viewport {
    Viewport {
        first_tick: 0.0,
        px_per_tick: 0.01,
        width: 800.0,
        first_row: 0.0,
        row_height: 28.0,
        height: 280.0,
    }
}

#[test]
fn anchor_at_clamps_to_viewport_and_track_rows() {
    let vp = viewport();
    // 뷰포트 안: x 100 → 틱 10000, y 42 → 행 1.5
    let a = anchor_at(&vp, (100.0, 42.0));
    assert!((a.tick - 10_000.0).abs() < 1e-6, "{a:?}");
    assert!((a.row - 1.5).abs() < 1e-6, "{a:?}");
    // 왼쪽·위 밖은 0
    let a = anchor_at(&vp, (-50.0, -10.0));
    assert_eq!(
        a,
        Anchor {
            tick: 0.0,
            row: 0.0
        }
    );
    // 오른쪽 밖은 뷰포트 끝, 트랙 아래(행 8.2)는 자르지 않는다(직사각형은 누른 점에서 시작, 리뷰 1 지적 2)
    let a = anchor_at(&vp, (900.0, 230.0));
    assert!((a.tick - 80_000.0).abs() < 1e-6, "{a:?}");
    assert!((a.row - 230.0 / 28.0).abs() < 1e-4, "{a:?}");
    // 트랙 행으로 자르는 것은 band_between이다. 두 점이 모두 트랙 아래면 어느 트랙에도 닿지 않는다(리뷰 2 지적 3)
    assert_eq!(band_between(a, a, 3), None);
    let top = anchor_at(&vp, (100.0, 42.0));
    assert_eq!(
        band_between(top, a, 3).map(|b| (b.top, b.bottom)),
        Some((1, 2))
    );
    // 스크롤한 뷰포트: 첫 틱·첫 행을 더한다
    let scrolled = Viewport {
        first_tick: 1000.0,
        first_row: 1.0,
        ..vp
    };
    let a = anchor_at(&scrolled, (10.0, 14.0));
    assert!((a.tick - 2000.0).abs() < 1e-6, "{a:?}");
    assert!((a.row - 1.5).abs() < 1e-6, "{a:?}");
}

#[test]
fn band_between_covers_rows_and_widens_zero_width() {
    let a = Anchor {
        tick: 100.5,
        row: 2.9,
    };
    let b = Anchor {
        tick: 500.1,
        row: 0.2,
    };
    assert_eq!(
        band_between(a, b, 4),
        Some(Band {
            top: 0,
            bottom: 2,
            lo: Tick::new(100),
            hi: Tick::new(501),
        })
    );
    // 순서가 바뀌어도 같다
    assert_eq!(band_between(b, a, 4), band_between(a, b, 4));
    // 폭 0(세로로만 끎)은 한 틱
    let c = Anchor {
        tick: 3840.0,
        row: 0.0,
    };
    let d = Anchor {
        tick: 3840.0,
        row: 1.0,
    };
    let band = band_between(c, d, 4).unwrap();
    assert_eq!((band.lo, band.hi), (Tick::new(3840), Tick::new(3841)));
    // 행은 트랙 수 안으로 자른다
    let far = Anchor {
        tick: 0.0,
        row: 9.0,
    };
    assert_eq!(band_between(c, far, 2).unwrap().bottom, 1);
    // 트랙이 없으면 없다
    assert_eq!(band_between(c, d, 0), None);
}

#[test]
fn band_selection_takes_every_overlapping_clip_across_tracks() {
    // 트랙 0: [0, 1마디), [2, 3마디). 트랙 1: [1, 2마디). 트랙 2: [0, 4마디)
    let p = project(&[&[(0, BAR), (2 * BAR, BAR)], &[(BAR, BAR)], &[(0, 4 * BAR)]]);
    let t: Vec<(TrackId, Vec<ClipId>)> = p.tracks().iter().map(|t| (t.id(), ids(t))).collect();
    // 행 0–1, 틱 [1마디 − 1, 2마디 + 1): 트랙 0의 첫 클립(끝이 1마디 > lo), 둘째(시작 2마디 < hi), 트랙 1 클립
    let sel = band_selection(
        &p,
        Band {
            top: 0,
            bottom: 1,
            lo: Tick::new(BAR - 1),
            hi: Tick::new(2 * BAR + 1),
        },
    );
    let got: Vec<_> = sel.iter().collect();
    let mut want = vec![
        (t[0].0, t[0].1[0]),
        (t[0].0, t[0].1[1]),
        (t[1].0, t[1].1[0]),
    ];
    want.sort();
    let mut got_sorted = got.clone();
    got_sorted.sort();
    assert_eq!(got_sorted, want);
    // 반열린 구간: [1마디, 2마디)는 트랙 0 첫 클립(끝 = 1마디)과 둘째(시작 = 2마디)를 고르지 않는다
    let sel = band_selection(
        &p,
        Band {
            top: 0,
            bottom: 2,
            lo: Tick::new(BAR),
            hi: Tick::new(2 * BAR),
        },
    );
    let mut got: Vec<_> = sel.iter().collect();
    got.sort();
    let mut want = vec![(t[1].0, t[1].1[0]), (t[2].0, t[2].1[0])];
    want.sort();
    assert_eq!(got, want);
}

#[test]
fn clips_in_range_and_clip_at() {
    let t = track(&[(0, BAR), (2 * BAR, BAR), (4 * BAR, BAR)]);
    let id = ids(&t);
    assert_eq!(clip_at(&t, Tick::new(0)), Some(id[0]));
    assert_eq!(clip_at(&t, Tick::new(BAR - 1)), Some(id[0]));
    assert_eq!(clip_at(&t, Tick::new(BAR)), None);
    assert_eq!(clip_at(&t, Tick::new(2 * BAR)), Some(id[1]));
    assert_eq!(clips_in_range(&t, 0, 2 * BAR), vec![id[0]]);
    assert_eq!(clips_in_range(&t, BAR - 1, 2 * BAR + 1), vec![id[0], id[1]]);
    assert_eq!(clips_in_range(&t, 0, 5 * BAR), id);
    assert_eq!(clips_in_range(&t, BAR, 2 * BAR), Vec::<ClipId>::new());
}

#[test]
fn new_clip_span_is_the_bar_or_the_free_gap_in_it() {
    let meter = MeterMap::default();
    // 빈 트랙: 누른 틱이 든 마디 전체
    let empty = track(&[]);
    assert_eq!(
        new_clip_span(&meter, &empty, Tick::new(BAR + 100)),
        Some((Tick::new(BAR), BAR))
    );
    // 앞 클립이 [0, 1.5마디), 뒤 클립이 [1.75마디, …): 마디 1 안의 빈 구간 [1.5마디, 1.75마디)
    let t = track(&[(0, BAR + 2 * QUARTER), (BAR + 3 * QUARTER, BAR)]);
    assert_eq!(
        new_clip_span(&meter, &t, Tick::new(BAR + 2 * QUARTER + 10)),
        Some((Tick::new(BAR + 2 * QUARTER), QUARTER))
    );
    // 클립 안이면 없다
    assert_eq!(new_clip_span(&meter, &t, Tick::new(10)), None);
    // 박자표가 바뀐 마디: 3/4 마디 1은 [3/4 한 마디)
    let mut meter = MeterMap::default();
    meter.set(Tick::ZERO, TimeSignature::new(3, 4).unwrap());
    assert_eq!(
        new_clip_span(&meter, &empty, Tick::new(3 * QUARTER + 5)),
        Some((Tick::new(3 * QUARTER), 3 * QUARTER))
    );
}

/// 임의 클립 배치(트랙 3개, 트랙마다 마디 단위 클립 몇 개).
fn layout() -> impl Strategy<Value = Vec<Vec<(u64, u64)>>> {
    prop::collection::vec(
        prop::collection::btree_set(0u64..12, 0..5).prop_map(|bars| {
            // 마디 b에서 시작해 1마디 길이(겹치지 않는다)
            bars.into_iter().map(|b| (b * BAR, BAR)).collect()
        }),
        3,
    )
}

proptest! {
    #[test]
    fn band_rect_and_selection_are_independent_of_gpui(
        clips in layout(),
        x0 in -50f32..900.0, y0 in -20f32..300.0,
        x1 in -50f32..900.0, y1 in -20f32..300.0,
    ) {
        let refs: Vec<&[(u64, u64)]> = clips.iter().map(Vec::as_slice).collect();
        let p = project(&refs);
        let vp = viewport();
        let rows = p.tracks().len();
        let a = anchor_at(&vp, (x0, y0));
        let b = anchor_at(&vp, (x1, y1));
        // 두 점이 모두 트랙 아래면 직사각형이 어느 트랙에도 닿지 않는다(리뷰 2 지적 3)
        let Some(band) = band_between(a, b, rows) else {
            prop_assert!(a.row.min(b.row) >= rows as f32);
            return Ok(());
        };
        let sel = band_selection(&p, band);
        for (row, t) in p.tracks().iter().enumerate() {
            for (id, c) in t.clips() {
                let inside = (band.top..=band.bottom).contains(&row)
                    && c.start() < band.hi
                    && c.end() > band.lo.get();
                prop_assert_eq!(sel.contains(t.id(), id), inside);
            }
        }
    }
}
