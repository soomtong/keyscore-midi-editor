//! S4-T2b 배치 계획 함수의 속성 시험.
//!
//! - 계획이 Ok면 적용도 Ok이고 클립 겹침이 없다. 밀기는 모든 대상에 같은 차이, 트림·분할은 노트의 절대 내용 보존
//! - 놓기는 모든 항목을 돌려준 자리에 두고 기존 클립을 잃지 않으며 트랙마다 같은 양만 민다
//! - 복제 간격의 B 규칙
//! - 계획 함수와 노트 편집·여러 편집 묶음을 섞은 수열의 전체 undo = 처음(S4-T2a 리뷰 1 제안 4)

use keyscore_core::arrange::{self, ClipRef, duplicate_offset};
use keyscore_core::{
    Channel, Clip, Document, Edit, MeterMap, Note, Pitch, Project, Tick, TimeSignature, Track,
    TrackColor, TrackId, Velocity,
};
use proptest::prelude::*;

const BAR: u64 = 3840;
const LIMIT: usize = 256 * 1024 * 1024;

fn note(start: u64, length: u32, pitch: u8) -> Note {
    Note::new(
        Tick::new(start),
        length,
        Pitch::new(pitch).unwrap(),
        Velocity::new(100 << 9),
    )
    .unwrap()
}

/// (트랙, 시작, 길이, 노트들의 (시작, 길이, 음높이)).
type ClipSpec = (usize, u64, u64, Vec<(u64, u32, u8)>);

/// (트랙, 시작, 길이, 노트들). 시작은 반 마디 단위가 많아야 마디선 경계 사례가 나온다.
fn clip_spec() -> impl Strategy<Value = ClipSpec> {
    (
        0..3usize,
        prop_oneof![3 => (0..24u64).prop_map(|h| h * BAR / 2), 1 => 0..12 * BAR],
        prop_oneof![3 => (1..6u64).prop_map(|h| h * BAR / 2), 1 => 1..3 * BAR],
        prop::collection::vec((0..3 * BAR, 1..1_000u32, 0..=127u8), 0..6),
    )
}

fn build(specs: &[ClipSpec], three_four: bool) -> Project {
    let mut p = Project::new();
    for ch in [1u8, 1, 2] {
        p.push_track(Track::new(
            "t",
            Channel::new(ch).unwrap(),
            TrackColor::new(0).unwrap(),
        ))
        .unwrap();
    }
    if three_four {
        p.meter_map_mut()
            .set(Tick::new(4 * BAR), TimeSignature::new(3, 4).unwrap());
    }
    for (t, start, length, notes) in specs {
        let mut c = Clip::new(Tick::new(*start), *length).unwrap();
        for &(s, l, pitch) in notes {
            let s = s % length;
            let l = u32::try_from(u64::from(l).min(length - s)).unwrap();
            c.insert_note(note(s, l, pitch)).unwrap();
        }
        // 겹치면 그 클립은 넣지 않는다
        let _ = p.track_mut(*t).unwrap().insert_clip(c);
    }
    p
}

fn project() -> impl Strategy<Value = Project> {
    (prop::collection::vec(clip_spec(), 0..10), any::<bool>())
        .prop_map(|(specs, three_four)| build(&specs, three_four))
}

fn all_refs(p: &Project) -> Vec<ClipRef> {
    p.tracks()
        .iter()
        .flat_map(|t| t.clips().map(move |(id, _)| (t.id(), id)))
        .collect()
}

/// `mask`로 고른 대상(비트마다 하나).
fn pick(p: &Project, mask: u32) -> Vec<ClipRef> {
    all_refs(p)
        .into_iter()
        .enumerate()
        .filter(|(i, _)| mask & (1 << (i % 32)) != 0)
        .map(|(_, r)| r)
        .collect()
}

fn apply(p: &Project, edits: Vec<Edit>) -> Result<Project, String> {
    let mut d = Document::new(p.clone(), LIMIT).unwrap();
    d.apply(edits, None).map_err(|e| e.to_string())?;
    Ok(d.into_project())
}

fn no_overlap(p: &Project) -> bool {
    p.tracks().iter().all(|t| {
        let clips: Vec<(u64, u64)> = t.clips().map(|(_, c)| (c.start().get(), c.end())).collect();
        clips.windows(2).all(|w| w[0].1 <= w[1].0)
    })
}

/// 트랙마다 (보이는 + 숨긴) 노트의 절대 위치 다중집합. 앞 노트는 부호 있는 위치.
fn content(p: &Project) -> Vec<Vec<(i128, u32, u8)>> {
    p.tracks()
        .iter()
        .map(|t| {
            let mut out = Vec::new();
            for (_, c) in t.clips() {
                let s = i128::from(c.start().get());
                for n in c.notes().iter().chain(c.hidden_after()) {
                    out.push((s + i128::from(n.start().get()), n.length(), n.pitch().get()));
                }
                for n in c.hidden_before() {
                    out.push((s - i128::from(n.start().get()), n.length(), n.pitch().get()));
                }
            }
            out.sort_unstable();
            out
        })
        .collect()
}

fn start_of(p: &Project, r: ClipRef) -> Option<u64> {
    p.track(r.0)?.clip(r.1).map(|c| c.start().get())
}

#[derive(Debug, Clone, Copy)]
enum Kind {
    Nudge(bool),
    MoveTrack(bool),
    TrimEnd(bool),
    TrimStart(bool),
    Delete,
    Split(usize, u64),
    Join,
    Duplicate,
}

fn kind() -> impl Strategy<Value = Kind> {
    prop_oneof![
        any::<bool>().prop_map(Kind::Nudge),
        any::<bool>().prop_map(Kind::MoveTrack),
        any::<bool>().prop_map(Kind::TrimEnd),
        any::<bool>().prop_map(Kind::TrimStart),
        Just(Kind::Delete),
        (0..3usize, 0..14 * BAR).prop_map(|(t, at)| Kind::Split(t, at)),
        Just(Kind::Join),
        Just(Kind::Duplicate),
    ]
}

/// 계획만 세운다(Err면 `None`).
fn plan(p: &Project, kind: Kind, targets: &[ClipRef]) -> Option<Vec<Edit>> {
    match kind {
        Kind::Nudge(later) => arrange::plan_nudge(p, targets, later).ok(),
        Kind::MoveTrack(down) => arrange::plan_move_track(p, targets, down).ok().map(|r| r.0),
        Kind::TrimEnd(longer) => arrange::plan_trim_end(p, targets, longer).ok(),
        Kind::TrimStart(earlier) => arrange::plan_trim_start(p, targets, earlier).ok(),
        Kind::Delete => arrange::plan_delete(p, targets).ok(),
        Kind::Split(t, at) => arrange::plan_split(p, p.tracks()[t].id(), Tick::new(at)).ok(),
        Kind::Join => arrange::plan_join(p, targets).ok(),
        Kind::Duplicate => arrange::plan_duplicate(p, targets).ok().map(|r| r.0),
    }
}

/// 4/4만, 마디선에서 3/4로, 마디 중간(4마디 + 1920)에서 3/4로 바뀌는 박자표 맵.
fn meter() -> impl Strategy<Value = MeterMap> {
    (0..3u8).prop_map(|kind| {
        let mut m = MeterMap::new(TimeSignature::new(4, 4).unwrap());
        match kind {
            1 => m.set(Tick::new(4 * BAR), TimeSignature::new(3, 4).unwrap()),
            2 => m.set(Tick::new(4 * BAR + 1920), TimeSignature::new(3, 4).unwrap()),
            _ => {}
        }
        m
    })
}

/// `start`가 든 마디의 실제 길이(시험 쪽 참조 계산: 다음 마디선 − 앞 마디선).
fn bar_length(m: &MeterMap, start: Tick) -> u64 {
    let next = arrange::next_bar_line(m, start).unwrap().get();
    let line = arrange::prev_bar_line(m, Tick::new(start.get() + 1))
        .unwrap()
        .get();
    next - line
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn arrange_plans_apply_cleanly_and_keep_invariants(
        p in project(),
        kind in kind(),
        mask in any::<u32>(),
    ) {
        let targets = pick(&p, mask);
        let Some(edits) = plan(&p, kind, &targets) else { return Ok(()) };
        let after = apply(&p, edits);
        prop_assert!(after.is_ok(), "{:?} 계획이 적용되지 않았다: {:?}", kind, after);
        let after = after.unwrap();
        prop_assert!(no_overlap(&after));
        match kind {
            Kind::Nudge(_) => {
                let deltas: Vec<i128> = targets
                    .iter()
                    .map(|r| i128::from(start_of(&after, *r).unwrap()) - i128::from(start_of(&p, *r).unwrap()))
                    .collect();
                prop_assert!(deltas.windows(2).all(|w| w[0] == w[1]), "{:?}", deltas);
                prop_assert!(deltas.first().is_some_and(|d| *d != 0));
            }
            Kind::TrimEnd(_) | Kind::TrimStart(_) | Kind::Split(..) => {
                prop_assert_eq!(content(&after), content(&p));
            }
            _ => {}
        }
    }

    #[test]
    fn place_keeps_existing_order_and_places_every_item(
        p in project(),
        items in prop::collection::vec((0..3usize, 0..12 * BAR, 1..3 * BAR), 1..4),
    ) {
        let items: Vec<(TrackId, Clip)> = items
            .into_iter()
            .map(|(t, s, l)| (p.tracks()[t].id(), Clip::new(Tick::new(s), l).unwrap()))
            .collect();
        let Ok((edits, placed)) = arrange::plan_place(&p, items.clone()) else { return Ok(()) };
        let after = apply(&p, edits);
        prop_assert!(after.is_ok(), "{:?}", after);
        let after = after.unwrap();
        prop_assert_eq!(placed.len(), items.len());
        // 항목끼리 상대 위치를 지킨다
        let shift = i128::from(placed[0].start.get()) - i128::from(items[0].1.start().get());
        for (pl, (t, c)) in placed.iter().zip(&items) {
            prop_assert_eq!(pl.track, *t);
            prop_assert_eq!(i128::from(pl.start.get()) - i128::from(c.start().get()), shift);
            let found = after.track(*t).unwrap().clips().any(|(_, k)| k.start() == pl.start && k.length() == c.length());
            prop_assert!(found, "놓은 자리에 클립이 없다: {:?}", pl);
        }
        // 기존 클립은 모두 남고, 트랙마다 한 가지 양만큼만(0 포함) 움직인다
        let anchor = placed.iter().map(|pl| pl.start.get()).min().unwrap();
        for t in p.tracks() {
            let new = after.track(t.id()).unwrap();
            let mut shifts = Vec::new();
            for (id, c) in t.clips() {
                let moved = new.clip(id);
                prop_assert!(moved.is_some(), "기존 클립이 사라졌다");
                let moved = moved.unwrap();
                prop_assert_eq!(moved.length(), c.length());
                let d = moved.start().get() - c.start().get();
                if c.start().get() < anchor {
                    prop_assert_eq!(d, 0, "기준 자리 앞 클립이 움직였다");
                } else {
                    shifts.push(d);
                }
            }
            prop_assert!(shifts.windows(2).all(|w| w[0] == w[1]), "{:?}", shifts);
        }
    }

    #[test]
    fn duplicate_offset_properties(m in meter(), start in 0..12 * BAR, span in 1..6 * BAR) {
        let offset = duplicate_offset(&m, Tick::new(start), start + span);
        let bar = bar_length(&m, Tick::new(start));
        prop_assert!(offset >= span);
        if span >= bar {
            prop_assert_eq!(offset % bar, 0);
            prop_assert!(offset < span + bar);
        } else {
            prop_assert_eq!(offset, span);
        }
    }

    #[test]
    fn arrange_random_sequence_with_note_edits_undo_all_restores(
        p in project(),
        steps in prop::collection::vec((kind(), any::<u32>(), 0..4u8, any::<usize>()), 0..24),
    ) {
        let start = p.clone();
        let mut d = Document::new(p, LIMIT).unwrap();
        let mut applied = 0usize;
        for (kind, mask, extra, k) in steps {
            let now = d.project().clone();
            let targets = pick(&now, mask);
            let Some(mut edits) = plan(&now, kind, &targets) else { continue };
            // 같은 묶음에 노트 편집을 섞는다(첫 대상 클립의 첫 노트). 묶음이 실패하면 문서는 그대로여야 한다
            if let Some(&(t, c)) = targets.first()
                && let Some(n) = now.track(t).and_then(|tr| tr.clip(c)).and_then(|cl| cl.notes().get(k % 4).cloned())
            {
                match extra {
                    0 => edits.insert(0, Edit::RemoveNote { track: t, clip: c, note: n }),
                    1 => edits.insert(0, Edit::ReplaceNote { track: t, clip: c, from: n.clone(), to: n.with_start(Tick::ZERO).unwrap() }),
                    2 => {
                        let length = now.track(t).unwrap().clip(c).unwrap().length();
                        edits.insert(0, Edit::ReplaceNotes { track: t, clip: c, length: length + BAR, pairs: vec![(n.clone(), n)] });
                    }
                    _ => {}
                }
            }
            if d.apply(edits, None).is_ok() {
                applied += 1;
            } else {
                prop_assert_eq!(d.project(), &now);
            }
            prop_assert!(no_overlap(d.project()));
        }
        for _ in 0..applied {
            prop_assert!(d.undo().unwrap());
        }
        prop_assert_eq!(d.project(), &start);
    }
}
