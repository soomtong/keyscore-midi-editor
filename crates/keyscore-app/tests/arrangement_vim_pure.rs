//! S4-T2d 순수 계산(`arrangement::vim`): 오퍼레이터 + 모션의 클립 범위, 텍스트 객체, 비주얼 선택. 규칙은 결정
//! `docs/decisions/2026-12-11-s4-t2-clip-operations.md` 6절 2·5·6.

use keyscore_app::arrangement::ClipSelection;
use keyscore_app::arrangement::vim::{motion_clips, object_clips, visual_clips};
use keyscore_app::pianoroll::vim::{Reach, TextObject, VisualKind};
use keyscore_core::arrange::ClipRef;
use keyscore_core::{Channel, Clip, Project, Tick, Track, TrackColor, TrackId};
use proptest::prelude::*;

const BAR: u64 = 3840;
const NONE: [(usize, u64); 0] = [];

/// 트랙마다 클립들의 (시작, 길이).
fn project(tracks: &[&[(u64, u64)]]) -> Project {
    let mut project = Project::new();
    for (i, clips) in tracks.iter().enumerate() {
        let mut t = Track::new(
            format!("T{i}"),
            Channel::new(1).unwrap(),
            TrackColor::new(0).unwrap(),
        );
        for &(s, l) in *clips {
            t.insert_clip(Clip::new(Tick::new(s), l).unwrap()).unwrap();
        }
        project.push_track(t).unwrap();
    }
    project
}

/// T0: A [0, 1마디) B [1, 2마디) C [3, 4마디). T1: [반 마디, 1.5마디). T2: [2, 3마디).
fn fixture() -> Project {
    project(&[
        &[(0, BAR), (BAR, BAR), (3 * BAR, BAR)],
        &[(BAR / 2, BAR)],
        &[(2 * BAR, BAR)],
    ])
}

fn track(p: &Project, i: usize) -> TrackId {
    p.tracks()[i].id()
}

/// 클립 목록을 (트랙 번호, 시작)으로.
fn starts(p: &Project, clips: &[ClipRef]) -> Vec<(usize, u64)> {
    let mut out: Vec<(usize, u64)> = clips
        .iter()
        .map(|&(t, c)| {
            let i = p.track_index(t).unwrap();
            (i, p.tracks()[i].clip(c).unwrap().start().get())
        })
        .collect();
    out.sort_unstable();
    out
}

fn selection_starts(p: &Project, s: &ClipSelection) -> Vec<(usize, u64)> {
    starts(p, &s.iter().collect::<Vec<_>>())
}

fn t(tick: u64) -> Tick {
    Tick::new(tick)
}

// ---------- 모션 범위 ----------

#[test]
fn motion_clips_exclusive_range_takes_overlapping_clips_on_track() {
    let p = fixture();
    let t0 = track(&p, 0);
    // `d l`: 클립 가운데에서 다음 경계까지 = 커서 클립
    let got = motion_clips(&p, t0, t(1000), t(BAR), Reach::Exclusive);
    assert_eq!(starts(&p, &got), vec![(0, 0)]);
    // `d b`: 뒤로 간 모션도 [앞, 뒤)
    let got = motion_clips(&p, t0, t(BAR), t(0), Reach::Exclusive);
    assert_eq!(starts(&p, &got), vec![(0, 0)]);
    // 여러 클립
    let got = motion_clips(&p, t0, t(1000), t(3 * BAR), Reach::Exclusive);
    assert_eq!(starts(&p, &got), vec![(0, 0), (0, BAR)]);
}

#[test]
fn motion_clips_empty_range_or_gap_has_no_target() {
    let p = fixture();
    let t0 = track(&p, 0);
    assert_eq!(
        starts(&p, &motion_clips(&p, t0, t(500), t(500), Reach::Exclusive)),
        NONE
    );
    assert_eq!(
        starts(
            &p,
            &motion_clips(&p, t0, t(2 * BAR), t(3 * BAR), Reach::Exclusive)
        ),
        NONE
    );
    assert_eq!(
        starts(
            &p,
            &motion_clips(&p, t0, t(2 * BAR), t(2 * BAR + 10), Reach::Inclusive)
        ),
        NONE
    );
}

#[test]
fn motion_clips_inclusive_range_takes_clip_at_destination() {
    let p = fixture();
    let t0 = track(&p, 0);
    let got = motion_clips(&p, t0, t(1000), t(BAR), Reach::Inclusive);
    assert_eq!(starts(&p, &got), vec![(0, 0), (0, BAR)]);
    // 같은 칸이어도 포함이면 그 칸을 품은 클립
    let got = motion_clips(&p, t0, t(BAR + 5), t(BAR + 5), Reach::Inclusive);
    assert_eq!(starts(&p, &got), vec![(0, BAR)]);
    // 클립 처음·끝까지 모션도 포함 범위로 본다
    let got = motion_clips(&p, t0, t(BAR + 5), t(BAR), Reach::FromClipStart);
    assert_eq!(starts(&p, &got), vec![(0, BAR)]);
    let got = motion_clips(&p, t0, t(BAR + 5), t(2 * BAR - 960), Reach::ToClipEnd);
    assert_eq!(starts(&p, &got), vec![(0, BAR)]);
}

#[test]
fn motion_clips_pitch_reach_and_other_tracks_are_excluded() {
    let p = fixture();
    assert_eq!(
        starts(
            &p,
            &motion_clips(&p, track(&p, 0), t(0), t(BAR), Reach::Pitch)
        ),
        NONE
    );
    // T1의 클립은 T0 범위에 들지 않는다
    let got = motion_clips(&p, track(&p, 1), t(0), t(4 * BAR), Reach::Exclusive);
    assert_eq!(starts(&p, &got), vec![(1, BAR / 2)]);
}

// ---------- 텍스트 객체 ----------

#[test]
fn object_clips_around_clip_is_cursor_clip() {
    let p = fixture();
    let t0 = track(&p, 0);
    let got = object_clips(&p, t0, t(1000), TextObject::AroundClip).unwrap();
    assert_eq!(starts(&p, &got), vec![(0, 0)]);
    let got = object_clips(&p, t0, t(2 * BAR + 100), TextObject::AroundClip).unwrap();
    assert_eq!(starts(&p, &got), NONE);
}

#[test]
fn object_clips_inner_bar_takes_clips_overlapping_bar() {
    let p = fixture();
    // 마디 1 = [1, 2마디)
    let got = object_clips(&p, track(&p, 1), t(BAR + 100), TextObject::InnerBar).unwrap();
    assert_eq!(starts(&p, &got), vec![(1, BAR / 2)]);
    let got = object_clips(&p, track(&p, 0), t(BAR + 100), TextObject::InnerBar).unwrap();
    assert_eq!(starts(&p, &got), vec![(0, BAR)]);
    // 클립 없는 마디
    let got = object_clips(&p, track(&p, 0), t(2 * BAR + 100), TextObject::InnerBar).unwrap();
    assert_eq!(starts(&p, &got), NONE);
}

#[test]
fn object_clips_inner_note_is_none() {
    let p = fixture();
    assert!(object_clips(&p, track(&p, 0), t(0), TextObject::InnerNote).is_none());
}

// ---------- 비주얼 ----------

#[test]
fn visual_clips_char_on_one_track_is_inclusive_tick_range() {
    let p = fixture();
    let got = visual_clips(&p, (0, t(1000)), (0, t(BAR)), VisualKind::Note);
    assert_eq!(selection_starts(&p, &got), vec![(0, 0), (0, BAR)]);
    // 기준이 커서보다 뒤여도 같다
    let back = visual_clips(&p, (0, t(BAR)), (0, t(1000)), VisualKind::Note);
    assert_eq!(got, back);
}

#[test]
fn visual_clips_char_across_tracks_reads_tracks_as_lines() {
    let p = fixture();
    // 첫 줄(T0)은 기준 틱부터 끝까지 = C, 사이 줄(T1)은 전부, 마지막 줄(T2)은 처음부터 커서 틱까지(포함)
    let want = vec![(0, 3 * BAR), (1, BAR / 2), (2, 2 * BAR)];
    let got = visual_clips(&p, (0, t(3 * BAR + 100)), (2, t(2 * BAR)), VisualKind::Note);
    assert_eq!(selection_starts(&p, &got), want);
    let back = visual_clips(&p, (2, t(2 * BAR)), (0, t(3 * BAR + 100)), VisualKind::Note);
    assert_eq!(selection_starts(&p, &back), want);
    // 마지막 줄의 커서 틱이 클립 앞이면 그 클립은 들지 않는다
    let got = visual_clips(&p, (0, t(3 * BAR + 100)), (2, t(BAR)), VisualKind::Note);
    assert_eq!(selection_starts(&p, &got), vec![(0, 3 * BAR), (1, BAR / 2)]);
}

#[test]
fn visual_clips_line_takes_whole_tracks() {
    let p = fixture();
    let got = visual_clips(&p, (1, t(BAR)), (0, t(BAR)), VisualKind::Time);
    assert_eq!(
        selection_starts(&p, &got),
        vec![(0, 0), (0, BAR), (0, 3 * BAR), (1, BAR / 2)]
    );
}

#[test]
fn visual_clips_block_is_rectangle_with_end_tick() {
    let p = fixture();
    let got = visual_clips(&p, (1, t(BAR)), (2, t(2 * BAR)), VisualKind::Block);
    assert_eq!(selection_starts(&p, &got), vec![(1, BAR / 2), (2, 2 * BAR)]);
    // 같은 틱이면 그 틱을 품은 클립
    let got = visual_clips(&p, (0, t(10)), (0, t(10)), VisualKind::Block);
    assert_eq!(selection_starts(&p, &got), vec![(0, 0)]);
}

#[test]
fn visual_clips_rows_past_last_track_are_ignored() {
    let p = fixture();
    let got = visual_clips(&p, (2, t(0)), (9, t(0)), VisualKind::Time);
    assert_eq!(selection_starts(&p, &got), vec![(2, 2 * BAR)]);
}

// ---------- 속성 ----------

/// 트랙 1–4개, 트랙마다 (빈 틈, 길이) 0–5개.
fn arb_project() -> impl Strategy<Value = Project> {
    prop::collection::vec(
        prop::collection::vec((0u64..3 * BAR, 1u64..2 * BAR), 0..5),
        1..5,
    )
    .prop_map(|tracks| {
        let laid: Vec<Vec<(u64, u64)>> = tracks
            .into_iter()
            .map(|clips| {
                let mut at = 0;
                clips
                    .into_iter()
                    .map(|(gap, len)| {
                        let s = at + gap;
                        at = s + len;
                        (s, len)
                    })
                    .collect()
            })
            .collect();
        let refs: Vec<&[(u64, u64)]> = laid.iter().map(Vec::as_slice).collect();
        project(&refs)
    })
}

fn arb_spot() -> impl Strategy<Value = (usize, Tick)> {
    (0usize..5, 0u64..20 * BAR).prop_map(|(r, tick)| (r, Tick::new(tick)))
}

proptest! {
    #[test]
    fn visual_clips_char_is_subset_of_line_and_block_covers_band(
        p in arb_project(),
        a in arb_spot(),
        b in arb_spot(),
    ) {
        let char = visual_clips(&p, a, b, VisualKind::Note);
        let line = visual_clips(&p, a, b, VisualKind::Time);
        let block = visual_clips(&p, a, b, VisualKind::Block);
        let (lo, hi) = (a.0.min(b.0), a.0.max(b.0));
        for (track, clip) in line.iter() {
            let i = p.track_index(track).unwrap();
            prop_assert!((lo..=hi).contains(&i));
            prop_assert!(p.tracks()[i].clip(clip).is_some());
        }
        for (track, clip) in char.iter().chain(block.iter()) {
            prop_assert!(line.contains(track, clip));
        }
        if a.0 == b.0 {
            prop_assert_eq!(&char, &block);
        }
        // 대칭: 기준과 커서를 바꿔도 같다
        prop_assert_eq!(&char, &visual_clips(&p, b, a, VisualKind::Note));
        prop_assert_eq!(&block, &visual_clips(&p, b, a, VisualKind::Block));
    }

    #[test]
    fn motion_clips_overlap_the_range_and_stay_on_track(
        p in arb_project(),
        row in 0usize..4,
        from in 0u64..20 * BAR,
        to in 0u64..20 * BAR,
        inclusive in any::<bool>(),
    ) {
        let Some(tr) = p.tracks().get(row) else {
            return Ok(());
        };
        let reach = if inclusive { Reach::Inclusive } else { Reach::Exclusive };
        let got = motion_clips(&p, tr.id(), t(from), t(to), reach);
        let lo = from.min(to);
        let hi = if inclusive { from.max(to) + 1 } else { from.max(to) };
        for (id, c) in tr.clips() {
            let overlaps = c.start().get() < hi && c.end() > lo;
            prop_assert_eq!(got.contains(&(tr.id(), id)), overlaps);
        }
        prop_assert!(got.iter().all(|&(t, _)| t == tr.id()));
    }
}
