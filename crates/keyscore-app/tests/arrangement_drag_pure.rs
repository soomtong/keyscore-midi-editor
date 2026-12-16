//! S4-T4b 클립 드래그의 순수 계산(결정 `docs/decisions/2026-12-15-s4-t4-clip-mouse.md` 5절 1–6·10). GPUI 없이 돈다.

use keyscore_app::arrangement::mouse::{
    Axis, ClipDragInput, ClipShift, GhostBlock, Grip, clip_drag_shift, ghost_blocks,
    nearest_bar_line,
};
use keyscore_core::arrange;
use keyscore_core::{Channel, Clip, MeterMap, Project, Tick, TimeSignature, Track, TrackColor};
use proptest::prelude::*;

const BAR: u64 = 3840;

fn four_four() -> MeterMap {
    MeterMap::new(TimeSignature::new(4, 4).unwrap())
}

#[test]
fn nearest_bar_line_rounds_to_closer_and_ties_earlier() {
    let mut m = four_four();
    assert_eq!(nearest_bar_line(&m, Tick::new(0)), Tick::new(0));
    assert_eq!(nearest_bar_line(&m, Tick::new(BAR / 2 - 1)), Tick::new(0));
    assert_eq!(nearest_bar_line(&m, Tick::new(BAR / 2)), Tick::new(0));
    assert_eq!(nearest_bar_line(&m, Tick::new(BAR / 2 + 1)), Tick::new(BAR));
    // 3/4로 바뀐 뒤 마디 길이는 2880
    m.set(Tick::new(BAR), TimeSignature::new(3, 4).unwrap());
    assert_eq!(
        nearest_bar_line(&m, Tick::new(BAR + 1500)),
        Tick::new(BAR + 2880)
    );
    assert_eq!(nearest_bar_line(&m, Tick::new(BAR + 1440)), Tick::new(BAR));
}

fn input(m: &MeterMap, grip: Grip, ticks: f64, rows_delta: i64) -> ClipDragInput<'_> {
    // 잡은 클립 [1마디, 2마디), 대상의 가장 이른 시작 1마디, 대상 행 1–1, 트랙 3개
    ClipDragInput {
        meter: m,
        grip,
        start: BAR,
        end: 2 * BAR,
        earliest: BAR,
        rows: (1, 1),
        track_count: 3,
        ticks,
        rows_delta,
        snap: true,
        axis: None,
    }
}

#[test]
fn body_snaps_grabbed_start_and_clamps() {
    let m = four_four();
    let shift = |ticks: f64, rows: i64| clip_drag_shift(&input(&m, Grip::Body, ticks, rows));
    let bar = i64::try_from(BAR).unwrap();
    assert_eq!(shift(100.0, 0), ClipShift { time: 0, tracks: 0 });
    assert_eq!(
        shift(2000.0, 0),
        ClipShift {
            time: bar,
            tracks: 0
        }
    );
    assert_eq!(
        shift(-2000.0, 1),
        ClipShift {
            time: -bar,
            tracks: 1
        }
    );
    // 0 앞으로 가지 않는다(가장 이른 시작 1마디)
    assert_eq!(shift(-9.0 * 3840.0, 0).time, -bar);
    // 트랙 범위: 행 1에서 위로 1, 아래로 1까지
    assert_eq!(shift(0.0, 5).tracks, 1);
    assert_eq!(shift(0.0, -5).tracks, -1);
    // 스냅 없음은 반올림한 틱
    let mut raw = input(&m, Grip::Body, 100.4, 0);
    raw.snap = false;
    assert_eq!(clip_drag_shift(&raw).time, 100);
    // `Shift` 한 축
    let mut axis = input(&m, Grip::Body, 2000.0, 1);
    axis.axis = Some(Axis::Time);
    assert_eq!(
        clip_drag_shift(&axis),
        ClipShift {
            time: bar,
            tracks: 0
        }
    );
    axis.axis = Some(Axis::Pitch);
    assert_eq!(clip_drag_shift(&axis), ClipShift { time: 0, tracks: 1 });
}

#[test]
fn end_grip_keeps_end_after_start() {
    let m = four_four();
    let bar = i64::try_from(BAR).unwrap();
    let end = |ticks: f64, snap: bool| {
        let mut i = input(&m, Grip::End, ticks, 3);
        i.snap = snap;
        clip_drag_shift(&i)
    };
    // 끝 조절은 트랙을 옮기지 않는다
    assert_eq!(
        end(2000.0, true),
        ClipShift {
            time: bar,
            tracks: 0
        }
    );
    // 시작(1마디) 이하로 스냅되면 시작 뒤 첫 마디선이되 원래 끝을 넘지 않는다 → 원래 끝
    assert_eq!(end(-3000.0, true).time, 0);
    // 스냅 없음이면 시작 + 1
    assert_eq!(end(-5000.0, false).time, 1 - bar);
}

#[test]
fn start_grip_keeps_start_before_end_and_not_before_zero() {
    let m = four_four();
    let bar = i64::try_from(BAR).unwrap();
    let start = |ticks: f64, snap: bool| {
        let mut i = input(&m, Grip::Start, ticks, 0);
        i.snap = snap;
        clip_drag_shift(&i)
    };
    assert_eq!(
        start(-2000.0, true),
        ClipShift {
            time: -bar,
            tracks: 0
        }
    );
    assert_eq!(start(-9.0 * 3840.0, true).time, -bar);
    // 끝(2마디) 이상으로 스냅되면 끝 앞 마지막 마디선이되 원래 시작보다 앞으로 가지 않는다 → 원래 시작
    assert_eq!(start(3000.0, true).time, 0);
    // 스냅 없음이면 끝 − 1
    assert_eq!(start(5000.0, false).time, bar - 1);
}

fn project() -> Project {
    let mut p = Project::new();
    for i in 0..3u8 {
        p.push_track(Track::new(
            "t",
            Channel::new(i + 1).unwrap(),
            TrackColor::new(0).unwrap(),
        ))
        .unwrap();
    }
    p.track_mut(0)
        .unwrap()
        .insert_clip(Clip::new(Tick::ZERO, BAR).unwrap())
        .unwrap();
    p.track_mut(0)
        .unwrap()
        .insert_clip(Clip::new(Tick::new(BAR), BAR).unwrap())
        .unwrap();
    p
}

#[test]
fn ghost_blocks_follow_planned_edits() {
    let p = project();
    let t0 = p.tracks()[0].id();
    let a = p.tracks()[0].clips().next().unwrap().0;
    let block = |row, start, end| GhostBlock { row, start, end };
    // 이동: 옮긴 A와 밀려나는 B
    let plan = arrange::plan_drag_move(&p, &[(t0, a)], 3840, 0).unwrap();
    let mut got = ghost_blocks(&p, &plan.edits);
    got.sort_by_key(|g| (g.row, g.start));
    assert_eq!(
        got,
        vec![block(0, BAR, 2 * BAR), block(0, 2 * BAR, 3 * BAR)]
    );
    // 다른 트랙으로
    let plan = arrange::plan_drag_move(&p, &[(t0, a)], 0, 2).unwrap();
    assert_eq!(ghost_blocks(&p, &plan.edits), vec![block(2, 0, BAR)]);
    // 복제(반 마디 뒤 → A 한가운데라 A 끝으로): 사본과 밀려나는 B
    let plan = arrange::plan_drag_copy(&p, &[(t0, a)], 1920, 0).unwrap();
    let mut got = ghost_blocks(&p, &plan.edits);
    got.sort_by_key(|g| (g.row, g.start));
    assert_eq!(
        got,
        vec![block(0, BAR, 2 * BAR), block(0, 2 * BAR, 3 * BAR)]
    );
    // 조절
    let edits = arrange::plan_drag_trim(&p, &[(t0, a)], -1920, false).unwrap();
    assert_eq!(ghost_blocks(&p, &edits), vec![block(0, 0, BAR / 2)]);
}

proptest! {
    /// 본체 이동 양은 언제나 대상이 0 이상·트랙 범위 안에 있게 한다. 스냅이면 잡은 클립 새 시작은 마디선이거나
    /// 자르기 경계다.
    #[test]
    fn body_shift_stays_in_bounds(
        ticks in -40_000.0f64..40_000.0,
        rows_delta in -6i64..6,
        earliest in 0u64..4 * BAR,
        extra in 0u64..2 * BAR,
        lo in 0usize..3,
        span in 0usize..3,
        snap in any::<bool>(),
    ) {
        let m = four_four();
        let hi = (lo + span).min(2);
        let start = earliest + extra;
        let shift = clip_drag_shift(&ClipDragInput {
            meter: &m,
            grip: Grip::Body,
            start,
            end: start + BAR,
            earliest,
            rows: (lo, hi),
            track_count: 3,
            ticks,
            rows_delta,
            snap,
            axis: None,
        });
        prop_assert!(i128::from(earliest) + i128::from(shift.time) >= 0);
        let (lo, hi) = (i64::try_from(lo).unwrap(), i64::try_from(hi).unwrap());
        prop_assert!(lo + shift.tracks >= 0 && hi + shift.tracks <= 2);
        let new_start = u64::try_from(i128::from(start) + i128::from(shift.time)).unwrap();
        if snap && i128::from(earliest) + i128::from(shift.time) > 0 {
            prop_assert_eq!(new_start % BAR, 0, "마디선: {}", new_start);
        }
    }
}
