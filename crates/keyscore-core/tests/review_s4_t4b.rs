//! S4-T4b 적대적 리뷰 1회차(core). `Edit::MoveClips`의 원자성·되돌림과 `plan_drag_move`가 「대상을 뺀 트랙에서
//! 붙여넣기 밀기 규칙」(결정 `2026-12-15-s4-t4-clip-mouse.md` 5절 7)과 같은지를 깨뜨려 본다. `obs_`는 지금 동작을
//! 고정하는 관찰 시험이다.
#![allow(clippy::many_single_char_names, clippy::single_match_else)]

use keyscore_core::arrange::{self, ClipRef};
use keyscore_core::{
    Channel, Clip, ClipMove, Document, Edit, Note, Pitch, Project, Tick, Track, TrackColor,
    TrackId, Velocity,
};
use proptest::prelude::*;

const BAR: u64 = 3840;
const LIMIT: usize = 64 * 1024 * 1024;

fn note(start: u64, length: u32, pitch: u8) -> Note {
    Note::new(
        Tick::new(start),
        length,
        Pitch::new(pitch).unwrap(),
        Velocity::new(100 << 9),
    )
    .unwrap()
}

fn project(clips: &[(usize, u64, u64)]) -> Project {
    let mut p = Project::new();
    for ch in [1, 1, 2] {
        p.push_track(Track::new(
            "t",
            Channel::new(ch).unwrap(),
            TrackColor::new(0).unwrap(),
        ))
        .unwrap();
    }
    for &(t, start, length) in clips {
        let mut c = Clip::new(Tick::new(start), length).unwrap();
        c.insert_note(note(0, 1, 60)).unwrap();
        let _ = p.track_mut(t).unwrap().insert_clip(c);
    }
    p
}

fn tid(p: &Project, t: usize) -> TrackId {
    p.tracks()[t].id()
}

fn cref(p: &Project, t: usize, k: usize) -> ClipRef {
    (tid(p, t), p.tracks()[t].clips().nth(k).unwrap().0)
}

fn applied(p: &Project, edits: Vec<Edit>) -> Project {
    let mut d = Document::new(p.clone(), LIMIT).unwrap();
    d.apply(edits, None).expect("계획한 편집은 적용된다");
    d.into_project()
}

fn layout(p: &Project) -> Vec<Vec<(u64, u64)>> {
    p.tracks()
        .iter()
        .map(|t| {
            t.clips()
                .map(|(_, c)| (c.start().get(), c.length()))
                .collect()
        })
        .collect()
}

fn all_refs(p: &Project) -> Vec<ClipRef> {
    p.tracks()
        .iter()
        .flat_map(|t| t.clips().map(move |(id, _)| (t.id(), id)))
        .collect()
}

fn no_overlap(p: &Project) -> bool {
    p.tracks().iter().all(|t| {
        let clips: Vec<(u64, u64)> = t.clips().map(|(_, c)| (c.start().get(), c.end())).collect();
        clips.windows(2).all(|w| w[0].1 <= w[1].0)
    })
}

fn clip_spec() -> impl Strategy<Value = (usize, u64, u64)> {
    (
        0..3usize,
        prop_oneof![3 => (0..24u64).prop_map(|h| h * BAR / 2), 1 => 0..12 * BAR],
        prop_oneof![3 => (1..6u64).prop_map(|h| h * BAR / 2), 1 => 1..3 * BAR],
    )
}

fn pick(all: &[ClipRef], mask: u32) -> Vec<ClipRef> {
    all.iter()
        .enumerate()
        .filter(|(i, _)| mask & (1 << (i % 32)) != 0)
        .map(|(_, r)| *r)
        .collect()
}

// ---------- MoveClips ----------

/// 숨김 꼬리(끝 뒤 노트)는 길이보다 길다. 길이만 맞는 자리로 옮기면 꼬리의 절대 끝이 u64를 넘는다.
#[test]
fn move_clips_hidden_tail_overflow_is_rejected_and_project_unchanged() {
    let p = project(&[(0, 0, BAR), (1, 0, BAR)]);
    let a = cref(&p, 0, 0);
    let c = cref(&p, 1, 0);
    let p = applied(
        &p,
        vec![
            Edit::InsertNote {
                track: a.0,
                clip: a.1,
                note: note(3000, 240, 64),
            },
            Edit::SetClipBounds {
                track: a.0,
                id: a.1,
                start: Tick::ZERO,
                length: BAR / 2,
            },
        ],
    );
    let hidden = p
        .track(a.0)
        .unwrap()
        .clip(a.1)
        .unwrap()
        .hidden_after()
        .len();
    assert!(hidden > 0);
    let mut d = Document::new(p.clone(), LIMIT).unwrap();
    let undo = d.undo_len();
    let moves = vec![
        // 첫 이동(C)은 그 자체로 된다
        ClipMove {
            from: c.0,
            id: c.1,
            to: c.0,
            start: Tick::new(8 * BAR),
        },
        // 길이(BAR/2)는 들어가지만 꼬리(3240)는 넘친다
        ClipMove {
            from: a.0,
            id: a.1,
            to: c.0,
            start: Tick::new(u64::MAX - BAR / 2),
        },
    ];
    assert!(d.apply(vec![Edit::MoveClips { moves }], None).is_err());
    assert_eq!(d.project(), &p);
    assert_eq!(d.undo_len(), undo);
}

/// 같은 묶음 안에서 `MoveClips` 뒤의 편집이 실패하면 `MoveClips`도 되돌려진다(히스토리 묶음의 원자성).
#[test]
fn move_clips_followed_by_failing_edit_rolls_back_whole_batch() {
    let p = project(&[(0, 0, BAR), (0, BAR, BAR), (1, 0, BAR)]);
    let (a, b, c) = (cref(&p, 0, 0), cref(&p, 0, 1), cref(&p, 1, 0));
    let mut d = Document::new(p.clone(), LIMIT).unwrap();
    let r = d.apply(
        vec![
            Edit::MoveClips {
                moves: vec![
                    ClipMove {
                        from: a.0,
                        id: a.1,
                        to: a.0,
                        start: Tick::new(BAR),
                    },
                    ClipMove {
                        from: b.0,
                        id: b.1,
                        to: b.0,
                        start: Tick::ZERO,
                    },
                ],
            },
            // C를 A 자리(BAR)에 겹치게
            Edit::MoveClipToTrack {
                from: c.0,
                id: c.1,
                to: a.0,
                start: Tick::new(BAR),
            },
        ],
        None,
    );
    assert!(r.is_err());
    assert_eq!(d.project(), &p);
}

/// 빈 묶음은 프로젝트를 바꾸지 않지만 undo 단위를 하나 쌓는다(redo도 비운다). 앱은 빈 묶음을 보내지 않는다.
#[test]
fn obs_empty_move_clips_pushes_an_undo_unit() {
    let p = project(&[(0, 0, BAR)]);
    let mut d = Document::new(p.clone(), LIMIT).unwrap();
    d.apply(vec![Edit::MoveClips { moves: Vec::new() }], None)
        .unwrap();
    assert_eq!(d.project(), &p);
    assert_eq!(d.undo_len(), 1);
}

proptest! {
    /// 임의 이동 묶음(엉뚱한 출발 트랙·겹침·자리 바꾸기 포함): 성공하면 겹침이 없고 클립 수·id·내용이 같으며
    /// undo가 처음으로, redo가 결과로 돌린다. 실패하면 프로젝트와 undo 길이가 그대로다.
    #[test]
    fn move_clips_random_batches_are_atomic_and_reversible(
        specs in prop::collection::vec(clip_spec(), 1..10),
        raw in prop::collection::vec((0..16usize, 0..3usize, 0..3usize, 0..24u64, any::<bool>()), 1..6),
    ) {
        let p = project(&specs);
        let all = all_refs(&p);
        prop_assume!(!all.is_empty());
        let moves: Vec<ClipMove> = raw
            .iter()
            .map(|&(k, to, wrong, half, lie)| {
                let (from, id) = all[k % all.len()];
                ClipMove {
                    from: if lie { tid(&p, wrong) } else { from },
                    id,
                    to: tid(&p, to),
                    start: Tick::new(half * BAR / 2),
                }
            })
            .collect();
        let mut d = Document::new(p.clone(), LIMIT).unwrap();
        match d.apply(vec![Edit::MoveClips { moves: moves.clone() }], None) {
            Ok(()) => {
                let q = d.project().clone();
                prop_assert!(no_overlap(&q));
                prop_assert_eq!(all_refs(&q).len(), all.len());
                for m in &moves {
                    let c = q.track(m.to).unwrap().clip(m.id);
                    prop_assert!(c.is_some(), "{:?}", m);
                    prop_assert_eq!(c.unwrap().start(), m.start);
                    let before = p.track(m.from).unwrap().clip(m.id).unwrap();
                    prop_assert_eq!(c.unwrap().notes(), before.notes());
                    prop_assert_eq!(c.unwrap().length(), before.length());
                }
                prop_assert!(d.undo().unwrap());
                prop_assert_eq!(d.project(), &p);
                prop_assert!(d.redo().unwrap());
                prop_assert_eq!(d.project(), &q);
            }
            Err(_) => {
                prop_assert_eq!(d.project(), &p);
                prop_assert_eq!(d.undo_len(), 0);
            }
        }
    }

    /// 본체 이동 = 대상을 뺀 프로젝트에 대상 사본을 붙여넣기 규칙(`plan_place`)으로 놓기(결정 5절 7). 두 결과의
    /// 배치가 같고, 한쪽만 거부되지 않는다.
    #[test]
    fn drag_move_equals_paste_rule_on_project_without_targets(
        specs in prop::collection::vec(clip_spec(), 1..10),
        mask in any::<u32>(),
        dt in -8i64..8,
        dtrack in -2i64..3,
        fine in any::<bool>(),
    ) {
        let p = project(&specs);
        let targets = pick(&all_refs(&p), mask);
        if targets.is_empty() {
            return Ok(());
        }
        let dt = if fine { dt * 97 } else { dt * i64::try_from(BAR / 2).unwrap() };
        let mut rest = p.clone();
        let mut items = Vec::new();
        let mut in_range = true;
        for &(t, id) in &targets {
            let index = p.track_index(t).unwrap();
            let clip = p.track(t).unwrap().clip(id).unwrap().clone();
            rest.track_mut(index).unwrap().remove_clip(id).unwrap();
            let to = i64::try_from(index).unwrap() + dtrack;
            let start = i128::from(clip.start().get()) + i128::from(dt);
            if !(0..3).contains(&to) || start < 0 {
                in_range = false;
                continue;
            }
            let to = tid(&p, usize::try_from(to).unwrap());
            items.push((to, clip.relocated(Tick::new(u64::try_from(start).unwrap())).unwrap()));
        }
        let moved = arrange::plan_drag_move(&p, &targets, dt, dtrack);
        if !in_range {
            prop_assert!(moved.is_err());
            return Ok(());
        }
        let pasted = arrange::plan_place(&rest, items);
        prop_assert_eq!(moved.is_ok(), pasted.is_ok(), "{:?} / {:?}", moved, pasted);
        // 범위 안의 작은 이동은 거부될 까닭이 없다(넘침도 없다)
        prop_assert!(moved.is_ok(), "{:?}", moved);
        let q1 = applied(&p, moved.unwrap().edits);
        let q2 = applied(&rest, pasted.unwrap().0);
        prop_assert_eq!(layout(&q1), layout(&q2));
    }

    /// `Alt` 복제도 범위 안이면 거부되지 않고, 원래 클립은 그대로 남거나 밀릴 뿐 사라지지 않는다.
    #[test]
    fn drag_copy_in_range_never_fails_and_keeps_originals(
        specs in prop::collection::vec(clip_spec(), 1..10),
        mask in any::<u32>(),
        dt in -8i64..8,
        dtrack in -2i64..3,
    ) {
        let p = project(&specs);
        let all = all_refs(&p);
        let targets = pick(&all, mask);
        if targets.is_empty() {
            return Ok(());
        }
        let dt = dt * i64::try_from(BAR / 2).unwrap();
        let ok_range = targets.iter().all(|&(t, id)| {
            let i = i64::try_from(p.track_index(t).unwrap()).unwrap() + dtrack;
            let s = i128::from(p.track(t).unwrap().clip(id).unwrap().start().get()) + i128::from(dt);
            (0..3).contains(&i) && s >= 0
        });
        if !ok_range {
            return Ok(());
        }
        let plan = arrange::plan_drag_copy(&p, &targets, dt, dtrack);
        prop_assert!(plan.is_ok(), "{:?}", plan);
        let q = applied(&p, plan.unwrap().edits);
        prop_assert!(no_overlap(&q));
        prop_assert_eq!(all_refs(&q).len(), all.len() + targets.len());
        for &(t, id) in &all {
            prop_assert!(q.track(t).unwrap().clip(id).is_some());
        }
    }
}

// ---------- 엇갈림 관찰 ----------

/// 대상 둘 사이에 대상 밖 클립 N이 있으면, 한 마디 옮길 때 N은 두 대상의 가장 늦은 끝 뒤로 밀린다(붙여넣기 규칙
/// 그대로). 겹치지 않아도 기준 자리 뒤의 대상 밖 클립은 모두 밀린다.
#[test]
fn obs_non_target_between_targets_is_pushed_past_last_target() {
    let p = project(&[(0, 0, BAR), (0, BAR, BAR), (0, 2 * BAR, BAR)]);
    let (a, c) = (cref(&p, 0, 0), cref(&p, 0, 2));
    let plan = arrange::plan_drag_move(&p, &[a, c], i64::try_from(BAR).unwrap(), 0).unwrap();
    let q = applied(&p, plan.edits);
    assert_eq!(
        layout(&q)[0],
        vec![(BAR, BAR), (3 * BAR, BAR), (4 * BAR, BAR)]
    );
}

/// 여러 트랙 대상: 기준 자리는 모든 대상의 가장 이른 시작이라, 다른 트랙에서는 놓을 자리와 겹치지 않는 대상 밖
/// 클립도 밀린다(S4-T4b 시험 `multi_selection_moves_together_across_tracks`와 같은 규칙).
#[test]
fn obs_multi_track_anchor_pushes_non_overlapping_clip_on_other_track() {
    // T0: A [0,1). T1: C [4,5), D [6,7)
    let p = project(&[(0, 0, BAR), (1, 4 * BAR, BAR), (1, 6 * BAR, BAR)]);
    let (a, d) = (cref(&p, 0, 0), cref(&p, 1, 1));
    // A, D를 한 마디 뒤로: A [1,2), D [7,8). 기준 자리 1마디 뒤인 C [4,5)는 D와 겹치지 않는다
    let plan = arrange::plan_drag_move(&p, &[a, d], i64::try_from(BAR).unwrap(), 0).unwrap();
    let q = applied(&p, plan.edits);
    assert_eq!(layout(&q)[0], vec![(BAR, BAR)]);
    assert_eq!(layout(&q)[1], vec![(7 * BAR, BAR), (8 * BAR, BAR)]);
}
