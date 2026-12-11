//! S4-T2a 적대적 리뷰 1회차 시험. `brk_` 접두 시험은 결함을 재현하며 실패한 채 남긴다. 나머지는
//! 깨뜨리기를 시도했으나 못 깨뜨린 사례와, 지금 동작을 기록하는 사례다.
//!
//! 공개 API만 쓴다.

use keyscore_core::{
    Channel, Clip, ClipId, CoalesceKey, Document, Edit, ModelError, Note, Pitch, Project, Tick,
    Track, TrackColor, TrackId, Velocity, ksq, transform,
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

fn track(name: &str) -> Track {
    Track::new(name, Channel::new(1).unwrap(), TrackColor::new(0).unwrap())
}

fn doc(tracks: Vec<Track>) -> Document {
    let mut p = Project::new();
    for t in tracks {
        p.push_track(t).unwrap();
    }
    Document::new(p, LIMIT).unwrap()
}

fn doc_clip(d: &Document, t: TrackId, id: ClipId) -> Clip {
    d.project().track(t).unwrap().clip(id).unwrap().clone()
}

/// 클립 창 안에서 실제로 울리는 (절대 시작, 절대 끝, 음높이). 꼬리는 클립 끝에서 자른다.
fn audible(t: &Track) -> Vec<(u64, u64, u8)> {
    let mut out = Vec::new();
    for (_, c) in t.clips() {
        let s = c.start().get();
        for n in c.notes() {
            out.push((
                s + n.start().get(),
                s + n.end().min(c.length()),
                n.pitch().get(),
            ));
        }
    }
    out.sort_unstable();
    out
}

/// 지금 동작 기록(제안 1): 창이 유효하고(끝이 u64 안) 노트의 절대 위치도 u64 안인데, 긴 노트가 시작 앞으로 숨을 때
/// 거리를 `Note::start`에 담느라 `거리 + 노트 길이`가 u64를 넘어 트림 전체가 `TickOverflow`로 거부된다.
/// `Track::set_clip_bounds` 문서는 「창이나 숨긴 노트의 절대 끝이 u64를 넘으면」만 넘침이라고 한다(노트의 절대 끝은
/// 1000). 창을 u64 끝 근처로, 노트는 0 근처에 둘 때만 생기는 극단 사례다. 실패해도 트랙은 그대로다.
#[test]
fn set_clip_bounds_far_window_with_long_head_note_is_rejected_as_overflow() {
    let mut t = track("Lead");
    let id = t.insert_clip(clip(0, 2000, &[note(0, 1000, 60)])).unwrap();
    let before = t.clone();
    let result = t.set_clip_bounds(id, Tick::new(u64::MAX - 10), 5);
    assert_eq!(result, Err(ModelError::TickOverflow));
    assert_eq!(t, before);
}

/// 못 깨뜨림: u64 끝 근처 클립의 시작 트림. 거리와 노트 길이의 합이 작으면 앞에 숨고 되돌리면 원본이다.
#[test]
fn set_clip_bounds_trim_start_near_u64_end_round_trips() {
    let start = u64::MAX - 100;
    let mut t = track("Lead");
    let id = t.insert_clip(clip(start, 50, &[note(0, 40, 60)])).unwrap();
    let before = t.clone();
    assert_eq!(t.set_clip_bounds(id, Tick::new(u64::MAX - 70), 20), Ok(()));
    assert_eq!(t.clip(id).unwrap().hidden_before().len(), 1);
    t.set_clip_bounds(id, Tick::new(start), 50).unwrap();
    assert_eq!(t, before);
}

/// 못 깨뜨림: 묶음 안에서 앞 편집(트림)이 성공하고 뒤 편집(합치기)이 실패하면 문서 전체가 그대로다.
#[test]
fn group_bounds_then_failing_join_rolls_back() {
    let mut t = track("Lead");
    let a = t
        .insert_clip(clip(0, BAR, &[note(0, 480, 60), note(1920, 480, 62)]))
        .unwrap();
    let tid = t.id();
    let mut d = doc(vec![t]);
    let before = d.project().clone();
    let result = d.apply(
        vec![
            Edit::SetClipBounds {
                track: tid,
                id: a,
                start: Tick::new(960),
                length: 960,
            },
            Edit::JoinClips {
                track: tid,
                left: a,
                right: a,
            },
        ],
        None,
    );
    assert_eq!(result, Err(ModelError::ClipsNotAdjacent));
    assert_eq!(d.project(), &before);
    assert_eq!(d.undo_len(), 0);
}

/// 못 깨뜨림: 한 묶음 안의 합치기 → 다른 트랙으로 옮기기 → 거기서 트림, 그리고 undo·redo 왕복.
#[test]
fn group_join_move_to_track_and_trim_round_trips() {
    let mut lead = track("Lead");
    let a = lead
        .insert_clip(clip(0, BAR, &[note(0, 480, 60), note(3000, 800, 61)]))
        .unwrap();
    let b = lead
        .insert_clip(clip(2 * BAR, BAR, &[note(100, 480, 62)]))
        .unwrap();
    let bass = track("Bass");
    let (lid, bid) = (lead.id(), bass.id());
    let mut d = doc(vec![lead, bass]);
    let start = d.project().clone();
    d.apply(
        vec![
            Edit::JoinClips {
                track: lid,
                left: a,
                right: b,
            },
            Edit::MoveClipToTrack {
                from: lid,
                id: a,
                to: bid,
                start: Tick::new(BAR),
            },
            Edit::SetClipBounds {
                track: bid,
                id: a,
                start: Tick::new(BAR + 1000),
                length: BAR,
            },
        ],
        None,
    )
    .unwrap();
    let end = d.project().clone();
    let moved = doc_clip(&d, bid, a);
    assert_eq!(moved.hidden_before().len(), 1);
    assert_eq!(moved.hidden_after().len(), 1);
    assert!(d.undo().unwrap());
    assert_eq!(d.project(), &start);
    assert!(d.redo().unwrap());
    assert_eq!(d.project(), &end);
}

/// 못 깨뜨림: 묶기(coalesce)로 합쳐진 두 단위(합치기, 트림)를 undo 한 번에 되돌린다.
#[test]
fn coalesced_join_and_trim_undo_at_once() {
    let mut t = track("Lead");
    let a = t.insert_clip(clip(0, BAR, &[note(0, 480, 60)])).unwrap();
    let b = t
        .insert_clip(clip(BAR, BAR, &[note(960, 480, 62)]))
        .unwrap();
    let tid = t.id();
    let mut d = doc(vec![t]);
    let start = d.project().clone();
    let key = Some(CoalesceKey(7));
    d.apply(
        vec![Edit::JoinClips {
            track: tid,
            left: a,
            right: b,
        }],
        key,
    )
    .unwrap();
    d.apply(
        vec![Edit::SetClipBounds {
            track: tid,
            id: a,
            start: Tick::new(480),
            length: BAR,
        }],
        key,
    )
    .unwrap();
    assert_eq!(d.undo_len(), 1);
    assert!(d.undo().unwrap());
    assert_eq!(d.project(), &start);
}

/// 못 깨뜨림: `from == to`의 트랙 옮기기는 같은 트랙 안 옮기기이고 undo가 원래 자리로 돌린다. 숨긴 노트도 따라간다.
#[test]
fn move_clip_to_same_track_round_trips_with_hidden_notes() {
    let mut t = track("Lead");
    let a = t
        .insert_clip(clip(BAR, 2 * BAR, &[note(0, 480, 60), note(BAR, 480, 62)]))
        .unwrap();
    t.set_clip_bounds(a, Tick::new(BAR + 480), 960).unwrap();
    let tid = t.id();
    let mut d = doc(vec![t]);
    let start = d.project().clone();
    let original = doc_clip(&d, tid, a);
    d.apply(
        vec![Edit::MoveClipToTrack {
            from: tid,
            id: a,
            to: tid,
            start: Tick::ZERO,
        }],
        None,
    )
    .unwrap();
    let moved = doc_clip(&d, tid, a);
    assert_eq!(moved.start(), Tick::ZERO);
    assert_eq!(moved.hidden_before(), original.hidden_before());
    assert_eq!(moved.hidden_after(), original.hidden_after());
    assert!(d.undo().unwrap());
    assert_eq!(d.project(), &start);
}

/// 못 깨뜨림: 다른 트랙으로 옮길 때 목적지 겹침이면 원본 트랙도 그대로다(원자성).
#[test]
fn move_clip_to_other_track_overlap_leaves_both_tracks_unchanged() {
    let mut lead = track("Lead");
    let a = lead.insert_clip(clip(0, BAR, &[note(0, 10, 60)])).unwrap();
    let mut bass = track("Bass");
    bass.insert_clip(clip(BAR, BAR, &[])).unwrap();
    let (lid, bid) = (lead.id(), bass.id());
    let mut d = doc(vec![lead, bass]);
    let before = d.project().clone();
    let result = d.apply(
        vec![Edit::MoveClipToTrack {
            from: lid,
            id: a,
            to: bid,
            start: Tick::new(BAR - 1),
        }],
        None,
    );
    assert!(matches!(result, Err(ModelError::ClipOverlap { .. })));
    assert_eq!(d.project(), &before);
}

/// 못 깨뜨림: `ReplaceNotes`가 늘리면서 넣은 `to`가 되살아난 숨긴 노트와 같은 값이어도 undo가 원본을 만든다.
#[test]
fn replace_notes_to_equal_to_revealed_hidden_note_undo_is_identity() {
    let mut t = track("Lead");
    let a = t
        .insert_clip(clip(0, 300, &[note(10, 10, 60), note(150, 10, 60)]))
        .unwrap();
    t.set_clip_bounds(a, Tick::ZERO, 100).unwrap();
    let tid = t.id();
    let mut d = doc(vec![t]);
    let start = d.project().clone();
    d.apply(
        vec![Edit::ReplaceNotes {
            track: tid,
            clip: a,
            length: 200,
            pairs: vec![(note(10, 10, 60), note(150, 10, 60))],
        }],
        None,
    )
    .unwrap();
    assert_eq!(
        doc_clip(&d, tid, a).notes(),
        [note(150, 10, 60), note(150, 10, 60)]
    );
    assert!(d.undo().unwrap());
    assert_eq!(d.project(), &start);
    assert!(d.redo().unwrap());
    assert!(d.undo().unwrap());
    assert_eq!(d.project(), &start);
}

/// 못 깨뜨림: `ExtendClip`이 되살린 노트를 다른 편집으로 바꾼 뒤 차례로 undo하면 원본이다.
#[test]
fn extend_reveal_then_edit_revealed_note_then_undo_all() {
    let mut t = track("Lead");
    let a = t
        .insert_clip(clip(0, 400, &[note(0, 10, 60), note(250, 100, 62)]))
        .unwrap();
    t.set_clip_bounds(a, Tick::ZERO, 100).unwrap();
    let tid = t.id();
    let mut d = doc(vec![t]);
    let start = d.project().clone();
    d.apply(
        vec![Edit::ExtendClip {
            track: tid,
            id: a,
            length: 300,
        }],
        None,
    )
    .unwrap();
    // 되살아난 노트는 [250, 350)로 꼬리다
    assert_eq!(doc_clip(&d, tid, a).notes()[1], note(250, 100, 62));
    d.apply(
        vec![Edit::ReplaceNote {
            track: tid,
            clip: a,
            from: note(250, 100, 62),
            to: note(120, 500, 62),
        }],
        None,
    )
    .unwrap();
    assert!(d.undo().unwrap());
    assert!(d.undo().unwrap());
    assert_eq!(d.project(), &start);
}

/// 지금 동작 기록(제안 2): 끝을 줄여 생긴 왼쪽 꼬리는 합치면 오른쪽 클립 자리에서 울린다. 결정 3절 3의 「합친 결과 =
/// 보이던 두 클립」 근거와 어긋난다(안쪽 숨긴 노트는 그 이유로 버리면서 꼬리는 되살린다).
#[test]
fn join_makes_trimmed_left_tail_audible_over_right_region() {
    let mut t = track("Lead");
    let a = t.insert_clip(clip(0, 300, &[note(0, 250, 60)])).unwrap();
    t.set_clip_bounds(a, Tick::ZERO, 100).unwrap();
    let b = t.insert_clip(clip(100, 200, &[note(0, 50, 64)])).unwrap();
    let before = audible(&t);
    assert_eq!(before, [(0, 100, 60), (100, 150, 64)]);
    t.join_clips(a, b).unwrap();
    assert_eq!(audible(&t), [(0, 250, 60), (100, 150, 64)]);
}

/// 지금 동작 기록(제안 3): 트림한 클립 끝에서 붙여넣기·Step 이어 쓰기(`insert_notes`의 `ExtendClip`)를 하면 숨겨
/// 둔 같은 자리 노트가 되살아나 새 노트와 겹친다. 계획 함수는 보이는 노트만 보고 덮어쓰기·밀기를 정한다.
#[test]
fn insert_notes_past_trimmed_end_stacks_on_revealed_hidden_note() {
    let mut t = track("Lead");
    let a = t
        .insert_clip(clip(0, 2 * BAR, &[note(BAR, 480, 60)]))
        .unwrap();
    t.set_clip_bounds(a, Tick::ZERO, BAR).unwrap();
    let tid = t.id();
    let mut d = doc(vec![t]);
    let edits = transform::insert_notes(d.project(), tid, a, &[note(BAR, 480, 67)]).unwrap();
    d.apply(edits, None).unwrap();
    let notes = doc_clip(&d, tid, a).notes().to_vec();
    assert_eq!(notes, [note(BAR, 480, 60), note(BAR, 480, 67)]);
}

/// 못 깨뜨림: `.ksq`의 정렬 안 된·중복 숨긴 노트는 정렬해 받고, 다시 쓰면 정규형이 되며 그다음 왕복은 같다.
#[test]
fn ksq_unsorted_and_duplicate_hidden_notes_are_normalized() {
    let text = r#"{"tracks": [{"clips": [{"start": 960, "length": 960,
        "hidden_after": [[2000, 10, 62, 5], [0, 10, 62, 5], [-1500, 10, 61, 5]]}]}]}"#;
    match ksq::from_str(text) {
        Ok((p, _)) => {
            let c = p.tracks()[0].clips().next().unwrap().1;
            let mut sorted = c.hidden_after().to_vec();
            sorted.sort();
            assert_eq!(c.hidden_after(), sorted.as_slice());
            let canon = ksq::to_string(&p);
            let (back, _) = ksq::from_str(&canon).unwrap();
            assert_eq!(ksq::to_string(&back), canon);
        }
        // 음수 델타를 거부하는 것도 바른 동작이다
        Err(e) => assert!(e.to_string().contains("hidden_after"), "{e}"),
    }
    let dup = r#"{"tracks": [{"clips": [{"start": 960, "length": 960,
        "hidden_before": [[5, 10, 62, 5], [0, 10, 62, 5]]}]}]}"#;
    let (p, _) = ksq::from_str(dup).unwrap();
    let c = p.tracks()[0].clips().next().unwrap().1;
    let distances: Vec<u64> = c.hidden_before().iter().map(|n| n.start().get()).collect();
    assert_eq!(distances, [5, 5]);
}

/// 못 깨뜨림: 앞 숨긴 노트의 거리가 클립 시작보다 커도(절대 위치 음수) 읽고, 왕복이 같다. 결정 2절 1이 허용한다.
#[test]
fn ksq_hidden_before_beyond_clip_start_round_trips() {
    let text = r#"{"tracks": [{"clips": [{"start": 10, "length": 960,
        "hidden_before": [[5000, 10, 62, 5]]}]}]}"#;
    let (p, _) = ksq::from_str(text).unwrap();
    let canon = ksq::to_string(&p);
    let (back, _) = ksq::from_str(&canon).unwrap();
    assert_eq!(
        back.tracks()[0].clips().next().unwrap().1.hidden_before()[0].start(),
        Tick::new(5000)
    );
    assert_eq!(ksq::to_string(&back), canon);
}

/// 못 깨뜨림: 분할 → 왼쪽 끝 늘리기(오른쪽을 치운 뒤) → undo 전부 = 원본. 분할이 왼쪽 끝 뒤 노트를 오른쪽에 넘겼으므로
/// 왼쪽을 늘려도 되살아날 노트가 없다.
#[test]
fn split_move_right_away_extend_left_reveals_nothing_and_undo_all() {
    let mut t = track("Lead");
    let a = t
        .insert_clip(clip(
            0,
            3 * BAR,
            &[note(0, 480, 60), note(2 * BAR, 480, 62)],
        ))
        .unwrap();
    t.set_clip_bounds(a, Tick::ZERO, BAR + 10).unwrap();
    let tid = t.id();
    let mut d = doc(vec![t]);
    let start = d.project().clone();
    d.apply(
        vec![Edit::SplitClip {
            track: tid,
            id: a,
            at: Tick::new(BAR),
        }],
        None,
    )
    .unwrap();
    let right = d.project().track(tid).unwrap().next_clip(a).unwrap();
    assert_eq!(doc_clip(&d, tid, right).hidden_after().len(), 1);
    d.apply(
        vec![Edit::MoveClip {
            track: tid,
            id: right,
            to: Tick::new(10 * BAR),
        }],
        None,
    )
    .unwrap();
    d.apply(
        vec![Edit::ExtendClip {
            track: tid,
            id: a,
            length: 3 * BAR,
        }],
        None,
    )
    .unwrap();
    assert_eq!(doc_clip(&d, tid, a).notes(), [note(0, 480, 60)]);
    while d.undo().unwrap() {}
    assert_eq!(d.project(), &start);
}

/// 못 깨뜨림: 이웃이 아닌(사이에 클립이 있는) 합치기를 undo 스택을 거쳐 만들 수 없다. 합친 뒤 오른쪽 원본 자리에
/// 다른 클립을 넣을 수 없으므로 unjoin의 `fits`가 어긋나지 않는다.
#[test]
fn join_then_insert_into_gap_is_rejected() {
    let mut t = track("Lead");
    let a = t.insert_clip(clip(0, BAR, &[])).unwrap();
    let b = t.insert_clip(clip(3 * BAR, BAR, &[])).unwrap();
    let tid = t.id();
    let mut d = doc(vec![t]);
    d.apply(
        vec![Edit::JoinClips {
            track: tid,
            left: a,
            right: b,
        }],
        None,
    )
    .unwrap();
    let result = d.apply(
        vec![Edit::InsertClip {
            track: tid,
            clip: Box::new(clip(BAR, BAR, &[])),
        }],
        None,
    );
    assert!(matches!(result, Err(ModelError::ClipOverlap { .. })));
    assert!(d.undo().unwrap());
    assert_eq!(d.project().track(tid).unwrap().clips().count(), 2);
}
