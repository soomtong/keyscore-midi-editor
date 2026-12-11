//! S4-T2b 적대적 리뷰 1회차 시험.
//!
//! - `brk_`: 결정 글과 동작이 어긋나 실패한 채 남기는 시험
//! - `obs_`: 지금 동작을 고정해 지적·제안의 재현으로 쓰는 시험(통과)
//! - `rev_`: 깨뜨리려 했지만 못 깨뜨린 시험(통과)

use std::collections::BTreeMap;
use std::time::Instant;

use keyscore_core::arrange::{self, ArrangeError, ClipRef, duplicate_offset};
use keyscore_core::{
    Channel, Clip, ClipId, Document, Edit, MeterMap, ModelError, Note, OutputPort, Pitch, Project,
    Tick, TimeSignature, Track, TrackColor, Velocity,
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

fn sig(num: u8, den: u16) -> TimeSignature {
    TimeSignature::new(num, den).unwrap()
}

fn base_project() -> Project {
    let mut p = Project::new();
    for ch in [1u8, 1, 2] {
        p.push_track(Track::new(
            "t",
            Channel::new(ch).unwrap(),
            TrackColor::new(0).unwrap(),
        ))
        .unwrap();
    }
    p
}

/// (트랙 번호, 시작, 길이) 클립을 넣는다.
fn project(clips: &[(usize, u64, u64)]) -> Project {
    let mut p = base_project();
    for &(t, start, length) in clips {
        let mut c = Clip::new(Tick::new(start), length).unwrap();
        c.insert_note(note(0, 10, 60)).unwrap();
        p.track_mut(t).unwrap().insert_clip(c).unwrap();
    }
    p
}

fn cref(p: &Project, t: usize, k: usize) -> ClipRef {
    (p.tracks()[t].id(), p.tracks()[t].clips().nth(k).unwrap().0)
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

// ---------------------------------------------------------------------------------------------
// 결정 B와 박자표 변화
// ---------------------------------------------------------------------------------------------

/// 결정 4절 5는 배치 뷰의 한 스텝을 「선택 시작이 든 마디의 길이」라 적는다. 박자표가 마디 중간에서 바뀌면
/// (SMF 가져오기에서 생긴다, `MeterMap::rebuild`가 「짧은 마디도 한 마디」로 센다) 그 마디는 박자표의
/// 명목 길이보다 짧은데, `duplicate_offset`은 `signature_at(start).bar_ticks()`(명목 길이)를 쓴다.
#[test]
fn brk_duplicate_offset_uses_actual_length_of_truncated_bar() {
    let mut meter = MeterMap::new(sig(4, 4));
    // 마디 0은 [0, 1920)의 짧은 마디, 마디 1은 1920부터 3/4
    meter.set(Tick::new(1920), sig(3, 4));
    assert_eq!(
        arrange::next_bar_line(&meter, Tick::ZERO),
        Some(Tick::new(1920))
    );
    // 폭 2000 ≥ 실제 마디 길이 1920 → 한 마디 배수로 올림(3840). 지금은 명목 3840보다 짧다고 보아 2000
    assert_eq!(duplicate_offset(&meter, Tick::ZERO, 2000), 3840);
}

/// 선택이 박자표 변화를 걸치면 「시작 마디 길이의 배수」는 사본을 마디선에서 벗어나게 한다(B의 취지인
/// 「격자를 지킨다」가 깨진다). 결정 글과는 맞으므로 제안으로 적고 지금 동작만 고정한다.
#[test]
fn obs_duplicate_across_meter_change_lands_off_bar_line() {
    let mut p = project(&[(0, 3 * BAR, BAR), (0, 4 * BAR, 2880)]);
    p.meter_map_mut().set(Tick::new(4 * BAR), sig(3, 4));
    let targets = [cref(&p, 0, 0), cref(&p, 0, 1)];
    let (_, placed) = arrange::plan_duplicate(&p, &targets).unwrap();
    // 선택 [3BAR, 4BAR+2880)은 두 마디. 사본은 3BAR + 2·3840 = 4BAR + 3840에 놓이는데 3/4 마디선은
    // 4BAR + 2880·k라 마디선이 아니다. 「두 마디 뒤」는 4BAR + 2880 = 3BAR + 6720이다
    assert_eq!(placed[0].start, Tick::new(5 * BAR));
    let meter = p.meter_map();
    let line = arrange::prev_bar_line(meter, Tick::new(5 * BAR + 1)).unwrap();
    assert_ne!(line, Tick::new(5 * BAR), "사본 시작이 마디선이 아니다");
}

// ---------------------------------------------------------------------------------------------
// 결정 4절 1 「같은 양」과 트림
// ---------------------------------------------------------------------------------------------

/// 결정 4절 1은 밀기·트랙 옮기기·트림 모두 「선택 클립 전부에 같은 양을 적용」한다고 적는다. 끝 트림은
/// 대상마다 자기 끝의 다음 마디선으로 가서 양이 다르다(계획 「끝의 정의」 4는 대상마다로 적음). 밀기는
/// 4절 1을 따르고(같은 양), 트림은 4절 2를 따른다. 결정 글에 해석이 없다.
#[test]
fn obs_trim_end_moves_targets_by_different_amounts() {
    let p = project(&[(0, 0, BAR), (1, 0, BAR + 960)]);
    let targets = [cref(&p, 0, 0), cref(&p, 1, 0)];
    let after = applied(&p, arrange::plan_trim_end(&p, &targets, true).unwrap());
    // T0은 +3840, T1은 +2880
    assert_eq!(layout(&after)[0], vec![(0, 2 * BAR)]);
    assert_eq!(layout(&after)[1], vec![(0, 2 * BAR)]);
}

/// 밀기는 같은 양을 지키므로 기준 밖 대상이 마디선에서 벗어난다(박자표 변화 쪽). 보고서 한계와 같음.
#[test]
fn obs_nudge_keeps_same_delta_across_meter_change() {
    let mut p = project(&[(0, 3 * BAR, BAR), (1, 4 * BAR, 2880)]);
    p.meter_map_mut().set(Tick::new(4 * BAR), sig(3, 4));
    let targets = [cref(&p, 0, 0), cref(&p, 1, 0)];
    let after = applied(&p, arrange::plan_nudge(&p, &targets, true).unwrap());
    // T1 대상은 4BAR(마디선) → 5BAR. 3/4 마디선은 4BAR+2880이라 벗어난다
    assert_eq!(layout(&after)[1], vec![(5 * BAR, 2880)]);
}

// ---------------------------------------------------------------------------------------------
// 놓기·합치기
// ---------------------------------------------------------------------------------------------

/// 기준 자리보다 늦게 시작하는 항목이 있는 트랙에서, 그 항목 앞 빈 자리에 있던 기존 클립(어느 것과도
/// 겹치지 않음)이 항목 뒤로 밀려 순서가 바뀐다. 결정 4절 4 글과는 맞는다(보고서 한계 3).
#[test]
fn obs_place_pushes_untouched_clip_behind_later_item() {
    // T1: [BAR, 2BAR) 기존 클립. 놓을 것: T0 0, T1 3BAR(기준 0보다 늦음)
    let p = project(&[(1, BAR, BAR)]);
    let items = vec![
        (p.tracks()[0].id(), Clip::new(Tick::ZERO, BAR).unwrap()),
        (
            p.tracks()[1].id(),
            Clip::new(Tick::new(3 * BAR), BAR).unwrap(),
        ),
    ];
    let (edits, _) = arrange::plan_place(&p, items).unwrap();
    let after = applied(&p, edits);
    // 기존 클립은 4BAR로 밀려 놓은 클립 [3BAR, 4BAR) 뒤로 간다
    assert_eq!(layout(&after)[1], vec![(3 * BAR, BAR), (4 * BAR, BAR)]);
}

/// 대상이 둘 이상이지만 트랙마다 하나씩이면 아무것도 합치지 않는다(「하나면 다음 클립과」 규칙을 트랙마다
/// 쓰지 않음). 결정 4절 7 글과 맞음.
#[test]
fn obs_join_one_target_per_track_is_nothing_to_join() {
    let p = project(&[(0, 0, BAR), (0, BAR, BAR), (1, 0, BAR), (1, BAR, BAR)]);
    let targets = [cref(&p, 0, 0), cref(&p, 1, 0)];
    assert_eq!(
        arrange::plan_join(&p, &targets),
        Err(ArrangeError::NothingToJoin)
    );
}

// ---------------------------------------------------------------------------------------------
// u64 끝·포트·비용
// ---------------------------------------------------------------------------------------------

#[test]
fn rev_u64_edges_return_errors_without_panic() {
    let mut p = base_project();
    let last = u64::MAX - 100;
    let c = Clip::new(Tick::new(last), 60).unwrap();
    p.track_mut(0).unwrap().insert_clip(c).unwrap();
    let target = [cref(&p, 0, 0)];
    assert!(arrange::plan_nudge(&p, &target, true).is_err());
    assert!(arrange::plan_trim_end(&p, &target, true).is_err());
    assert!(arrange::plan_trim_start(&p, &target, false).is_err());
    assert!(arrange::plan_duplicate(&p, &target).is_err());
    // 놓기가 기존 클립을 u64 너머로 밀어야 하는 경우
    let item = vec![(
        p.tracks()[0].id(),
        Clip::new(Tick::new(last - 10), 100).unwrap(),
    )];
    assert!(matches!(
        arrange::plan_place(&p, item),
        Err(ArrangeError::Model(ModelError::TickOverflow))
    ));
    // 뒤로는 문제없이 계획된다
    let edits = arrange::plan_nudge(&p, &target, false).unwrap();
    let after = applied(&p, edits);
    let start = after.tracks()[0].clips().next().unwrap().1.start();
    assert!(start.get() < last);
}

#[test]
fn rev_move_track_reports_port_change_once_per_pair() {
    let mut p = project(&[(0, 0, BAR), (0, 2 * BAR, BAR)]);
    p.track_mut(1)
        .unwrap()
        .set_port(OutputPort::Named("ext".into()));
    let targets = [cref(&p, 0, 0), cref(&p, 0, 1)];
    let (_, changes) = arrange::plan_move_track(&p, &targets, true).unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].from, p.tracks()[0].id());
    assert_eq!(changes[0].to, p.tracks()[1].id());
}

/// 여러 트랙에 같은 시각으로 쌓인 대상을 한꺼번에 옮겨도(서로 비켜야 하는 순서) 계획된다.
#[test]
fn rev_move_track_stacked_targets_in_both_directions() {
    let p = project(&[(0, 0, BAR), (1, 0, BAR)]);
    let targets = [cref(&p, 0, 0), cref(&p, 1, 0)];
    let down = applied(&p, arrange::plan_move_track(&p, &targets, true).unwrap().0);
    assert_eq!(layout(&down), vec![vec![], vec![(0, BAR)], vec![(0, BAR)]]);
    let q = project(&[(1, 0, BAR), (2, 0, BAR)]);
    let up_targets = [cref(&q, 2, 0), cref(&q, 1, 0)];
    let up = applied(
        &q,
        arrange::plan_move_track(&q, &up_targets, false).unwrap().0,
    );
    assert_eq!(layout(&up), vec![vec![(0, BAR)], vec![(0, BAR)], vec![]]);
}

/// `checked`는 키마다 프로젝트 전체를 복제·적용한다. 노트 10만 개에서 계획 한 번의 시간을 잰다.
#[test]
fn rev_checked_cost_on_large_project() {
    let mut p = base_project();
    for k in 0..100u64 {
        let mut c = Clip::new(Tick::new(k * 2 * BAR), BAR).unwrap();
        for i in 0..1000u64 {
            c.insert_note(note(i * 3, 2, 60)).unwrap();
        }
        p.track_mut(0).unwrap().insert_clip(c).unwrap();
    }
    let target = [cref(&p, 0, 99)];
    let began = Instant::now();
    let edits = arrange::plan_nudge(&p, &target, true).unwrap();
    let took = began.elapsed();
    eprintln!("plan_nudge(노트 10만): {took:?}");
    assert_eq!(edits.len(), 1);
    assert!(took.as_millis() < 2000, "{took:?}");
}

// ---------------------------------------------------------------------------------------------
// 참조 모델과의 차등 시험: 계획이 Ok인지가 「결과가 유효한가」와 일치하고 결과 배치가 같은가
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
enum Op {
    Nudge(bool),
    Move(bool),
    TrimEnd(bool),
    TrimStart(bool),
}

/// 클립 id → (트랙 번호, 시작, 끝).
type State = BTreeMap<ClipId, (usize, u64, u64)>;

fn state(p: &Project) -> State {
    let mut out = BTreeMap::new();
    for (i, t) in p.tracks().iter().enumerate() {
        for (id, c) in t.clips() {
            out.insert(id, (i, c.start().get(), c.end()));
        }
    }
    out
}

/// 마디 시작 목록을 `bar_start`만으로 센다(`position`을 거치지 않는 독립 계산).
fn bar_lines(meter: &MeterMap) -> Vec<u64> {
    (0..64u64)
        .map_while(|b| meter.bar_start(b).map(Tick::get))
        .collect()
}

fn next_line(lines: &[u64], tick: u64) -> Option<u64> {
    lines.iter().copied().find(|l| *l > tick)
}

fn prev_line(lines: &[u64], tick: u64) -> Option<u64> {
    lines.iter().copied().rev().find(|l| *l < tick)
}

fn valid(st: &State, tracks: usize) -> bool {
    (0..tracks).all(|t| {
        let mut spans: Vec<(u64, u64)> = st
            .values()
            .filter(|v| v.0 == t)
            .map(|v| (v.1, v.2))
            .collect();
        spans.sort_unstable();
        spans.windows(2).all(|w| w[0].1 <= w[1].0)
    })
}

/// 결정 4절 1·2와 계획 「끝의 정의」 2–5를 글 그대로 옮긴 참조. `None`이면 거부해야 한다.
fn reference(p: &Project, op: Op, targets: &[ClipRef]) -> Option<State> {
    let lines = bar_lines(p.meter_map());
    let mut st = state(p);
    let anchor = targets.iter().map(|r| st[&r.1].1).min()?;
    let tracks = p.tracks().len();
    for r in targets {
        let (t, s, e) = st[&r.1];
        let new = match op {
            Op::Nudge(later) => {
                let to = if later {
                    next_line(&lines, anchor)?
                } else {
                    prev_line(&lines, anchor)?
                };
                let moved = s.checked_add(to)?.checked_sub(anchor)?;
                (t, moved, moved + (e - s))
            }
            Op::Move(down) => {
                let to = if down { t + 1 } else { t.checked_sub(1)? };
                (to < tracks).then_some((to, s, e))?
            }
            Op::TrimEnd(longer) => {
                let to = if longer {
                    next_line(&lines, e)?
                } else {
                    prev_line(&lines, e)?
                };
                (to > s).then_some((t, s, to))?
            }
            Op::TrimStart(earlier) => {
                let to = if earlier {
                    prev_line(&lines, s)?
                } else {
                    next_line(&lines, s)?
                };
                (to < e).then_some((t, to, e))?
            }
        };
        st.insert(r.1, new);
    }
    valid(&st, tracks).then_some(st)
}

fn run(p: &Project, op: Op, targets: &[ClipRef]) -> Result<Vec<Edit>, ArrangeError> {
    match op {
        Op::Nudge(later) => arrange::plan_nudge(p, targets, later),
        Op::Move(down) => arrange::plan_move_track(p, targets, down).map(|r| r.0),
        Op::TrimEnd(longer) => arrange::plan_trim_end(p, targets, longer),
        Op::TrimStart(earlier) => arrange::plan_trim_start(p, targets, earlier),
    }
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        any::<bool>().prop_map(Op::Nudge),
        any::<bool>().prop_map(Op::Move),
        any::<bool>().prop_map(Op::TrimEnd),
        any::<bool>().prop_map(Op::TrimStart),
    ]
}

/// 박자표: 4/4만, 4마디부터 3/4, 마디 중간(4BAR+1920)부터 3/4, 2마디부터 7/8.
fn meter_kind() -> impl Strategy<Value = u8> {
    0..4u8
}

fn set_meter(p: &mut Project, kind: u8) {
    let m = p.meter_map_mut();
    match kind {
        1 => m.set(Tick::new(4 * BAR), sig(3, 4)),
        2 => m.set(Tick::new(4 * BAR + 1920), sig(3, 4)),
        3 => m.set(Tick::new(2 * BAR), sig(7, 8)),
        _ => {}
    }
}

/// 클립이 적어 빈 자리가 많아야 Ok 계획이 자주 나온다(원 시험은 `MoveTrack` Ok가 512 가운데 9).
fn clips() -> impl Strategy<Value = Vec<(usize, u64, u64)>> {
    prop::collection::vec(
        (
            0..3usize,
            prop_oneof![3 => (0..24u64).prop_map(|h| h * BAR / 2), 1 => 0..12 * BAR],
            prop_oneof![3 => (1..4u64).prop_map(|h| h * BAR / 2), 1 => 1..2 * BAR],
        ),
        1..7,
    )
}

fn build(specs: &[(usize, u64, u64)], kind: u8) -> Project {
    let mut p = base_project();
    set_meter(&mut p, kind);
    for &(t, start, length) in specs {
        let _ = p
            .track_mut(t)
            .unwrap()
            .insert_clip(Clip::new(Tick::new(start), length).unwrap());
    }
    p
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2048))]

    #[test]
    fn rev_plans_agree_with_reference_model(
        specs in clips(),
        kind in meter_kind(),
        operation in op(),
        mask in 1..u32::MAX,
    ) {
        let p = build(&specs, kind);
        let targets: Vec<ClipRef> = p
            .tracks()
            .iter()
            .flat_map(|t| t.clips().map(move |(id, _)| (t.id(), id)))
            .enumerate()
            .filter(|(i, _)| mask & (1 << (i % 32)) != 0)
            .map(|(_, r)| r)
            .collect();
        let expected = reference(&p, operation, &targets);
        let got = run(&p, operation, &targets);
        match (expected, got) {
            (None, Err(_)) => {}
            (Some(want), Ok(edits)) => prop_assert_eq!(state(&applied(&p, edits)), want),
            (want, got) => prop_assert!(false, "{:?} 참조 {:?} ≠ 계획 {:?}", operation, want, got),
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1024))]

    /// 항목끼리 겹치지 않으면(트랙마다 하나) 놓기는 넘침이 없는 한 항상 계획되고, 기준 자리 앞에서 시작한
    /// 기존 클립은 그대로이며 놓인 클립과 겹치지 않는다.
    #[test]
    fn rev_place_with_disjoint_items_always_plans(
        specs in clips(),
        kind in meter_kind(),
        items in prop::collection::vec((0..12 * BAR, 1..3 * BAR), 1..=3),
    ) {
        let p = build(&specs, kind);
        let items: Vec<(keyscore_core::TrackId, Clip)> = items
            .into_iter()
            .enumerate()
            .map(|(t, (s, l))| (p.tracks()[t].id(), Clip::new(Tick::new(s), l).unwrap()))
            .collect();
        let planned = arrange::plan_place(&p, items);
        prop_assert!(planned.is_ok(), "{:?}", planned);
        let (edits, placed) = planned.unwrap();
        let after = applied(&p, edits);
        let anchor = placed.iter().map(|pl| pl.start.get()).min().unwrap();
        let before = state(&p);
        for (id, now) in state(&after) {
            if let Some(old) = before.get(&id).filter(|old| old.1 < anchor) {
                prop_assert_eq!(*old, now);
            }
        }
    }
}
