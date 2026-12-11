//! S4-T2a 클립 모델 연산: 비파괴 트림, 분할·합치기의 숨긴 노트, 트랙 옮기기, 독립 사본.
//!
//! 규칙은 결정 `docs/decisions/2026-12-11-s4-t2-clip-operations.md` 2·3절. 공개 API만 쓴다.

use keyscore_core::{
    Channel, Clip, ClipId, Document, Edit, ModelError, Note, Pitch, Project, Tick, Track,
    TrackColor, TrackId, Velocity, ksq,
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

fn track() -> Track {
    Track::new(
        "Lead",
        Channel::new(1).unwrap(),
        TrackColor::new(0).unwrap(),
    )
}

/// (트랙, 클립 id). 클립 하나: 마디 1–2, 노트 넷(0, 960, 1920, 3840+960).
fn one_clip_track() -> (Track, ClipId) {
    let mut t = track();
    let id = t
        .insert_clip(clip(
            BAR,
            2 * BAR,
            &[
                note(0, 480, 60),
                note(960, 480, 62),
                note(1920, 1920, 64),
                note(BAR + 960, 480, 65),
            ],
        ))
        .unwrap();
    (t, id)
}

/// 트랙 위 절대 위치로 펼친 (보이는 + 숨긴) 노트. 숨긴 앞 노트는 시작 - 거리.
fn absolute_all(c: &Clip) -> Vec<(u64, u32, u8)> {
    let s = c.start().get();
    let mut out: Vec<_> = c
        .notes()
        .iter()
        .chain(c.hidden_after())
        .map(|n| (s + n.start().get(), n.length(), n.pitch().get()))
        .chain(
            c.hidden_before()
                .iter()
                .map(|n| (s - n.start().get(), n.length(), n.pitch().get())),
        )
        .collect();
    out.sort_unstable();
    out
}

fn starts(notes: &[Note]) -> Vec<u64> {
    notes.iter().map(|n| n.start().get()).collect()
}

#[test]
fn clip_trim_end_hides_notes_and_extend_reveals_them() {
    let (mut t, id) = one_clip_track();
    let original = t.clip(id).unwrap().clone();

    // 끝을 한 마디 줄임: 마디 2의 노트(3840+960)는 숨고, 1920부터 1920틱인 노트는 끝(3840)에 닿아 그대로
    t.set_clip_bounds(id, Tick::new(BAR), BAR).unwrap();
    let c = t.clip(id).unwrap();
    assert_eq!(starts(c.notes()), vec![0, 960, 1920]);
    assert_eq!(starts(c.hidden_after()), vec![BAR + 960]);
    assert_eq!(c.hidden_before(), [] as [Note; 0]);
    assert_eq!(absolute_all(c), absolute_all(&original));

    // 노트 중간을 지나게 더 줄이면 그 노트는 숨김 꼬리(보이는 노트, 끝 > 길이)
    t.set_clip_bounds(id, Tick::new(BAR), 2400).unwrap();
    let c = t.clip(id).unwrap();
    assert_eq!(starts(c.notes()), vec![0, 960, 1920]);
    assert!(c.notes().iter().any(|n| n.end() > c.length()));

    // 다시 늘리면 돌아오고 원본과 같다
    t.set_clip_bounds(id, Tick::new(BAR), 2 * BAR).unwrap();
    assert_eq!(t.clip(id).unwrap(), &original);
}

#[test]
fn clip_trim_start_hides_head_notes_and_keeps_absolute_positions() {
    let (mut t, id) = one_clip_track();
    let original = t.clip(id).unwrap().clone();

    // 시작을 960 뒤로: 0의 노트는 앞에 숨고(거리 960), 나머지는 클립 기준으로 960씩 당겨진다
    t.set_clip_bounds(id, Tick::new(BAR + 960), 2 * BAR - 960)
        .unwrap();
    let c = t.clip(id).unwrap();
    assert_eq!(c.start(), Tick::new(BAR + 960));
    assert_eq!(starts(c.hidden_before()), vec![960]);
    assert_eq!(starts(c.notes()), vec![0, 960, BAR]);
    assert_eq!(absolute_all(c), absolute_all(&original));

    // 원래 창으로 돌리면 원본
    t.set_clip_bounds(id, Tick::new(BAR), 2 * BAR).unwrap();
    assert_eq!(t.clip(id).unwrap(), &original);

    // 시작을 앞으로 늘리면 빈 구간이 생기고 노트는 트랙 위 자리 그대로
    t.set_clip_bounds(id, Tick::ZERO, 3 * BAR).unwrap();
    let c = t.clip(id).unwrap();
    assert_eq!(
        starts(c.notes()),
        vec![BAR, BAR + 960, BAR + 1920, 2 * BAR + 960]
    );
    assert_eq!(absolute_all(c), absolute_all(&original));
}

#[test]
fn clip_trim_start_through_note_hides_the_whole_note() {
    let (mut t, id) = one_clip_track();
    // 1920–3840 노트의 가운데(2880)로 시작을 옮긴다
    t.set_clip_bounds(id, Tick::new(BAR + 2880), 2 * BAR - 2880)
        .unwrap();
    let c = t.clip(id).unwrap();
    // 0·960·1920의 노트가 모두 앞에 숨는다(거리 2880, 1920, 960). 걸친 노트도 울리지 않는다
    assert_eq!(starts(c.hidden_before()), vec![960, 1920, 2880]);
    assert_eq!(starts(c.notes()), vec![BAR + 960 - 2880]);
}

#[test]
fn track_set_clip_bounds_rejects_overlap_zero_and_overflow_unchanged() {
    let (mut t, id) = one_clip_track();
    let next = t.insert_clip(clip(4 * BAR, BAR, &[])).unwrap();
    let before = t.clone();

    // 다음 클립과 겹침
    assert!(matches!(
        t.set_clip_bounds(id, Tick::new(BAR), 3 * BAR + 1),
        Err(ModelError::ClipOverlap { .. })
    ));
    // 앞으로 늘려 다른 클립을 덮음
    assert!(matches!(
        t.set_clip_bounds(next, Tick::new(2 * BAR), 3 * BAR),
        Err(ModelError::ClipOverlap { .. })
    ));
    // 길이 0
    assert_eq!(
        t.set_clip_bounds(id, Tick::new(BAR), 0),
        Err(ModelError::ZeroClipLength)
    );
    // 창 끝 넘침
    assert_eq!(
        t.set_clip_bounds(next, Tick::new(u64::MAX - 10), 11),
        Err(ModelError::TickOverflow)
    );
    // 창을 바꿔도 노트의 절대 위치는 그대로라 숨긴 노트는 넘치지 않는다(멀리 옮긴 창에서는 모두 앞에 숨음)
    t.set_clip_bounds(id, Tick::new(BAR), 960).unwrap();
    let trimmed = t.clone();
    t.set_clip_bounds(id, Tick::new(u64::MAX - 2000), 960)
        .unwrap();
    assert_eq!(t.clip(id).unwrap().hidden_before().len(), 4);
    t.set_clip_bounds(id, Tick::new(BAR), 960).unwrap();
    assert_eq!(t, trimmed);
    // 끝 뒤 숨긴 노트의 절대 끝이 넘치게 클립을 옮기면 거부(창 끝은 들어가도)
    assert_eq!(
        t.move_clip(id, Tick::new(u64::MAX - 2000)),
        Err(ModelError::TickOverflow)
    );
    assert_eq!(t, trimmed);
    // 없는 클립
    t.remove_clip(next);
    assert_eq!(
        t.set_clip_bounds(next, Tick::ZERO, 1),
        Err(ModelError::UnknownClip)
    );
    let _ = before;
}

fn doc_with(t: Track) -> (Document, TrackId) {
    let id = t.id();
    let mut p = Project::new();
    p.push_track(t).unwrap();
    (Document::new(p, LIMIT).unwrap(), id)
}

fn doc_clip(d: &Document, track: TrackId, id: ClipId) -> Clip {
    d.project().track(track).unwrap().clip(id).unwrap().clone()
}

#[test]
fn extend_clip_edit_reveals_trimmed_notes_and_undo_hides_them() {
    let (mut t, id) = one_clip_track();
    t.set_clip_bounds(id, Tick::new(BAR), BAR).unwrap();
    let trimmed = t.clip(id).unwrap().clone();
    let (mut d, tid) = doc_with(t);

    d.apply(
        vec![Edit::ExtendClip {
            track: tid,
            id,
            length: 2 * BAR,
        }],
        None,
    )
    .unwrap();
    let c = doc_clip(&d, tid, id);
    assert_eq!(c.hidden_after(), [] as [Note; 0]);
    assert_eq!(starts(c.notes()), vec![0, 960, 1920, BAR + 960]);

    d.undo().unwrap();
    assert_eq!(doc_clip(&d, tid, id), trimmed);
    d.redo().unwrap();
    assert_eq!(doc_clip(&d, tid, id), c);
}

#[test]
fn replace_notes_lengthening_reveals_hidden_and_undo_rehides() {
    let (mut t, id) = one_clip_track();
    t.set_clip_bounds(id, Tick::new(BAR), BAR).unwrap();
    let trimmed = t.clip(id).unwrap().clone();
    let (mut d, tid) = doc_with(t);

    // 0의 노트를 마디 2 끝 쪽으로 옮기며 클립을 두 마디로 늘린다
    d.apply(
        vec![Edit::ReplaceNotes {
            track: tid,
            clip: id,
            length: 2 * BAR,
            pairs: vec![(note(0, 480, 60), note(BAR + 2880, 480, 60))],
        }],
        None,
    )
    .unwrap();
    let c = doc_clip(&d, tid, id);
    assert_eq!(
        c.hidden_after(),
        [] as [Note; 0],
        "늘리면 숨긴 노트가 돌아온다"
    );
    assert_eq!(starts(c.notes()), vec![960, 1920, BAR + 960, BAR + 2880]);

    d.undo().unwrap();
    assert_eq!(doc_clip(&d, tid, id), trimmed);
}

#[test]
fn split_gives_hidden_after_to_right_and_hidden_before_to_left() {
    let (mut t, id) = one_clip_track();
    // 앞과 뒤를 모두 숨긴다: 창 [BAR+960, BAR+960+2880)
    t.set_clip_bounds(id, Tick::new(BAR + 960), 2880).unwrap();
    let c = t.clip(id).unwrap().clone();
    assert_eq!(starts(c.hidden_before()), vec![960]);
    assert_eq!(starts(c.hidden_after()), vec![BAR]);

    let right = t.split_clip(id, Tick::new(BAR + 1920)).unwrap();
    let (l, r) = (t.clip(id).unwrap(), t.clip(right).unwrap());
    assert_eq!(starts(l.hidden_before()), vec![960]);
    assert_eq!(l.hidden_after(), [] as [Note; 0]);
    assert_eq!(r.hidden_before(), [] as [Note; 0]);
    assert_eq!(starts(r.hidden_after()), vec![BAR - 960]);
    let mut both = absolute_all(l);
    both.extend(absolute_all(r));
    both.sort_unstable();
    assert_eq!(both, absolute_all(&c));
}

#[test]
fn join_adjacent_and_gapped_clips_keeps_outer_hidden_only() {
    let mut t = track();
    // 왼쪽 클립의 꼬리는 넣을 수 없으므로 두 마디로 만든 뒤 끝을 줄여 만든다
    let mut left = clip(0, 2 * BAR, &[note(0, 480, 60), note(BAR - 480, 960, 61)]);
    left.set_name("A");
    let a = t.insert_clip(left).unwrap();
    t.set_clip_bounds(a, Tick::ZERO, BAR).unwrap();
    let b = t
        .insert_clip(clip(BAR, BAR, &[note(0, 480, 62), note(960, 480, 63)]))
        .unwrap();
    // 맞닿은 두 클립: 왼쪽의 꼬리(끝 BAR+480)는 합친 클립에서 보통 노트
    t.join_clips(a, b).unwrap();
    assert!(t.clip(b).is_none());
    let c = t.clip(a).unwrap();
    assert_eq!((c.start(), c.length()), (Tick::ZERO, 2 * BAR));
    assert_eq!(c.name(), Some("A"));
    assert_eq!(starts(c.notes()), vec![0, BAR - 480, BAR, BAR + 960]);

    // 떨어진 이웃: 빈 자리는 합친 클립 안의 빈 구간
    let mut t = track();
    let a = t.insert_clip(clip(0, BAR, &[note(0, 480, 60)])).unwrap();
    let b = t
        .insert_clip(clip(3 * BAR, BAR, &[note(0, 480, 62), note(1920, 480, 63)]))
        .unwrap();
    // 안쪽 숨긴 노트를 만든다: 왼쪽 끝 뒤(0의 노트를 둔 채 길이 줄이기는 불가하므로 새 노트로), 오른쪽 시작 앞
    t.set_clip_bounds(a, Tick::ZERO, 480).unwrap(); // 숨길 것 없음
    t.set_clip_bounds(b, Tick::new(3 * BAR + 960), BAR - 960)
        .unwrap(); // 0의 노트가 앞에 숨음
    t.set_clip_bounds(b, Tick::new(3 * BAR + 960), 480).unwrap(); // 1920의 노트가 뒤에 숨음
    assert_eq!(starts(t.clip(b).unwrap().hidden_before()), vec![960]);
    assert_eq!(starts(t.clip(b).unwrap().hidden_after()), vec![960]);
    t.join_clips(a, b).unwrap();
    let c = t.clip(a).unwrap();
    assert_eq!((c.start(), c.length()), (Tick::ZERO, 3 * BAR + 960 + 480));
    assert_eq!(starts(c.notes()), vec![0]);
    // 오른쪽의 시작 앞(안쪽)은 버리고, 끝 뒤(바깥쪽)는 합친 클립의 끝 뒤로 남는다
    assert_eq!(c.hidden_before(), [] as [Note; 0]);
    assert_eq!(starts(c.hidden_after()), vec![3 * BAR + 1920]);
}

#[test]
fn join_rejects_non_neighbours_and_other_tracks() {
    let mut lane = track();
    let first = lane.insert_clip(clip(0, BAR, &[])).unwrap();
    let second = lane.insert_clip(clip(BAR, BAR, &[])).unwrap();
    let third = lane.insert_clip(clip(2 * BAR, BAR, &[])).unwrap();
    let before = lane.clone();
    // 사이에 클립이 있음
    assert_eq!(
        lane.join_clips(first, third),
        Err(ModelError::ClipsNotAdjacent)
    );
    // 순서가 거꾸로
    assert_eq!(
        lane.join_clips(second, first),
        Err(ModelError::ClipsNotAdjacent)
    );
    // 같은 클립
    assert_eq!(
        lane.join_clips(first, first),
        Err(ModelError::ClipsNotAdjacent)
    );
    // 없는 클립(다른 트랙의 클립 포함)
    let mut other = track();
    let foreign = other.insert_clip(clip(0, BAR, &[])).unwrap();
    assert_eq!(
        lane.join_clips(third, foreign),
        Err(ModelError::UnknownClip)
    );
    assert_eq!(lane, before);
    assert_eq!(lane.next_clip(first), Some(second));
    assert_eq!(lane.next_clip(third), None);
}

#[test]
fn join_undo_restores_both_clips_with_ids_and_redo_rejoins() {
    let mut lane = track();
    let first = lane.insert_clip(clip(0, BAR, &[note(0, 480, 60)])).unwrap();
    let second = lane
        .insert_clip(clip(2 * BAR, BAR, &[note(0, 480, 62)]))
        .unwrap();
    let (mut doc, tid) = doc_with(lane);
    let initial = doc.project().clone();

    doc.apply(
        vec![Edit::JoinClips {
            track: tid,
            left: first,
            right: second,
        }],
        None,
    )
    .unwrap();
    let joined = doc.project().clone();
    assert!(joined.track(tid).unwrap().clip(second).is_none());

    doc.undo().unwrap();
    assert_eq!(doc.project(), &initial);
    doc.redo().unwrap();
    assert_eq!(doc.project(), &joined);

    // 이웃이 아니면 편집이 실패하고 문서는 그대로
    let third = {
        doc.apply(
            vec![Edit::InsertClip {
                track: tid,
                clip: Box::new(clip(5 * BAR, BAR, &[])),
            }],
            None,
        )
        .unwrap();
        doc.project()
            .track(tid)
            .unwrap()
            .clips()
            .map(|(id, _)| id)
            .find(|id| *id != first)
            .unwrap()
    };
    let now = doc.project().clone();
    assert!(
        doc.apply(
            vec![Edit::JoinClips {
                track: tid,
                left: third,
                right: first,
            }],
            None,
        )
        .is_err()
    );
    assert_eq!(doc.project(), &now);
}

#[test]
fn move_clip_to_track_keeps_id_and_rejects_overlap() {
    let mut t1 = track();
    let id = t1.insert_clip(clip(0, BAR, &[note(0, 480, 60)])).unwrap();
    let mut t2 = track();
    t2.insert_clip(clip(4 * BAR, BAR, &[])).unwrap();
    let (a, b) = (t1.id(), t2.id());
    let mut p = Project::new();
    p.push_track(t1).unwrap();
    p.push_track(t2).unwrap();
    let mut d = Document::new(p, LIMIT).unwrap();
    let initial = d.project().clone();

    d.apply(
        vec![Edit::MoveClipToTrack {
            from: a,
            id,
            to: b,
            start: Tick::new(2 * BAR),
        }],
        None,
    )
    .unwrap();
    assert!(d.project().track(a).unwrap().clip(id).is_none());
    let moved = d.project().track(b).unwrap().clip(id).unwrap();
    assert_eq!(moved.start(), Tick::new(2 * BAR));
    assert_eq!(starts(moved.notes()), vec![0]);

    d.undo().unwrap();
    assert_eq!(d.project(), &initial);
    d.redo().unwrap();

    // 목적지 겹침, 없는 트랙, 없는 클립은 실패하고 문서는 그대로
    let now = d.project().clone();
    for edit in [
        Edit::MoveClipToTrack {
            from: b,
            id,
            to: b,
            start: Tick::new(4 * BAR + 1),
        },
        Edit::MoveClipToTrack {
            from: b,
            id,
            to: track().id(),
            start: Tick::ZERO,
        },
        Edit::MoveClipToTrack {
            from: a,
            id,
            to: b,
            start: Tick::ZERO,
        },
    ] {
        assert!(d.apply(vec![edit], None).is_err());
        assert_eq!(d.project(), &now);
    }
    // 같은 트랙 안 옮기기도 된다(MoveClip과 같음)
    d.apply(
        vec![Edit::MoveClipToTrack {
            from: b,
            id,
            to: b,
            start: Tick::new(6 * BAR),
        }],
        None,
    )
    .unwrap();
    assert_eq!(
        d.project().track(b).unwrap().clip(id).unwrap().start(),
        Tick::new(6 * BAR)
    );
}

#[test]
fn relocated_copy_keeps_hidden_notes_and_checks_overflow() {
    let (mut t, id) = one_clip_track();
    t.set_clip_bounds(id, Tick::new(BAR + 960), 1920).unwrap();
    let mut c = t.clip(id).unwrap().clone();
    c.set_name("후렴");
    let copy = c.relocated(Tick::new(8 * BAR)).unwrap();
    assert_eq!(copy.start(), Tick::new(8 * BAR));
    assert_eq!(copy.length(), c.length());
    assert_eq!(copy.notes(), c.notes());
    assert_eq!(copy.hidden_before(), c.hidden_before());
    assert_eq!(copy.hidden_after(), c.hidden_after());
    assert_eq!(copy.name(), Some("후렴"));
    // 숨긴 끝 뒤 노트의 절대 끝이 넘치면 거부
    assert_eq!(
        c.relocated(Tick::new(u64::MAX - 1920)),
        Err(ModelError::TickOverflow)
    );
}

#[test]
fn ksq_hidden_notes_round_trip() {
    let (mut t, id) = one_clip_track();
    t.set_clip_bounds(id, Tick::new(BAR + 960), 1920).unwrap();
    let mut p = Project::new();
    p.push_track(t).unwrap();
    let text = ksq::to_string(&p);
    assert!(text.contains("\"hidden_before\""), "{text}");
    assert!(text.contains("\"hidden_after\""), "{text}");
    let (back, warnings) = ksq::from_str(&text).unwrap();
    assert_eq!(warnings.len(), 0, "{warnings:?}");
    assert_eq!(ksq::to_string(&back), text);
    let original = p.tracks()[0].clips().next().unwrap().1;
    let read = back.tracks()[0].clips().next().unwrap().1;
    assert_eq!(read.notes(), original.notes());
    assert_eq!(read.hidden_before(), original.hidden_before());
    assert_eq!(read.hidden_after(), original.hidden_after());

    // 숨긴 노트가 없으면 키를 쓰지 않는다
    let mut q = Project::new();
    q.push_track(one_clip_track().0).unwrap();
    let plain = ksq::to_string(&q);
    assert!(!plain.contains("hidden_"), "{plain}");
}

#[test]
fn ksq_rejects_invalid_hidden_notes_with_path() {
    let cases = [
        // 끝 뒤 노트가 창 안에서 시작
        (
            r#"{"tracks": [{"clips": [{"start": 0, "length": 960, "hidden_after": [[480, 10, 60, 5]]}]}]}"#,
            "tracks[0].clips[0].hidden_after[0]",
        ),
        // 앞 노트의 거리 0
        (
            r#"{"tracks": [{"clips": [{"start": 960, "length": 960, "hidden_before": [[0, 10, 60, 5]]}]}]}"#,
            "tracks[0].clips[0].hidden_before[0]",
        ),
        // 끝 뒤 노트의 절대 끝이 u64를 넘음
        (
            r#"{"tracks": [{"clips": [{"start": 18446744073709550000, "length": 10, "hidden_after": [[2000, 10, 60, 5]]}]}]}"#,
            "tracks[0].clips[0].hidden_after[0]",
        ),
    ];
    for (text, path) in cases {
        let err = ksq::from_str(text).unwrap_err().to_string();
        assert!(err.contains(path), "{path} 기대: {err}");
    }
    // 바른 숨긴 노트는 읽힌다(앞 노트 거리는 델타 누적)
    let (p, _) = ksq::from_str(
        r#"{"tracks": [{"clips": [{"start": 960, "length": 960, "hidden_before": [[480, 10, 60, 5], [480, 10, 61, 5]], "hidden_after": [[960, 10, 62, 5]]}]}]}"#,
    )
    .unwrap();
    let c = p.tracks()[0].clips().next().unwrap().1;
    assert_eq!(starts(c.hidden_before()), vec![480, 960]);
    assert_eq!(starts(c.hidden_after()), vec![960]);
}
