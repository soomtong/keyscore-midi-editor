//! S4-T2a 클립 조작의 속성 시험(단계 파일 S4-T2 테스트 게이트, S0-T2 결정 Q1 이월).
//!
//! - 임의 클립 조작 수열 뒤 겹침 없음·불변식, 실패한 편집은 문서 불변
//! - 트림 후 원래 창으로 = 원본, 분할 → 합치기 = 원본
//! - 전체 undo = 처음, 전체 redo = 끝
//! - 합치기·지우기가 없는 수열에서 노트의 절대 위치 다중집합 보존
//!
//! 공개 API만 쓴다.

use keyscore_core::{
    Channel, Clip, ClipId, Document, Edit, Note, Pitch, Project, Tick, Track, TrackColor, TrackId,
    Velocity,
};
use proptest::prelude::*;

const SPAN: u64 = 30_000;
const LIMIT: usize = 256 * 1024 * 1024;

/// 0 근처와 u64 끝 근처. 끝 근처가 없으면 숨긴 노트의 넘침 검사가 발동하지 않는다.
fn tick() -> impl Strategy<Value = u64> {
    prop_oneof![4 => 0..SPAN, 1 => (u64::MAX - 8_000)..=u64::MAX]
}

#[derive(Debug, Clone)]
enum Op {
    InsertClip {
        track: usize,
        start: u64,
        length: u64,
    },
    RemoveClip {
        track: usize,
        pick: usize,
    },
    MoveClip {
        track: usize,
        pick: usize,
        start: u64,
    },
    /// 창: 시작을 `shift`만큼(음수면 앞으로), 길이는 `length`.
    Bounds {
        track: usize,
        pick: usize,
        shift: i64,
        length: u64,
    },
    Split {
        track: usize,
        pick: usize,
        offset: u64,
    },
    Join {
        track: usize,
        pick: usize,
    },
    ToTrack {
        track: usize,
        pick: usize,
        to: usize,
        start: u64,
    },
    InsertNote {
        track: usize,
        pick: usize,
        start: u64,
        length: u32,
        pitch: u8,
    },
    Extend {
        track: usize,
        pick: usize,
        extra: u64,
    },
}

impl Op {
    /// 창만 바꾸고 클립을 옮기지 않는 연산인가(속성 21: 노트의 절대 위치 보존).
    fn window_only(&self) -> bool {
        matches!(
            self,
            Op::Bounds { .. } | Op::Split { .. } | Op::Extend { .. }
        )
    }

    /// 노트를 잃거나 만들지 않는 연산인가(속성 21: 위치를 뺀 노트 내용 보존).
    fn conserves(&self) -> bool {
        matches!(
            self,
            Op::MoveClip { .. }
                | Op::Bounds { .. }
                | Op::Split { .. }
                | Op::ToTrack { .. }
                | Op::Extend { .. }
        )
    }
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        3 => (0..2usize, tick(), 1..6_000u64)
            .prop_map(|(track, start, length)| Op::InsertClip { track, start, length }),
        1 => (0..2usize, any::<usize>()).prop_map(|(track, pick)| Op::RemoveClip { track, pick }),
        2 => (0..2usize, any::<usize>(), tick())
            .prop_map(|(track, pick, start)| Op::MoveClip { track, pick, start }),
        5 => (0..2usize, any::<usize>(), -4_000i64..4_000, 0..7_000u64)
            .prop_map(|(track, pick, shift, length)| Op::Bounds { track, pick, shift, length }),
        2 => (0..2usize, any::<usize>(), 0..6_000u64)
            .prop_map(|(track, pick, offset)| Op::Split { track, pick, offset }),
        2 => (0..2usize, any::<usize>()).prop_map(|(track, pick)| Op::Join { track, pick }),
        2 => (0..2usize, any::<usize>(), 0..2usize, tick())
            .prop_map(|(track, pick, to, start)| Op::ToTrack { track, pick, to, start }),
        5 => (0..2usize, any::<usize>(), 0..6_000u64, 1..2_000u32, 0..=127u8)
            .prop_map(|(track, pick, start, length, pitch)| Op::InsertNote { track, pick, start, length, pitch }),
        2 => (0..2usize, any::<usize>(), 0..4_000u64)
            .prop_map(|(track, pick, extra)| Op::Extend { track, pick, extra }),
    ]
}

fn new_track() -> Track {
    Track::new("t", Channel::new(1).unwrap(), TrackColor::new(0).unwrap())
}

fn initial() -> Project {
    let mut p = Project::new();
    p.push_track(new_track()).unwrap();
    p.push_track(new_track()).unwrap();
    p
}

fn note(start: u64, length: u32, pitch: u8) -> Note {
    Note::new(
        Tick::new(start),
        length,
        Pitch::new(pitch).unwrap(),
        Velocity::new(100 << 9),
    )
    .unwrap()
}

fn track_id(p: &Project, i: usize) -> TrackId {
    p.tracks()[i % p.tracks().len()].id()
}

fn pick(p: &Project, track: TrackId, pick: usize) -> Option<(ClipId, Clip)> {
    let t = p.track(track)?;
    let n = t.clips().count();
    if n == 0 {
        return None;
    }
    t.clips().nth(pick % n).map(|(id, c)| (id, c.clone()))
}

#[allow(clippy::too_many_lines, reason = "연산 변형마다 한 갈래인 변환 표")]
/// 편집으로 바꾼다. 고를 클립이 없거나 값이 범위 밖이면 `None`(건너뜀). 실패할 편집은 그대로 낸다.
fn to_edit(p: &Project, op: &Op) -> Option<Edit> {
    Some(match *op {
        Op::InsertClip {
            track,
            start,
            length,
        } => Edit::InsertClip {
            track: track_id(p, track),
            clip: Box::new(Clip::new(Tick::new(start), length).ok()?),
        },
        Op::RemoveClip { track, pick: k } => {
            let t = track_id(p, track);
            Edit::RemoveClip {
                track: t,
                id: pick(p, t, k)?.0,
            }
        }
        Op::MoveClip {
            track,
            pick: k,
            start,
        } => {
            let t = track_id(p, track);
            Edit::MoveClip {
                track: t,
                id: pick(p, t, k)?.0,
                to: Tick::new(start),
            }
        }
        Op::Bounds {
            track,
            pick: k,
            shift,
            length,
        } => {
            let t = track_id(p, track);
            let (id, c) = pick(p, t, k)?;
            let start = c.start().get().checked_add_signed(shift)?;
            Edit::SetClipBounds {
                track: t,
                id,
                start: Tick::new(start),
                length,
            }
        }
        Op::Split {
            track,
            pick: k,
            offset,
        } => {
            let t = track_id(p, track);
            let (id, c) = pick(p, t, k)?;
            Edit::SplitClip {
                track: t,
                id,
                at: Tick::new(c.start().get().checked_add(offset)?),
            }
        }
        Op::Join { track, pick: k } => {
            let t = track_id(p, track);
            let (left, _) = pick(p, t, k)?;
            let right = p.track(t)?.next_clip(left).unwrap_or(left);
            Edit::JoinClips {
                track: t,
                left,
                right,
            }
        }
        Op::ToTrack {
            track,
            pick: k,
            to,
            start,
        } => {
            let t = track_id(p, track);
            Edit::MoveClipToTrack {
                from: t,
                id: pick(p, t, k)?.0,
                to: track_id(p, to),
                start: Tick::new(start),
            }
        }
        Op::InsertNote {
            track,
            pick: k,
            start,
            length,
            pitch,
        } => {
            let t = track_id(p, track);
            let (id, c) = pick(p, t, k)?;
            Edit::InsertNote {
                track: t,
                clip: id,
                note: note(start % c.length(), length, pitch),
            }
        }
        Op::Extend {
            track,
            pick: k,
            extra,
        } => {
            let t = track_id(p, track);
            let (id, c) = pick(p, t, k)?;
            Edit::ExtendClip {
                track: t,
                id,
                length: c.length().checked_add(extra)?,
            }
        }
    })
}

/// 공개 API로 관찰한 불변식(계획 「불변식」).
fn check(p: &Project) -> Result<(), String> {
    for t in p.tracks() {
        let clips: Vec<(ClipId, &Clip)> = t.clips().collect();
        for (_, c) in &clips {
            let s = c.start().get();
            if c.length() == 0 || s.checked_add(c.length()).is_none() {
                return Err(format!("창: {c:?}"));
            }
            for n in c.notes() {
                if n.start().get() >= c.length() || s.checked_add(n.end()).is_none() {
                    return Err(format!("보이는 노트: {n:?} in {c:?}"));
                }
            }
            for n in c.hidden_after() {
                if n.start().get() < c.length() || s.checked_add(n.end()).is_none() {
                    return Err(format!("끝 뒤 노트: {n:?} in {c:?}"));
                }
            }
            for n in c.hidden_before() {
                if n.start().get() == 0 {
                    return Err(format!("앞 노트 거리 0: {n:?} in {c:?}"));
                }
            }
            for list in [c.notes(), c.hidden_after(), c.hidden_before()] {
                if !list.windows(2).all(|w| w[0] <= w[1]) {
                    return Err(format!("정렬: {c:?}"));
                }
            }
        }
        for w in clips.windows(2) {
            if w[0].1.end() > w[1].1.start().get() {
                return Err(format!("겹침: {:?} / {:?}", w[0].1, w[1].1));
            }
        }
    }
    Ok(())
}

/// 프로젝트의 모든 노트(보이는 + 숨긴)를 트랙 위 절대 위치로. 앞 노트는 부호 있는 위치.
fn absolute_content(p: &Project) -> Vec<(i128, u32, u8)> {
    let mut out = Vec::new();
    for t in p.tracks() {
        for (_, c) in t.clips() {
            let s = i128::from(c.start().get());
            for n in c.notes().iter().chain(c.hidden_after()) {
                out.push((s + i128::from(n.start().get()), n.length(), n.pitch().get()));
            }
            for n in c.hidden_before() {
                out.push((s - i128::from(n.start().get()), n.length(), n.pitch().get()));
            }
        }
    }
    out.sort_unstable();
    out
}

/// 위치를 뺀 노트 내용(길이, 음높이)의 다중집합. 클립을 옮기면 위치는 바뀌지만 노트는 잃지 않는다.
fn note_identities(p: &Project) -> Vec<(u32, u8)> {
    let mut out: Vec<_> = absolute_content(p)
        .into_iter()
        .map(|(_, length, pitch)| (length, pitch))
        .collect();
    out.sort_unstable();
    out
}

/// 수열을 문서에 적용한다. 성공한 편집 수를 돌려준다. 실패한 편집은 문서를 바꾸지 않아야 한다.
fn run(d: &mut Document, ops: &[Op]) -> Result<usize, TestCaseError> {
    let mut applied = 0;
    for op in ops {
        let Some(edit) = to_edit(d.project(), op) else {
            continue;
        };
        let before = d.project().clone();
        if d.apply(vec![edit], None).is_ok() {
            applied += 1;
        } else {
            prop_assert_eq!(
                d.project(),
                &before,
                "실패한 편집이 문서를 바꿨다: {:?}",
                op
            );
        }
        prop_assert!(
            check(d.project()).is_ok(),
            "{:?} 뒤: {:?}",
            op,
            check(d.project())
        );
    }
    Ok(applied)
}

/// 노트 몇 개를 담은 클립(길이 `length`, 노트 시작은 클립 안, 끝도 클립 안).
fn filled_clip() -> impl Strategy<Value = Clip> {
    (
        0..SPAN,
        2_000..6_000u64,
        prop::collection::vec((0..6_000u64, 1..1_500u32, 0..=127u8), 0..12),
    )
        .prop_map(|(start, length, notes)| {
            let mut c = Clip::new(Tick::new(start), length).unwrap();
            for (s, l, pitch) in notes {
                let s = s % length;
                let l = u32::try_from(u64::from(l).min(length - s)).unwrap();
                c.insert_note(note(s, l, pitch)).unwrap();
            }
            c
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn clip_ops_random_sequence_preserve_invariants(ops in prop::collection::vec(op(), 0..80)) {
        let mut d = Document::new(initial(), LIMIT).unwrap();
        run(&mut d, &ops)?;
    }

    #[test]
    fn clip_ops_undo_all_restores_project_and_redo_all_replays(ops in prop::collection::vec(op(), 0..60)) {
        let start = initial();
        let mut d = Document::new(start.clone(), LIMIT).unwrap();
        let applied = run(&mut d, &ops)?;
        let end = d.project().clone();
        for _ in 0..applied {
            prop_assert!(d.undo().unwrap());
        }
        prop_assert_eq!(d.project(), &start);
        for _ in 0..applied {
            prop_assert!(d.redo().unwrap());
        }
        prop_assert_eq!(d.project(), &end);
    }

    #[test]
    fn clip_ops_without_join_preserve_absolute_note_content(
        clips in prop::collection::vec(filled_clip(), 1..4),
        ops in prop::collection::vec(op(), 0..60),
    ) {
        let mut p = initial();
        for (i, c) in clips.into_iter().enumerate() {
            // 겹치면 그 클립은 넣지 않는다
            let _ = p.track_mut(i % 2).unwrap().insert_clip(c);
        }
        let content = absolute_content(&p);
        let identities = note_identities(&p);
        let mut d = Document::new(p, LIMIT).unwrap();
        // 창 연산만: 절대 위치까지 같다
        let window: Vec<Op> = ops.iter().filter(|o| o.window_only()).cloned().collect();
        run(&mut d, &window)?;
        prop_assert_eq!(absolute_content(d.project()), content);
        // 옮기기를 섞어도 노트를 잃거나 만들지 않는다
        let conserving: Vec<Op> = ops.into_iter().filter(Op::conserves).collect();
        run(&mut d, &conserving)?;
        prop_assert_eq!(note_identities(d.project()), identities);
    }

    #[test]
    fn clip_trim_then_restore_bounds_is_identity(
        c in filled_clip(),
        windows in prop::collection::vec((-3_000i64..3_000, 1..8_000u64), 1..8),
    ) {
        let mut t = new_track();
        let id = t.insert_clip(c.clone()).unwrap();
        for (shift, length) in windows {
            let Some(start) = c.start().get().checked_add_signed(shift) else { continue };
            let _ = t.set_clip_bounds(id, Tick::new(start), length);
        }
        t.set_clip_bounds(id, c.start(), c.length()).unwrap();
        prop_assert_eq!(t.clip(id).unwrap(), &c);
    }

    #[test]
    fn clip_split_then_join_is_identity(
        c in filled_clip(),
        windows in prop::collection::vec((-3_000i64..3_000, 1..8_000u64), 0..4),
        at in 1..8_000u64,
    ) {
        let mut t = new_track();
        let id = t.insert_clip(c.clone()).unwrap();
        // 숨긴 노트와 꼬리를 만든다
        for (shift, length) in windows {
            let Some(start) = c.start().get().checked_add_signed(shift) else { continue };
            let _ = t.set_clip_bounds(id, Tick::new(start), length);
        }
        let before = t.clip(id).unwrap().clone();
        let at = before.start().get() + 1 + at % before.length().max(2).saturating_sub(1).max(1);
        let Ok(right) = t.split_clip(id, Tick::new(at)) else { return Ok(()) };
        t.join_clips(id, right).unwrap();
        prop_assert_eq!(t.clip(id).unwrap(), &before);
        prop_assert_eq!(t.clips().count(), 1);
    }
}
