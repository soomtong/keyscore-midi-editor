//! S4-T4b 클립 드래그의 core 편집·계획(결정 `docs/decisions/2026-12-15-s4-t4-clip-mouse.md` 5절 7–9).
//!
//! - `Edit::MoveClips`: 여러 클립을 id 그대로 한 번에 옮긴다(엇갈린 자리 바꾸기, 실패 시 상태 불변, undo)
//! - `plan_drag_move`: 대상 뺀 트랙에서 붙여넣기 밀기 규칙으로 놓는다(id·숨긴 노트 유지)
//! - `plan_drag_copy`: 원래 클립도 대상 밖이다
//! - `plan_drag_trim`: 같은 양, 1틱 미만이 되는 대상은 그대로, 겹치면 거부

use keyscore_core::arrange::{self, ArrangeError, ClipRef, TrackChange};
use keyscore_core::{
    Channel, Clip, ClipMove, Document, Edit, ModelError, Note, Pitch, Project, Tick, Track,
    TrackColor, TrackId, Velocity,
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

/// 트랙 셋(채널 1, 1, 2)에 클립을 (트랙 번호, 시작, 길이)로 넣는다. 클립마다 노트 하나(시작 0).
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
        c.insert_note(note(0, 240, 60)).unwrap();
        p.track_mut(t).unwrap().insert_clip(c).unwrap();
    }
    p
}

fn tid(p: &Project, t: usize) -> TrackId {
    p.tracks()[t].id()
}

/// 트랙 `t`의 `k`번째 클립.
fn cref(p: &Project, t: usize, k: usize) -> ClipRef {
    (tid(p, t), p.tracks()[t].clips().nth(k).unwrap().0)
}

fn applied(p: &Project, edits: Vec<Edit>) -> Project {
    let mut d = Document::new(p.clone(), LIMIT).unwrap();
    d.apply(edits, None).expect("계획한 편집은 적용된다");
    d.into_project()
}

/// 트랙마다 (시작, 길이) 목록.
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

/// 클립의 (트랙 번호, 시작).
fn where_is(p: &Project, id: keyscore_core::ClipId) -> Option<(usize, u64)> {
    p.tracks()
        .iter()
        .enumerate()
        .find_map(|(i, t)| t.clip(id).map(|c| (i, c.start().get())))
}

// ---------- Edit::MoveClips ----------

#[test]
fn move_clips_swaps_adjacent_clips_and_undo_restores() {
    let p = project(&[(0, 0, BAR), (0, BAR, BAR)]);
    let (a, b) = (cref(&p, 0, 0), cref(&p, 0, 1));
    let mut d = Document::new(p.clone(), LIMIT).unwrap();
    // 차례대로 옮기면 중간 상태가 겹친다(A를 BAR로 옮길 때 B가 아직 거기 있다)
    d.apply(
        vec![Edit::MoveClips {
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
        }],
        None,
    )
    .unwrap();
    assert_eq!(where_is(d.project(), a.1), Some((0, BAR)));
    assert_eq!(where_is(d.project(), b.1), Some((0, 0)));
    assert!(d.undo().unwrap());
    assert_eq!(d.project(), &p);
}

#[test]
fn move_clips_crosses_tracks_keeping_id_and_hidden_notes() {
    let p = project(&[(0, 0, BAR), (1, 0, BAR)]);
    let (a, c) = (cref(&p, 0, 0), cref(&p, 1, 0));
    // A에 끝 뒤 노트를 두고 숨긴다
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
    assert_eq!(hidden, 1);
    // A ↔ C 트랙 바꾸기
    let q = applied(
        &p,
        vec![Edit::MoveClips {
            moves: vec![
                ClipMove {
                    from: a.0,
                    id: a.1,
                    to: c.0,
                    start: Tick::ZERO,
                },
                ClipMove {
                    from: c.0,
                    id: c.1,
                    to: a.0,
                    start: Tick::ZERO,
                },
            ],
        }],
    );
    assert_eq!(where_is(&q, a.1), Some((1, 0)));
    assert_eq!(where_is(&q, c.1), Some((0, 0)));
    assert_eq!(
        q.track(c.0)
            .unwrap()
            .clip(a.1)
            .unwrap()
            .hidden_after()
            .len(),
        1
    );
}

#[test]
fn move_clips_failure_leaves_project_unchanged() {
    let p = project(&[(0, 0, BAR), (0, 2 * BAR, BAR), (1, 0, BAR)]);
    let (a, b, cc) = (cref(&p, 0, 0), cref(&p, 0, 1), cref(&p, 1, 0));
    let failing = [
        // 첫 이동은 되지만 둘째가 C와 겹친다
        vec![
            ClipMove {
                from: a.0,
                id: a.1,
                to: a.0,
                start: Tick::new(4 * BAR),
            },
            ClipMove {
                from: b.0,
                id: b.1,
                to: cc.0,
                start: Tick::new(BAR / 2),
            },
        ],
        // 같은 클립 두 번
        vec![
            ClipMove {
                from: a.0,
                id: a.1,
                to: a.0,
                start: Tick::new(4 * BAR),
            },
            ClipMove {
                from: a.0,
                id: a.1,
                to: a.0,
                start: Tick::new(6 * BAR),
            },
        ],
        // 없는 클립(출발 트랙이 틀림)
        vec![ClipMove {
            from: cc.0,
            id: a.1,
            to: cc.0,
            start: Tick::new(4 * BAR),
        }],
        // 넘침
        vec![ClipMove {
            from: a.0,
            id: a.1,
            to: a.0,
            start: Tick::new(u64::MAX - 10),
        }],
    ];
    for moves in failing {
        let mut d = Document::new(p.clone(), LIMIT).unwrap();
        assert!(
            d.apply(
                vec![Edit::MoveClips {
                    moves: moves.clone()
                }],
                None
            )
            .is_err(),
            "{moves:?}"
        );
        assert_eq!(d.project(), &p, "{moves:?}");
    }
    // 빈 묶음은 아무것도 하지 않는다
    let q = applied(&p, vec![Edit::MoveClips { moves: Vec::new() }]);
    assert_eq!(q, p);
}

// ---------- plan_drag_move ----------

#[test]
fn drag_move_same_track_by_bars_keeps_id() {
    let p = project(&[(0, 0, BAR), (0, 2 * BAR, BAR)]);
    let a = cref(&p, 0, 0);
    let plan = arrange::plan_drag_move(&p, &[a], i64::try_from(BAR).unwrap(), 0).unwrap();
    assert_eq!(plan.moved, vec![a]);
    assert_eq!(plan.changes, Vec::<TrackChange>::new());
    let q = applied(&p, plan.edits);
    assert_eq!(where_is(&q, a.1), Some((0, BAR)));
    assert_eq!(layout(&q)[0], vec![(BAR, BAR), (2 * BAR, BAR)]);
}

#[test]
fn drag_move_pushes_later_non_targets_keeping_gaps() {
    // A[0,1) B[1,2) C[3,4): A를 한 마디 뒤로 → B·C가 한 마디씩 밀린다(간격 유지)
    let p = project(&[(0, 0, BAR), (0, BAR, BAR), (0, 3 * BAR, BAR)]);
    let (a, b, cc) = (cref(&p, 0, 0), cref(&p, 0, 1), cref(&p, 0, 2));
    let plan = arrange::plan_drag_move(&p, &[a], i64::try_from(BAR).unwrap(), 0).unwrap();
    let q = applied(&p, plan.edits);
    assert_eq!(where_is(&q, a.1), Some((0, BAR)));
    assert_eq!(where_is(&q, b.1), Some((0, 2 * BAR)));
    assert_eq!(where_is(&q, cc.1), Some((0, 4 * BAR)));
}

#[test]
fn drag_move_anchor_inside_other_clip_moves_past_it() {
    // A[0,1), X[2,4): A를 3마디로 → X 한가운데라 X 끝(4마디)으로
    let p = project(&[(0, 0, BAR), (0, 2 * BAR, 2 * BAR)]);
    let a = cref(&p, 0, 0);
    let plan = arrange::plan_drag_move(&p, &[a], i64::try_from(3 * BAR).unwrap(), 0).unwrap();
    let q = applied(&p, plan.edits);
    assert_eq!(where_is(&q, a.1), Some((0, 4 * BAR)));
    assert_eq!(layout(&q)[0], vec![(2 * BAR, 2 * BAR), (4 * BAR, BAR)]);
}

#[test]
fn drag_move_targets_passing_each_other_and_not_blocking_themselves() {
    // A[0,1) B[1,2) 둘 다 대상, 한 마디 뒤로: 대상끼리는 서로를 밀지 않는다
    let p = project(&[(0, 0, BAR), (0, BAR, BAR)]);
    let (a, b) = (cref(&p, 0, 0), cref(&p, 0, 1));
    let plan = arrange::plan_drag_move(&p, &[a, b], i64::try_from(BAR).unwrap(), 0).unwrap();
    let q = applied(&p, plan.edits);
    assert_eq!(where_is(&q, a.1), Some((0, BAR)));
    assert_eq!(where_is(&q, b.1), Some((0, 2 * BAR)));
    // 앞으로 반 마디(스냅 없음): A가 0 앞이 된다
    assert_eq!(
        arrange::plan_drag_move(&p, &[a, b], -1, 0).unwrap_err(),
        ArrangeError::BeforeStart
    );
}

#[test]
fn drag_move_to_other_track_reports_output_change_and_moved_refs() {
    // T0 A[0,1), T2(채널 2) Y[0,1): A를 두 트랙 아래로 → 기준이 Y 시작(한가운데 아님)이라 A는 0, Y를 민다
    let p = project(&[(0, 0, BAR), (2, 0, BAR)]);
    let a = cref(&p, 0, 0);
    let plan = arrange::plan_drag_move(&p, &[a], 0, 2).unwrap();
    assert_eq!(plan.moved, vec![(tid(&p, 2), a.1)]);
    assert_eq!(
        plan.changes,
        vec![TrackChange {
            from: tid(&p, 0),
            to: tid(&p, 2)
        }]
    );
    let q = applied(&p, plan.edits);
    assert_eq!(where_is(&q, a.1), Some((2, 0)));
    assert_eq!(layout(&q)[2], vec![(0, BAR), (BAR, BAR)]);
    assert!(q.tracks()[0].clips().next().is_none());
    // 같은 채널 트랙은 경고 없음
    let plan = arrange::plan_drag_move(&p, &[a], 0, 1).unwrap();
    assert_eq!(plan.changes, Vec::<TrackChange>::new());
    // 트랙 범위 밖
    assert_eq!(
        arrange::plan_drag_move(&p, &[a], 0, 3).unwrap_err(),
        ArrangeError::NoTrack
    );
    assert_eq!(
        arrange::plan_drag_move(&p, &[a], 0, -1).unwrap_err(),
        ArrangeError::NoTrack
    );
}

#[test]
fn drag_move_multi_track_targets_shift_together() {
    // T0 A[0,1), T1 C[1,2): 둘을 한 트랙 아래, 한 마디 뒤로. T1의 C 자리에는 A가 온다(C는 대상이라 막지 않는다)
    let p = project(&[(0, 0, BAR), (1, BAR, BAR), (2, 2 * BAR, BAR)]);
    let (a, cc, yy) = (cref(&p, 0, 0), cref(&p, 1, 0), cref(&p, 2, 0));
    let plan = arrange::plan_drag_move(&p, &[a, cc], i64::try_from(BAR).unwrap(), 1).unwrap();
    assert_eq!(plan.moved, vec![(tid(&p, 1), a.1), (tid(&p, 2), cc.1)]);
    let q = applied(&p, plan.edits);
    assert_eq!(where_is(&q, a.1), Some((1, BAR)));
    assert_eq!(where_is(&q, cc.1), Some((2, 2 * BAR)));
    // T2의 Y[2,3)는 C가 들어오며 C 끝(3마디)으로 밀린다
    assert_eq!(where_is(&q, yy.1), Some((2, 3 * BAR)));
}

// ---------- plan_drag_copy ----------

#[test]
fn drag_copy_keeps_original_and_treats_it_as_obstacle() {
    // A[0,1), B[1,2): A를 제자리 근처(반 마디 뒤)에 복제 → 기준이 A 한가운데 → A 끝(1마디)으로 → B를 민다
    let p = project(&[(0, 0, BAR), (0, BAR, BAR)]);
    let (a, b) = (cref(&p, 0, 0), cref(&p, 0, 1));
    let plan = arrange::plan_drag_copy(&p, &[a], i64::try_from(BAR / 2).unwrap(), 0).unwrap();
    assert_eq!(plan.changes, Vec::<TrackChange>::new());
    assert_eq!(plan.placed.len(), 1);
    assert_eq!(plan.placed[0].start, Tick::new(BAR));
    let q = applied(&p, plan.edits);
    assert_eq!(where_is(&q, a.1), Some((0, 0)));
    assert_eq!(where_is(&q, b.1), Some((0, 2 * BAR)));
    assert_eq!(layout(&q)[0], vec![(0, BAR), (BAR, BAR), (2 * BAR, BAR)]);
    // 다른 채널 트랙으로 복제하면 경고 쌍
    let plan = arrange::plan_drag_copy(&p, &[a], 0, 2).unwrap();
    assert_eq!(plan.changes.len(), 1);
}

// ---------- plan_drag_trim ----------

#[test]
fn drag_trim_end_same_amount_skips_too_short_and_rejects_overlap() {
    // T0 A[0,1), T1 C[0,½): 끝 −½마디 → A는 ½, C는 0이 되므로 그대로
    let p = project(&[(0, 0, BAR), (1, 0, BAR / 2), (0, 2 * BAR, BAR)]);
    let (a, c) = (cref(&p, 0, 0), cref(&p, 1, 0));
    let half = i64::try_from(BAR / 2).unwrap();
    let edits = arrange::plan_drag_trim(&p, &[a, c], -half, false).unwrap();
    let q = applied(&p, edits);
    assert_eq!(layout(&q)[0][0], (0, BAR / 2));
    assert_eq!(layout(&q)[1][0], (0, BAR / 2));
    // 끝 +1마디: A[0,2)는 다음 클립 [2,3)과 닿기만 한다 → 됨
    let edits = arrange::plan_drag_trim(&p, &[a, c], 2 * half, false).unwrap();
    let q = applied(&p, edits);
    assert_eq!(layout(&q)[0][0], (0, 2 * BAR));
    assert_eq!(layout(&q)[1][0], (0, 3 * BAR / 2));
    // 끝 +2마디: A가 다음 클립과 겹친다 → 전체 거부
    assert!(matches!(
        arrange::plan_drag_trim(&p, &[a, c], 4 * half, false),
        Err(ArrangeError::Model(ModelError::ClipOverlap { .. }))
    ));
}

#[test]
fn drag_trim_start_same_amount_and_before_zero() {
    let p = project(&[(0, BAR, BAR), (1, 2 * BAR, BAR)]);
    let (a, c) = (cref(&p, 0, 0), cref(&p, 1, 0));
    let half = i64::try_from(BAR / 2).unwrap();
    let edits = arrange::plan_drag_trim(&p, &[a, c], -half, true).unwrap();
    let q = applied(&p, edits);
    assert_eq!(layout(&q)[0][0], (BAR / 2, 3 * BAR / 2));
    assert_eq!(layout(&q)[1][0], (3 * BAR / 2, 3 * BAR / 2));
    assert_eq!(
        arrange::plan_drag_trim(&p, &[a, c], -3 * half, true).unwrap_err(),
        ArrangeError::BeforeStart
    );
    // 시작이 끝 이상이 되는 대상은 그대로
    let edits = arrange::plan_drag_trim(&p, &[a], 2 * half, true).unwrap();
    assert_eq!(edits, Vec::<Edit>::new());
}

#[test]
fn drag_trim_shrink_then_grow_restores_hidden_notes() {
    let p = project(&[(0, 0, BAR)]);
    let a = cref(&p, 0, 0);
    let p = applied(
        &p,
        vec![Edit::InsertNote {
            track: a.0,
            clip: a.1,
            note: note(3000, 240, 64),
        }],
    );
    let half = i64::try_from(BAR / 2).unwrap();
    let shrunk = applied(&p, arrange::plan_drag_trim(&p, &[a], -half, false).unwrap());
    assert_eq!(
        shrunk.track(a.0).unwrap().clip(a.1).unwrap().notes().len(),
        1
    );
    let grown = applied(
        &shrunk,
        arrange::plan_drag_trim(&shrunk, &[a], half, false).unwrap(),
    );
    assert_eq!(
        grown.track(a.0).unwrap().clip(a.1).unwrap().notes().len(),
        2
    );
}

// ---------- 속성 ----------

/// (트랙, 시작, 길이). 반 마디 단위가 많아야 경계 사례가 나온다.
fn clip_spec() -> impl Strategy<Value = (usize, u64, u64)> {
    (
        0..3usize,
        prop_oneof![3 => (0..24u64).prop_map(|h| h * BAR / 2), 1 => 0..12 * BAR],
        prop_oneof![3 => (1..6u64).prop_map(|h| h * BAR / 2), 1 => 1..3 * BAR],
    )
}

fn build(specs: &[(usize, u64, u64)]) -> Project {
    let mut p = project(&[]);
    for &(t, start, length) in specs {
        let mut c = Clip::new(Tick::new(start), length).unwrap();
        c.insert_note(note(0, 1, 60)).unwrap();
        let _ = p.track_mut(t).unwrap().insert_clip(c);
    }
    p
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

proptest! {
    /// 계획이 Ok면 적용되고 겹침이 없다. 대상은 같은 트랙 차이·같은 시간 차이로 옮겨지고(상대 위치 유지), 클립
    /// 수와 id는 그대로다. undo는 처음으로 돌린다.
    #[test]
    fn drag_move_plan_applies_and_keeps_relative_positions(
        specs in prop::collection::vec(clip_spec(), 1..10),
        mask in any::<u32>(),
        dt in -8i64..8,
        dtrack in -2i64..3,
        fine in any::<bool>(),
    ) {
        let p = build(&specs);
        let all = all_refs(&p);
        let targets: Vec<ClipRef> = all
            .iter()
            .enumerate()
            .filter(|(i, _)| mask & (1 << (i % 32)) != 0)
            .map(|(_, r)| *r)
            .collect();
        prop_assume!(!targets.is_empty());
        let dt = if fine { dt * 97 } else { dt * i64::try_from(BAR / 2).unwrap() };
        let Ok(plan) = arrange::plan_drag_move(&p, &targets, dt, dtrack) else {
            return Ok(());
        };
        let mut d = Document::new(p.clone(), LIMIT).unwrap();
        d.apply(plan.edits, None).unwrap();
        let q = d.project().clone();
        prop_assert!(no_overlap(&q));
        prop_assert_eq!(all_refs(&q).len(), all.len());
        let index = |p: &Project, t: TrackId| i64::try_from(p.track_index(t).unwrap()).unwrap();
        let mut shift = None;
        for (&(from, id), &(to, moved_id)) in targets.iter().zip(&plan.moved) {
            prop_assert_eq!(id, moved_id);
            prop_assert_eq!(index(&p, to) - index(&p, from), dtrack);
            let before = i128::from(p.track(from).unwrap().clip(id).unwrap().start().get());
            let after = i128::from(q.track(to).unwrap().clip(id).unwrap().start().get());
            let s = after - before;
            prop_assert!(s >= i128::from(dt), "기준 밀기는 뒤로만: {s} < {dt}");
            prop_assert_eq!(*shift.get_or_insert(s), s);
        }
        prop_assert!(d.undo().unwrap());
        prop_assert_eq!(d.project(), &p);
    }

    /// 끝·시작 조절 계획이 Ok면 적용되고 겹침이 없다. 바뀐 대상은 모두 같은 양이다.
    #[test]
    fn drag_trim_plan_applies_with_one_amount(
        specs in prop::collection::vec(clip_spec(), 1..10),
        mask in any::<u32>(),
        delta in -6i64..6,
        start_side in any::<bool>(),
    ) {
        let p = build(&specs);
        let targets: Vec<ClipRef> = all_refs(&p)
            .into_iter()
            .enumerate()
            .filter(|(i, _)| mask & (1 << (i % 32)) != 0)
            .map(|(_, r)| r)
            .collect();
        prop_assume!(!targets.is_empty());
        let delta = delta * i64::try_from(BAR / 4).unwrap();
        let Ok(edits) = arrange::plan_drag_trim(&p, &targets, delta, start_side) else {
            return Ok(());
        };
        let q = applied(&p, edits);
        prop_assert!(no_overlap(&q));
        for &(t, id) in &targets {
            let (a, b) = (p.track(t).unwrap().clip(id).unwrap(), q.track(t).unwrap().clip(id).unwrap());
            let (ds, de) = (
                i128::from(b.start().get()) - i128::from(a.start().get()),
                i128::from(b.end()) - i128::from(a.end()),
            );
            if start_side {
                prop_assert_eq!(de, 0);
                prop_assert!(ds == 0 || ds == i128::from(delta));
            } else {
                prop_assert_eq!(ds, 0);
                prop_assert!(de == 0 || de == i128::from(delta));
            }
        }
    }
}
