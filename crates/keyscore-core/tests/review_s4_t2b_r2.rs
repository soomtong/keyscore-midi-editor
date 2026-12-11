//! S4-T2b 적대적 리뷰 2회차 시험.
//!
//! - `obs_`: 지금 동작을 고정해 제안·관찰의 재현으로 쓰는 시험(통과)
//! - `rev_`: 깨뜨리려 했지만 못 깨뜨린 시험(통과)

use std::collections::BTreeSet;

use keyscore_core::arrange::{self, ArrangeError, ClipRef, duplicate_offset};
use keyscore_core::{
    Channel, Clip, MeterMap, ModelError, Note, Pitch, Project, Tick, TimeSignature, Track,
    TrackColor, Velocity,
};
use proptest::prelude::*;

const BAR: u64 = 3840;

fn sig(num: u8, den: u16) -> TimeSignature {
    TimeSignature::new(num, den).unwrap()
}

fn project(clips: &[(u64, u64)]) -> Project {
    let mut p = Project::new();
    p.push_track(Track::new(
        "t",
        Channel::new(1).unwrap(),
        TrackColor::new(0).unwrap(),
    ))
    .unwrap();
    for &(start, length) in clips {
        let mut c = Clip::new(Tick::new(start), length).unwrap();
        c.insert_note(
            Note::new(
                Tick::ZERO,
                10,
                Pitch::new(60).unwrap(),
                Velocity::new(100 << 9),
            )
            .unwrap(),
        )
        .unwrap();
        p.track_mut(0).unwrap().insert_clip(c).unwrap();
    }
    p
}

fn cref(p: &Project, k: usize) -> ClipRef {
    (p.tracks()[0].id(), p.tracks()[0].clips().nth(k).unwrap().0)
}

/// 박자표 맵을 `MeterMap` 내부(마디 번호 캐시)를 쓰지 않고 틱 위에서 직접 걸어 마디선을 센다. 변화는 그 틱에서
/// 새 마디를 시작하고, 변화 사이는 그 박자표의 명목 길이로 나뉜다(`MeterMap` 문서의 정의).
fn reference_bar_lines(changes: &[(Tick, TimeSignature)], limit: u64) -> BTreeSet<u64> {
    let mut lines = BTreeSet::new();
    for (i, &(at, s)) in changes.iter().enumerate() {
        let until = changes.get(i + 1).map_or(limit, |c| c.0.get());
        let mut t = at.get();
        while t < until {
            lines.insert(t);
            t += s.bar_ticks();
        }
    }
    lines
}

/// B 규칙을 참조 마디선으로 다시 계산한다.
fn reference_offset(lines: &BTreeSet<u64>, start: u64, span: u64) -> u64 {
    let line = *lines.range(..=start).next_back().unwrap();
    let next = *lines.range(start + 1..).next().unwrap();
    let bar = next - line;
    if span >= bar {
        span.div_ceil(bar) * bar
    } else {
        span
    }
}

fn meter_strategy() -> impl Strategy<Value = Vec<(Tick, TimeSignature)>> {
    let sig_strategy = prop_oneof![
        Just(sig(4, 4)),
        Just(sig(3, 4)),
        Just(sig(7, 8)),
        Just(sig(5, 16)),
        Just(sig(1, 256)),
        Just(sig(13, 8)),
    ];
    // 변화 틱: 마디선 위, 마디 중간, 1틱 차이로 붙은 것이 모두 나오도록 작은 범위와 반 마디 단위를 섞는다.
    let tick = prop_oneof![
        2 => (1..16u64).prop_map(|h| h * BAR / 2),
        2 => 1..8 * BAR,
        1 => 1..64u64,
    ];
    (
        sig_strategy.clone(),
        prop::collection::vec((tick, sig_strategy), 0..6),
    )
        .prop_map(|(first, rest)| {
            let mut v = vec![(Tick::ZERO, first)];
            v.extend(rest.into_iter().map(|(t, s)| (Tick::new(t), s)));
            let map = MeterMap::from_changes(first, v);
            map.changes().collect()
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    /// 새 `duplicate_offset`(실제 마디 길이)이 틱 위에서 직접 센 마디선과 모든 경계에서 맞는다: 시작이 마디선,
    /// 변화 틱, 변화 1틱 앞, 짧은 마디 안, 1틱 마디, x/256.
    #[test]
    fn rev_duplicate_offset_matches_walked_bar_lines(
        changes in meter_strategy(),
        start_pick in 0..12 * BAR,
        edge in 0..3u8,
        span in 1..6 * BAR,
    ) {
        let meter = MeterMap::from_changes(sig(4, 4), changes.clone());
        let lines = reference_bar_lines(&changes, 40 * BAR);
        // 시작을 변화 틱이나 그 1틱 앞으로 끌어당기는 경우도 만든다.
        let change = changes[usize::try_from(start_pick).unwrap() % changes.len()].0.get();
        let start = match edge {
            1 => change,
            2 => change.saturating_sub(1),
            _ => start_pick,
        };
        let offset = duplicate_offset(&meter, Tick::new(start), start + span);
        prop_assert_eq!(offset, reference_offset(&lines, start, span));
    }

    /// u64 끝 근처의 시작과 끝에서도 패닉 없이 값을 돌려주고 폭보다 작지 않다(넘치면 포화).
    #[test]
    fn rev_duplicate_offset_u64_edge_does_not_panic(
        changes in meter_strategy(),
        back in 0..20_000u64,
        span in 0..20_000u64,
    ) {
        let mut meter = MeterMap::from_changes(sig(4, 4), changes);
        meter.set(Tick::new(u64::MAX - 5_000), sig(3, 4));
        let start = u64::MAX - back;
        let end = start.saturating_add(span);
        let offset = duplicate_offset(&meter, Tick::new(start), end);
        prop_assert!(offset >= (end - start).max(1));
    }
}

/// 짧은 마디 하나만 고른 복제는 사본이 변화 틱(마디선)에 붙는다(수정이 고친 대표 사례). 그런데 가장 흔한 짧은
/// 마디인 「못갖춘마디(짧은 마디) + 다음 3/4 마디 전체」를 고르면 폭 4800이 1920의 배수 5760으로 올라가 3/4
/// 마디 한가운데(4800 + 960)에 놓인다. 수정 전(명목 3840)에는 7680으로 마디선이었다. 수정이 이 경우를
/// 나빠지게 했다(제안 1).
#[test]
fn obs_duplicate_of_pickup_and_full_bar_lands_mid_bar() {
    let mut p = project(&[(0, 1920)]);
    p.meter_map_mut().set(Tick::new(1920), sig(3, 4));
    let (_, placed) = arrange::plan_duplicate(&p, &[cref(&p, 0)]).unwrap();
    assert_eq!(placed[0].start, Tick::new(1920));
    let mut q = project(&[(0, 1920), (1920, 2880)]);
    q.meter_map_mut().set(Tick::new(1920), sig(3, 4));
    let (_, placed) = arrange::plan_duplicate(&q, &[cref(&q, 0), cref(&q, 1)]).unwrap();
    assert_eq!(placed[0].start, Tick::new(5760));
    // 마디선은 1920, 4800, 7680. 「두 마디 뒤」는 4800, 명목 길이로는 7680
    let line = arrange::prev_bar_line(q.meter_map(), Tick::new(5761)).unwrap();
    assert_eq!(line, Tick::new(4800));
}

/// 짧은 마디 길이의 배수는 변화 뒤의 마디선과 거의 맞지 않는다. 짧은 마디에서 B의 올림이 일어나려면 폭이 짧은
/// 마디 이상이어야 하므로 선택은 반드시 변화를 걸치고, 사본 시작은 변화 뒤 마디 길이가 짧은 마디의 배수가
/// 아니면 마디선 밖에 놓인다. 결정 4절 5 보완 글과는 맞는다(제안 1).
#[test]
fn obs_truncated_bar_multiple_lands_off_bar_line() {
    // 4/4에서 1000에 4/4로 다시(SMF의 마디 중간 변화). 마디 0 = [0, 1000), 이후 마디선 1000 + 3840k
    let mut p = project(&[(0, 4780)]);
    p.meter_map_mut().set(Tick::new(1000), sig(4, 4));
    let (_, placed) = arrange::plan_duplicate(&p, &[cref(&p, 0)]).unwrap();
    // 폭 4780 ≥ 1000 → 5000. 마디선은 4840이다
    assert_eq!(placed[0].start, Tick::new(5000));
    let line = arrange::prev_bar_line(p.meter_map(), Tick::new(5001)).unwrap();
    assert_eq!(line, Tick::new(4840));
}

/// `r`(누를 때마다 사본이 새 선택)을 짧은 마디에서 시작하면 첫 간격만 짧은 마디 배수로 올라가고 두 번째부터는
/// 폭 그대로라, 같은 선택을 반복하는데 간격이 3840, 2000으로 달라진다. 수정 전(명목 길이)에는 2000, 2000이었다
/// (제안 1).
#[test]
fn obs_repeat_from_truncated_bar_has_uneven_spacing() {
    let mut p = project(&[(0, 2000)]);
    p.meter_map_mut().set(Tick::new(1920), sig(3, 4));
    let (edits, first) = arrange::plan_duplicate(&p, &[cref(&p, 0)]).unwrap();
    assert_eq!(first[0].start, Tick::new(3840));
    let mut d = keyscore_core::Document::new(p.clone(), usize::MAX).unwrap();
    d.apply(edits, None).unwrap();
    let q = d.into_project();
    let copy = cref(&q, 1);
    let (_, second) = arrange::plan_duplicate(&q, &[copy]).unwrap();
    assert_eq!(second[0].start, Tick::new(5840));
}

/// 시작 트림(뒤로)에서 다음 마디선이 u64를 넘으면 이제 `TickOverflow`다. 그런데 그 마디선은 u64 너머라 클립 끝
/// (≤ `u64::MAX`)보다 반드시 뒤이고, 실제로 일어나는 일은 「클립이 없어진다」(`TooShort`)다. 시작 트림은 끝을
/// 늘리지 않으므로 넘칠 틱이 없다. 문서 주석의 Errors에도 `TickOverflow`가 없다(제안 2).
#[test]
fn obs_trim_start_at_u64_end_reports_overflow_not_too_short() {
    // 4/4 마지막 마디는 u64::MAX - 255에서 시작한다(2^64 mod 3840 = 256)
    let last_line = u64::MAX - 255;
    assert_eq!(
        arrange::prev_bar_line(&MeterMap::default(), Tick::new(u64::MAX)),
        Some(Tick::new(last_line))
    );
    let p = project(&[(last_line + 10, 100)]);
    assert_eq!(
        arrange::plan_trim_start(&p, &[cref(&p, 0)], false),
        Err(ArrangeError::Model(ModelError::TickOverflow))
    );
    // 같은 클립을 u64 끝에서 멀리 두면 같은 상황(다음 마디선 ≥ 끝)은 `TooShort`다
    let q = project(&[(10, 100)]);
    assert_eq!(
        arrange::plan_trim_start(&q, &[cref(&q, 0)], false),
        Err(ArrangeError::TooShort)
    );
}
