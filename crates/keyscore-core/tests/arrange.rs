//! S4-T2b 배치 계획 함수(결정 `docs/decisions/2026-12-11-s4-t2-clip-operations.md` 4절).

use keyscore_core::arrange::{
    self, ArrangeError, ClipRef, Placement, TrackChange, duplicate_offset, next_bar_line,
    prev_bar_line,
};
use keyscore_core::{
    Channel, Clip, Document, Edit, MeterMap, ModelError, Note, OutputPort, Pitch, Project, Tick,
    TimeSignature, Track, TrackColor, TrackId, Velocity,
};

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

fn clip(start: u64, length: u64, notes: &[Note]) -> Clip {
    let mut c = Clip::new(Tick::new(start), length).unwrap();
    for n in notes {
        c.insert_note(n.clone()).unwrap();
    }
    c
}

fn track(channel: u8) -> Track {
    Track::new(
        "t",
        Channel::new(channel).unwrap(),
        TrackColor::new(0).unwrap(),
    )
}

/// 트랙 셋(채널 1, 1, 2)에 클립을 (트랙 번호, 시작, 길이)로 넣는다.
fn project(clips: &[(usize, u64, u64)]) -> Project {
    let mut p = Project::new();
    for ch in [1, 1, 2] {
        p.push_track(track(ch)).unwrap();
    }
    for &(t, start, length) in clips {
        p.track_mut(t)
            .unwrap()
            .insert_clip(clip(start, length, &[note(0, 240, 60)]))
            .unwrap();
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

/// 적용한 결과. 계획이 적용에 실패하면 시험 실패.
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

fn four_four() -> MeterMap {
    MeterMap::new(TimeSignature::new(4, 4).unwrap())
}

#[test]
fn bar_lines_follow_meter_changes_and_tick_edges() {
    let mut meter = four_four();
    // 마디 3부터 3/4(2880틱)
    meter.set(Tick::new(2 * BAR), TimeSignature::new(3, 4).unwrap());
    assert_eq!(next_bar_line(&meter, Tick::ZERO), Some(Tick::new(BAR)));
    assert_eq!(next_bar_line(&meter, Tick::new(100)), Some(Tick::new(BAR)));
    assert_eq!(
        next_bar_line(&meter, Tick::new(2 * BAR)),
        Some(Tick::new(2 * BAR + 2880))
    );
    assert_eq!(
        prev_bar_line(&meter, Tick::new(2 * BAR + 2880)),
        Some(Tick::new(2 * BAR))
    );
    assert_eq!(
        prev_bar_line(&meter, Tick::new(2 * BAR + 10)),
        Some(Tick::new(2 * BAR))
    );
    assert_eq!(prev_bar_line(&meter, Tick::new(BAR)), Some(Tick::ZERO));
    assert_eq!(prev_bar_line(&meter, Tick::ZERO), None);
    assert_eq!(next_bar_line(&four_four(), Tick::new(u64::MAX - 1)), None);
}

#[test]
fn nudge_moves_all_targets_by_the_anchor_bar_delta() {
    // T0: 마디 2(BAR), 마디 3 가운데(2BAR+960)에서 시작하는 클립. 두 클립을 함께 한 마디 미룬다
    let p = project(&[(0, BAR, BAR), (0, 2 * BAR + 960, 1920)]);
    let targets = [cref(&p, 0, 0), cref(&p, 0, 1)];
    let later = applied(&p, arrange::plan_nudge(&p, &targets, true).unwrap());
    // 기준(가장 이른 BAR)의 다음 마디선 2BAR까지 +BAR, 둘 다 같은 차이. 서로 지나가도(앞 클립이 뒤 클립 자리로) 된다
    assert_eq!(
        layout(&later)[0],
        vec![(2 * BAR, BAR), (3 * BAR + 960, 1920)]
    );
    let earlier = applied(&p, arrange::plan_nudge(&p, &targets, false).unwrap());
    assert_eq!(layout(&earlier)[0], vec![(0, BAR), (BAR + 960, 1920)]);

    // 마디 중간 시작인 기준은 먼저 마디선으로 붙는다
    let q = project(&[(1, BAR + 960, 960)]);
    let one = [cref(&q, 1, 0)];
    assert_eq!(
        layout(&applied(&q, arrange::plan_nudge(&q, &one, true).unwrap()))[1],
        vec![(2 * BAR, 960)]
    );
    assert_eq!(
        layout(&applied(&q, arrange::plan_nudge(&q, &one, false).unwrap()))[1],
        vec![(BAR, 960)]
    );
}

#[test]
fn nudge_rejects_overlap_with_others_and_before_zero() {
    let p = project(&[(0, 0, BAR), (0, BAR, BAR), (1, BAR, BAR)]);
    // 대상 밖 클립과 겹침
    assert!(matches!(
        arrange::plan_nudge(&p, &[cref(&p, 0, 0)], true),
        Err(ArrangeError::Model(ModelError::ClipOverlap { .. }))
    ));
    // 0 앞
    assert_eq!(
        arrange::plan_nudge(&p, &[cref(&p, 0, 0)], false),
        Err(ArrangeError::BeforeStart)
    );
    // 대상 없음, 없는 클립, 중복
    assert_eq!(
        arrange::plan_nudge(&p, &[], true),
        Err(ArrangeError::NoClips)
    );
    let ghost = (tid(&p, 0), cref(&p, 1, 0).1);
    assert_eq!(
        arrange::plan_nudge(&p, &[ghost], true),
        Err(ArrangeError::Model(ModelError::UnknownClip))
    );
    let a = cref(&p, 1, 0);
    assert_eq!(
        arrange::plan_nudge(&p, &[a, a], true),
        Err(ArrangeError::Model(ModelError::DuplicateClipId))
    );
}

#[test]
fn move_track_moves_each_target_and_reports_channel_changes() {
    // T0 마디 1, T1 마디 1: 둘 다 아래로 → T1, T2. T1 → T2는 채널 1 → 2
    let p = project(&[(0, 0, BAR), (1, 0, BAR)]);
    let targets = [cref(&p, 0, 0), cref(&p, 1, 0)];
    let (edits, changes) = arrange::plan_move_track(&p, &targets, true).unwrap();
    let after = applied(&p, edits);
    assert_eq!(layout(&after), vec![vec![], vec![(0, BAR)], vec![(0, BAR)]]);
    assert_eq!(
        changes,
        vec![TrackChange {
            from: tid(&p, 1),
            to: tid(&p, 2)
        }]
    );
    // id는 그대로
    assert!(after.tracks()[2].clip(targets[1].1).is_some());

    // 위로 다시
    let (edits, _) =
        arrange::plan_move_track(&after, &[(tid(&p, 1), targets[0].1)], false).unwrap();
    assert_eq!(layout(&applied(&after, edits))[0], vec![(0, BAR)]);

    // 포트만 다른 트랙도 보고한다
    let mut q = project(&[(0, 0, BAR)]);
    q.track_mut(1)
        .unwrap()
        .set_port(OutputPort::Named("Synth".into()));
    let (_, changes) = arrange::plan_move_track(&q, &[cref(&q, 0, 0)], true).unwrap();
    assert_eq!(changes.len(), 1);

    // 맨 위·맨 아래 넘기, 목적지 겹침
    assert_eq!(
        arrange::plan_move_track(&p, &[cref(&p, 0, 0)], false),
        Err(ArrangeError::NoTrack)
    );
    let r = project(&[(2, 0, BAR), (1, 0, BAR), (0, 0, BAR)]);
    assert_eq!(
        arrange::plan_move_track(&r, &[cref(&r, 2, 0)], true),
        Err(ArrangeError::NoTrack)
    );
    assert!(matches!(
        arrange::plan_move_track(&r, &[cref(&r, 0, 0)], true),
        Err(ArrangeError::Model(ModelError::ClipOverlap { .. }))
    ));
}

#[test]
fn trim_end_and_start_by_bar_lines_and_reject_too_short() {
    let mut p = Project::new();
    p.push_track(track(1)).unwrap();
    let id = p
        .track_mut(0)
        .unwrap()
        .insert_clip(clip(
            BAR,
            2 * BAR,
            &[note(0, 240, 60), note(BAR + 960, 240, 62)],
        ))
        .unwrap();
    let target = [(tid(&p, 0), id)];

    // 끝을 한 마디 줄이면 두 번째 노트가 숨는다
    let shorter = applied(&p, arrange::plan_trim_end(&p, &target, false).unwrap());
    let c = shorter.tracks()[0].clip(id).unwrap();
    assert_eq!((c.start().get(), c.length()), (BAR, BAR));
    assert_eq!(c.hidden_after().len(), 1);
    // 다시 늘리면 돌아온다
    let back = applied(
        &shorter,
        arrange::plan_trim_end(&shorter, &target, true).unwrap(),
    );
    assert_eq!(
        back.tracks()[0].clip(id).unwrap(),
        p.tracks()[0].clip(id).unwrap()
    );
    // 한 마디짜리를 더 줄이면 거부
    assert_eq!(
        arrange::plan_trim_end(&shorter, &target, false),
        Err(ArrangeError::TooShort)
    );

    // 시작을 한 마디 늦추면 첫 노트가 앞에 숨는다. 앞당기면 빈 마디가 생긴다
    let later = applied(&p, arrange::plan_trim_start(&p, &target, false).unwrap());
    let c = later.tracks()[0].clip(id).unwrap();
    assert_eq!((c.start().get(), c.length()), (2 * BAR, BAR));
    assert_eq!(c.hidden_before().len(), 1);
    let earlier = applied(&p, arrange::plan_trim_start(&p, &target, true).unwrap());
    let c = earlier.tracks()[0].clip(id).unwrap();
    assert_eq!((c.start().get(), c.length()), (0, 3 * BAR));
    assert_eq!(
        arrange::plan_trim_start(&earlier, &target, true),
        Err(ArrangeError::BeforeStart)
    );
    assert_eq!(
        arrange::plan_trim_start(&later, &target, false),
        Err(ArrangeError::TooShort)
    );
    // 마디 중간 끝은 먼저 마디선으로
    let q = project(&[(0, 0, 1000)]);
    let one = [cref(&q, 0, 0)];
    assert_eq!(
        layout(&applied(
            &q,
            arrange::plan_trim_end(&q, &one, true).unwrap()
        ))[0],
        vec![(0, BAR)]
    );
    assert_eq!(
        arrange::plan_trim_end(&q, &one, false),
        Err(ArrangeError::TooShort)
    );
}

#[test]
fn split_at_cursor_inside_clip_only() {
    let p = project(&[(0, BAR, 2 * BAR)]);
    let t = tid(&p, 0);
    let after = applied(&p, arrange::plan_split(&p, t, Tick::new(2 * BAR)).unwrap());
    assert_eq!(layout(&after)[0], vec![(BAR, BAR), (2 * BAR, BAR)]);
    for at in [0, BAR, 3 * BAR, 5 * BAR] {
        assert_eq!(
            arrange::plan_split(&p, t, Tick::new(at)),
            Err(ArrangeError::NotInsideClip),
            "{at}"
        );
    }
}

#[test]
fn join_runs_of_adjacent_targets_per_track_or_cursor_and_next() {
    // T0: 0, 1, 2, 4마디. 넷을 모두 고르면 하나로(2와 4 사이는 빈 자리일 뿐 대상 밖 클립이 없다)
    let p = project(&[
        (0, 0, BAR),
        (0, BAR, BAR),
        (0, 2 * BAR, BAR),
        (0, 4 * BAR, BAR),
    ]);
    let all = [
        cref(&p, 0, 0),
        cref(&p, 0, 1),
        cref(&p, 0, 2),
        cref(&p, 0, 3),
    ];
    let after = applied(&p, arrange::plan_join(&p, &all).unwrap());
    assert_eq!(layout(&after)[0], vec![(0, 5 * BAR)]);
    // 0과 2를 고르면 사이(1)가 대상 밖이라 끊긴다 → 합칠 것 없음
    assert_eq!(
        arrange::plan_join(&p, &[cref(&p, 0, 0), cref(&p, 0, 2)]),
        Err(ArrangeError::NothingToJoin)
    );
    // 하나면 다음 클립과
    let after = applied(&p, arrange::plan_join(&p, &[cref(&p, 0, 2)]).unwrap());
    assert_eq!(
        layout(&after)[0],
        vec![(0, BAR), (BAR, BAR), (2 * BAR, 3 * BAR)]
    );
    // 마지막 클립 하나는 다음이 없어 거부
    assert_eq!(
        arrange::plan_join(&p, &[cref(&p, 0, 3)]),
        Err(ArrangeError::NothingToJoin)
    );
    // 여러 트랙에 걸친 대상은 트랙마다
    let q = project(&[(0, 0, BAR), (0, BAR, BAR), (1, 0, BAR), (1, 2 * BAR, BAR)]);
    let after = applied(
        &q,
        arrange::plan_join(
            &q,
            &[
                cref(&q, 0, 0),
                cref(&q, 0, 1),
                cref(&q, 1, 0),
                cref(&q, 1, 1),
            ],
        )
        .unwrap(),
    );
    assert_eq!(layout(&after)[0], vec![(0, 2 * BAR)]);
    assert_eq!(layout(&after)[1], vec![(0, 3 * BAR)]);
}

/// 놓을 사본: 트랙 `t`에 `start`부터 `length`.
fn item(p: &Project, t: usize, start: u64, length: u64) -> (TrackId, Clip) {
    (tid(p, t), clip(start, length, &[note(0, 120, 72)]))
}

#[test]
fn place_moves_anchor_out_of_straddled_clip_and_ripples_later_clips() {
    // T0: 0–2마디 클립, 3마디 클립, 6마디 클립. T1: 비어 있음
    let p = project(&[(0, 0, 2 * BAR), (0, 3 * BAR, BAR), (0, 6 * BAR, BAR)]);
    // 1마디(클립 한가운데)에 한 마디짜리 둘을 T0·T1에 놓으면 기준이 2마디(그 클립 끝)로 간다.
    // T0에서 2–3마디가 차고 3마디 클립과는 안 겹치므로 밀지 않는다
    let items = vec![item(&p, 0, BAR, BAR), item(&p, 1, BAR, BAR)];
    let (edits, placed) = arrange::plan_place(&p, items).unwrap();
    let after = applied(&p, edits);
    assert_eq!(
        placed,
        vec![
            Placement {
                track: tid(&p, 0),
                start: Tick::new(2 * BAR)
            },
            Placement {
                track: tid(&p, 1),
                start: Tick::new(2 * BAR)
            },
        ]
    );
    assert_eq!(
        layout(&after)[0],
        vec![(0, 2 * BAR), (2 * BAR, BAR), (3 * BAR, BAR), (6 * BAR, BAR)]
    );

    // 두 마디짜리를 2마디에 놓으면 3마디·6마디 클립이 간격을 지키며 한 마디 밀린다
    let (edits, _) = arrange::plan_place(&p, vec![item(&p, 0, 2 * BAR, 2 * BAR)]).unwrap();
    assert_eq!(
        layout(&applied(&p, edits))[0],
        vec![
            (0, 2 * BAR),
            (2 * BAR, 2 * BAR),
            (4 * BAR, BAR),
            (7 * BAR, BAR)
        ]
    );

    // 다른 트랙의 클립 때문에 기준이 옮겨지고, 옮긴 자리가 또 걸리면 다시 옮긴다
    let q = project(&[(0, 0, 2 * BAR), (1, BAR + 1920, 2 * BAR)]);
    let (_, placed) =
        arrange::plan_place(&q, vec![item(&q, 0, BAR, BAR), item(&q, 1, BAR, BAR)]).unwrap();
    assert_eq!(placed[0].start, Tick::new(3 * BAR + 1920));

    // 빈 목록은 거부
    assert_eq!(arrange::plan_place(&p, vec![]), Err(ArrangeError::NoClips));
}

#[test]
fn duplicate_offset_rounds_to_bars_only_when_span_reaches_a_bar() {
    let meter = four_four();
    assert_eq!(duplicate_offset(&meter, Tick::ZERO, BAR), BAR);
    assert_eq!(duplicate_offset(&meter, Tick::ZERO, BAR + 1), 2 * BAR);
    assert_eq!(duplicate_offset(&meter, Tick::ZERO, 2820), 2820);
    assert_eq!(
        duplicate_offset(&meter, Tick::new(960), 960 + 3 * BAR - 100),
        3 * BAR
    );
    let mut three = four_four();
    three.set(Tick::new(BAR), TimeSignature::new(3, 4).unwrap());
    // 시작이 든 마디(3/4, 2880)가 단위
    assert_eq!(duplicate_offset(&three, Tick::new(BAR), BAR + 3000), 5760);
}

#[test]
fn duplicate_places_copies_after_selection_with_hidden_notes() {
    let mut p = project(&[(0, 0, BAR), (0, BAR, BAR), (0, 3 * BAR, BAR)]);
    // 첫 클립을 반 마디로 줄여 숨긴 노트를 만든다
    let first = p.tracks()[0].clips().next().unwrap().0;
    p.track_mut(0)
        .unwrap()
        .insert_note(first, note(2880, 240, 64))
        .unwrap();
    p.track_mut(0)
        .unwrap()
        .set_clip_bounds(first, Tick::ZERO, 1920)
        .unwrap();
    // 첫 두 클립(범위 0–2마디, 폭 2마디)을 복제 → 2마디 뒤(2–4마디). 3마디 클립과 겹쳐 한 마디 밀린다
    let targets = [cref(&p, 0, 0), cref(&p, 0, 1)];
    let (edits, placed) = arrange::plan_duplicate(&p, &targets).unwrap();
    let after = applied(&p, edits);
    assert_eq!(
        placed.iter().map(|pl| pl.start.get()).collect::<Vec<_>>(),
        vec![2 * BAR, 3 * BAR]
    );
    assert_eq!(
        layout(&after)[0],
        vec![
            (0, 1920),
            (BAR, BAR),
            (2 * BAR, 1920),
            (3 * BAR, BAR),
            (4 * BAR, BAR)
        ]
    );
    let copy = after.tracks()[0].clips().nth(2).unwrap().1;
    assert_eq!(copy.hidden_after().len(), 1, "사본도 숨긴 노트를 가진다");
}

#[test]
fn delete_removes_targets_and_rejects_missing() {
    let p = project(&[(0, 0, BAR), (1, 0, BAR)]);
    let after = applied(
        &p,
        arrange::plan_delete(&p, &[cref(&p, 0, 0), cref(&p, 1, 0)]).unwrap(),
    );
    assert_eq!(layout(&after), vec![vec![], vec![], vec![]]);
    assert_eq!(arrange::plan_delete(&p, &[]), Err(ArrangeError::NoClips));
}
