//! S4-T4b 적대적 리뷰 2회차(core). 1회차 지적 2(여러 트랙 공통 기준 자리)에 대한 반론과 지적 4(빈 `MoveClips`)에
//! 대한 반론의 전제를 확인한다. `obs_`는 지금 동작을 고정하는 관찰 시험이다.

use keyscore_core::arrange::{self, ClipRef};
use keyscore_core::{
    Channel, Clip, Document, Edit, Note, Pitch, Project, Tick, Track, TrackColor, TrackId, Velocity,
};

const BAR: u64 = 3840;
const LIMIT: usize = 64 * 1024 * 1024;

fn note() -> Note {
    Note::new(
        Tick::ZERO,
        1,
        Pitch::new(60).unwrap(),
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
        c.insert_note(note()).unwrap();
        p.track_mut(t).unwrap().insert_clip(c).unwrap();
    }
    p
}

fn tid(p: &Project, t: usize) -> TrackId {
    p.tracks()[t].id()
}

/// 트랙 `t`에서 시작이 `start`인 클립.
fn at(p: &Project, t: usize, start: u64) -> ClipRef {
    let id = p.tracks()[t]
        .clips()
        .find(|(_, c)| c.start().get() == start)
        .unwrap()
        .0;
    (tid(p, t), id)
}

fn layout(p: &Project) -> Vec<Vec<(u64, u64)>> {
    p.tracks()
        .iter()
        .map(|t| t.clips().map(|(_, c)| (c.start().get(), c.end())).collect())
        .collect()
}

fn applied(p: &Project, edits: Vec<Edit>) -> Project {
    let mut d = Document::new(p.clone(), LIMIT).unwrap();
    d.apply(edits, None).unwrap();
    d.into_project()
}

/// 지적 2의 더 강한 경우: 끈 자리에서 어느 대상도 대상 밖 클립과 겹치지 않는데도, 다른 트랙의 클립이 가장 이른
/// 대상의 새 시작을 품는다는 이유로 선택 전부가 끈 양(1마디)보다 2마디 더 간다. 결정 5절 7(= S4-T2 붙여넣기 규칙)의
/// 문자 그대로다.
#[test]
fn obs_common_anchor_moves_targets_further_without_any_overlap() {
    // T0: X [0, 3) 대상 밖, P [4, 5) 대상. T1: Q [0, 1) 대상.
    let p = project(&[(0, 0, 3 * BAR), (0, 4 * BAR, BAR), (1, 0, BAR)]);
    let targets = [at(&p, 0, 4 * BAR), at(&p, 1, 0)];
    // 그냥 1마디 옮긴 자리(P [5, 6), Q [1, 2))는 각 트랙에서 아무것과도 겹치지 않는다
    let plan = arrange::plan_drag_move(&p, &targets, i64::try_from(BAR).unwrap(), 0).unwrap();
    assert_eq!(
        layout(&applied(&p, plan.edits)),
        vec![
            vec![(0, 3 * BAR), (7 * BAR, 8 * BAR)],
            vec![(3 * BAR, 4 * BAR)],
            vec![]
        ]
    );
}

/// 같은 규칙으로, 계획 함수는 Δ가 0이어도 대상을 옮길 수 있다(앱은 Δ 0이면 계획하지 않는다, 결정 5절 7 끝).
#[test]
fn obs_zero_delta_plan_can_still_move_targets() {
    // T0: X [0, 3) 대상 밖, P [4, 5) 대상. T1: Q [1, 2) 대상.
    let p = project(&[(0, 0, 3 * BAR), (0, 4 * BAR, BAR), (1, BAR, BAR)]);
    let targets = [at(&p, 0, 4 * BAR), at(&p, 1, BAR)];
    let plan = arrange::plan_drag_move(&p, &targets, 0, 0).unwrap();
    assert_eq!(
        layout(&applied(&p, plan.edits)),
        vec![
            vec![(0, 3 * BAR), (6 * BAR, 7 * BAR)],
            vec![(3 * BAR, 4 * BAR)],
            vec![]
        ]
    );
}

/// 지적 4 반론의 전제: 바꾸지 않는 `SetClipName`(같은 이름)도 undo 단위를 쌓는가.
#[test]
fn obs_noop_set_clip_name_pushes_an_undo_unit() {
    let p = project(&[(0, 0, BAR)]);
    let (track, id) = at(&p, 0, 0);
    let mut d = Document::new(p.clone(), LIMIT).unwrap();
    d.apply(
        vec![Edit::SetClipName {
            track,
            id,
            name: None,
        }],
        None,
    )
    .unwrap();
    assert_eq!(d.project(), &p);
    assert_eq!(d.undo_len(), 1);
}
