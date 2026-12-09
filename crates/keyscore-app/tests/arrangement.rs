//! S4-T1a 배치 뷰의 순수 계산(REQ 5.10, 5.11): 장면, 커서 이동, 클릭 자리, 첫 소절 가사, 클립 선택.
//!
//! 기대값은 정수 틱·줄에서 정확히 계산되므로 부동소수 비교를 그대로 쓴다.
#![allow(clippy::float_cmp, clippy::many_single_char_names)]

use keyscore_app::arrangement::scene::{self, LineKind, Rect, Scene, SceneInput};
use keyscore_app::arrangement::{
    ArrangementMove, ClipSelection, LYRIC_MAX_CHARS, Viewport, click_tick, first_bar_lyrics,
    moved_tick,
};
use keyscore_core::{
    Channel, Clip, MeterMap, Note, Pitch, Project, Tick, TimeSignature, Track, TrackColor, Velocity,
};

const QUARTER: u64 = 960;
const BAR: u64 = QUARTER * 4;

fn note(start: u64, len: u32) -> Note {
    Note::new(
        Tick::new(start),
        len,
        Pitch::new(60).unwrap(),
        Velocity::from_midi1(100).unwrap(),
    )
    .unwrap()
}

fn clip(start: u64, length: u64) -> Clip {
    Clip::new(Tick::new(start), length).unwrap()
}

fn track(name: &str, color: u8) -> Track {
    Track::new(
        name,
        Channel::new(1).unwrap(),
        TrackColor::new(color).unwrap(),
    )
}

/// T0(색 0): A [0, 2마디) 「Verse」 가사 반·짝·별, B [3, 4마디) 색 5. T1(색 2): C [1, 2마디).
fn project() -> Project {
    let mut t0 = track("T0", 0);
    let mut a = clip(0, 2 * BAR);
    a.set_name("Verse");
    a.insert_note(note(0, 480).with_lyric("반")).unwrap();
    a.insert_note(note(QUARTER, 480).with_lyric("짝")).unwrap();
    a.insert_note(note(2 * QUARTER, 480)).unwrap();
    a.insert_note(note(BAR, 480).with_lyric("별")).unwrap();
    t0.insert_clip(a).unwrap();
    let mut b = clip(3 * BAR, BAR);
    b.set_color(Some(TrackColor::new(5).unwrap()));
    t0.insert_clip(b).unwrap();
    let mut t1 = track("T1", 2);
    t1.insert_clip(clip(BAR, BAR)).unwrap();
    let mut p = Project::new();
    p.push_track(t0).unwrap();
    p.push_track(t1).unwrap();
    p
}

fn vp(first_tick: f64, px_per_tick: f64, first_row: f32, row_height: f32) -> Viewport {
    Viewport {
        first_tick,
        px_per_tick,
        width: 960.0,
        first_row,
        row_height,
        height: 400.0,
    }
}

const PPT: f64 = 0.025;

fn build_with(
    p: &Project,
    meter: &MeterMap,
    cursor: Option<(usize, Tick)>,
    selection: &ClipSelection,
    playhead: Option<Tick>,
    viewport: Viewport,
) -> Scene {
    let mut out = Scene::default();
    scene::build(
        &SceneInput {
            tracks: p.tracks(),
            meter,
            cursor,
            selection,
            playhead,
            viewport,
        },
        &mut out,
    );
    out
}

fn build(p: &Project, viewport: Viewport) -> Scene {
    build_with(
        p,
        &MeterMap::default(),
        None,
        &ClipSelection::default(),
        None,
        viewport,
    )
}

fn ids(p: &Project) -> Vec<(keyscore_core::TrackId, keyscore_core::ClipId)> {
    p.tracks()
        .iter()
        .flat_map(|t| t.clips().map(move |(id, _)| (t.id(), id)))
        .collect()
}

#[test]
fn scene_rows_follow_tracks_and_viewport() {
    let p = project();
    let s = build(&p, vp(0.0, PPT, 0.0, 40.0));
    let rows: Vec<(usize, f32, f32)> = s.rows.iter().map(|r| (r.row, r.rect.y, r.rect.h)).collect();
    assert_eq!(rows, vec![(0, 0.0, 40.0), (1, 40.0, 40.0)]);
    assert!(s.rows.iter().all(|r| r.rect.x == 0.0 && r.rect.w == 960.0));
    // 첫 줄이 1이면 줄 0은 위로 사라진다
    let s = build(&p, vp(0.0, PPT, 1.0, 40.0));
    let rows: Vec<(usize, f32)> = s.rows.iter().map(|r| (r.row, r.rect.y)).collect();
    assert_eq!(rows, vec![(1, 0.0)]);
    // 반 줄 스크롤: 줄 0은 일부만 보인다
    let s = build(&p, vp(0.0, PPT, 0.5, 40.0));
    let rows: Vec<(usize, f32)> = s.rows.iter().map(|r| (r.row, r.rect.y)).collect();
    assert_eq!(rows, vec![(0, -20.0), (1, 20.0)]);
}

#[test]
fn scene_clip_rects_match_ticks_and_rows() {
    let p = project();
    let s = build(&p, vp(0.0, PPT, 0.0, 40.0));
    let rects: Vec<(usize, Rect)> = s.clips.iter().map(|c| (c.row, c.rect)).collect();
    assert_eq!(
        rects,
        vec![
            (
                0,
                Rect {
                    x: 0.0,
                    y: 2.0,
                    w: 191.0,
                    h: 36.0
                }
            ),
            (
                0,
                Rect {
                    x: 288.0,
                    y: 2.0,
                    w: 95.0,
                    h: 36.0
                }
            ),
            (
                1,
                Rect {
                    x: 96.0,
                    y: 42.0,
                    w: 95.0,
                    h: 36.0
                }
            ),
        ]
    );
    let all = ids(&p);
    assert_eq!(
        s.clips
            .iter()
            .map(|c| (c.track, c.clip))
            .collect::<Vec<_>>(),
        all
    );
    // 2.5마디부터: A·C는 끝이 왼쪽 끝 앞이라 빠지고 B만 남는다
    let s = build(&p, vp(2.5 * 3840.0, PPT, 0.0, 40.0));
    assert_eq!(s.clips.len(), 1);
    assert_eq!(s.clips[0].rect.x, 48.0);
    // 1마디부터: A는 일부만 보여도 들어간다(x 음수)
    let s = build(&p, vp(3840.0, PPT, 0.0, 40.0));
    assert_eq!(s.clips[0].rect.x, -96.0);
    // 오른쪽 끝 넘어 시작하는 클립은 빠진다: 폭 200 px(약 2마디)
    let mut narrow = vp(0.0, PPT, 0.0, 40.0);
    narrow.width = 200.0;
    let s = build(&p, narrow);
    assert_eq!(s.clips.len(), 2, "B(3마디)는 오른쪽 밖");
}

#[test]
fn scene_clip_color_falls_back_to_track_color() {
    let p = project();
    let s = build(&p, vp(0.0, PPT, 0.0, 40.0));
    let colors: Vec<u8> = s.clips.iter().map(|c| c.color.index()).collect();
    assert_eq!(colors, vec![0, 5, 2]);
}

#[test]
fn scene_marks_selected_and_current_clip() {
    let p = project();
    let all = ids(&p);
    let mut selection = ClipSelection::all(&p);
    selection.retain_existing(&p);
    // B만 고른 선택: 전체에서 A·C를 지운 프로젝트로 만든다
    let mut only_b = p.clone();
    let t0 = p.tracks()[0].id();
    let t1 = p.tracks()[1].id();
    only_b.track_by_id_mut(t0).unwrap().remove_clip(all[0].1);
    only_b.track_by_id_mut(t1).unwrap().remove_clip(all[2].1);
    let mut sel_b = ClipSelection::all(&p);
    sel_b.retain_existing(&only_b);
    assert_eq!(sel_b.len(), 1);
    let s = build_with(
        &p,
        &MeterMap::default(),
        Some((0, Tick::new(BAR))),
        &sel_b,
        None,
        vp(0.0, PPT, 0.0, 40.0),
    );
    let flags: Vec<(bool, bool)> = s.clips.iter().map(|c| (c.selected, c.current)).collect();
    // A: 커서가 든 클립, B: 선택, C: 커서 틱을 품지만 커서 줄이 아니다
    assert_eq!(flags, vec![(false, true), (true, false), (false, false)]);
    // 클립 끝 틱은 그 클립 밖이다
    let s = build_with(
        &p,
        &MeterMap::default(),
        Some((0, Tick::new(2 * BAR))),
        &selection,
        None,
        vp(0.0, PPT, 0.0, 40.0),
    );
    assert!(s.clips.iter().all(|c| !c.current));
    assert!(s.clips.iter().all(|c| c.selected));
}

#[test]
fn scene_bar_lines_and_beats_when_wide() {
    let p = project();
    let s = build(&p, vp(0.0, PPT, 0.0, 40.0));
    let bars = s.lines.iter().filter(|l| l.kind == LineKind::Bar).count();
    let beats = s.lines.iter().filter(|l| l.kind == LineKind::Beat).count();
    assert_eq!((bars, beats), (10, 30), "960 px = 10마디, 박 24 px");
    // 박이 8 px보다 좁으면 마디선만
    let s = build(&p, vp(0.0, 0.005, 0.0, 40.0));
    assert!(s.lines.iter().all(|l| l.kind == LineKind::Bar));
    assert_eq!(s.lines.len(), 50, "960 px = 50마디");
    // 박자표가 2마디에서 3/4로 바뀐다
    let mut meter = MeterMap::default();
    meter.set(Tick::new(2 * BAR), TimeSignature::new(3, 4).unwrap());
    let mut v = vp(0.0, PPT, 0.0, 40.0);
    v.width = 300.0; // 12000틱
    let s = build_with(&p, &meter, None, &ClipSelection::default(), None, v);
    let lines: Vec<(u64, LineKind)> = s.lines.iter().map(|l| (l.tick.get(), l.kind)).collect();
    let b = LineKind::Bar;
    let t = LineKind::Beat;
    assert_eq!(
        lines,
        vec![
            (0, b),
            (960, t),
            (1920, t),
            (2880, t),
            (3840, b),
            (4800, t),
            (5760, t),
            (6720, t),
            (7680, b),
            (8640, t),
            (9600, t),
            (10560, b),
            (11520, t),
        ]
    );
    assert_eq!(s.lines[4].x, 96.0);
}

#[test]
fn scene_cursor_and_playhead_positions() {
    let p = project();
    let s = build_with(
        &p,
        &MeterMap::default(),
        Some((1, Tick::new(BAR))),
        &ClipSelection::default(),
        Some(Tick::new(3000)),
        vp(0.0, PPT, 0.0, 40.0),
    );
    assert_eq!(
        s.cursor,
        Some(Rect {
            x: 95.0,
            y: 40.0,
            w: 2.0,
            h: 40.0
        })
    );
    assert_eq!(
        s.cursor_row,
        Some(Rect {
            x: 0.0,
            y: 40.0,
            w: 960.0,
            h: 40.0
        })
    );
    assert_eq!(s.playhead, Some(75.0));
    // 커서 틱이 오른쪽 밖이면 막대는 없고 줄 강조는 남는다. 재생 헤드도 밖이면 없다
    let s = build_with(
        &p,
        &MeterMap::default(),
        Some((0, Tick::new(100 * BAR))),
        &ClipSelection::default(),
        Some(Tick::new(100 * BAR)),
        vp(0.0, PPT, 0.0, 40.0),
    );
    assert_eq!(s.cursor, None);
    assert!(s.cursor_row.is_some());
    assert_eq!(s.playhead, None);
    // 커서 줄이 위로 스크롤되어 사라지면 둘 다 없다
    let s = build_with(
        &p,
        &MeterMap::default(),
        Some((0, Tick::new(BAR))),
        &ClipSelection::default(),
        None,
        vp(0.0, PPT, 1.0, 40.0),
    );
    assert_eq!((s.cursor, s.cursor_row), (None, None));
}

#[test]
fn scene_labels_only_for_wide_clips() {
    let p = project();
    let all = ids(&p);
    let s = build(&p, vp(0.0, PPT, 0.0, 40.0));
    assert_eq!(s.labels.len(), 3);
    assert!(s.labels.iter().all(|l| l.lyric_line));
    // 0.005 px/틱: 한 마디 19.2 px라 1마디 클립(B, C)은 글이 없다
    let s = build(&p, vp(0.0, 0.005, 0.0, 40.0));
    assert_eq!(
        s.labels.iter().map(|l| l.clip).collect::<Vec<_>>(),
        vec![all[0].1]
    );
    // 줄이 낮으면 가사 줄이 없다
    let s = build(&p, vp(0.0, PPT, 0.0, 20.0));
    assert!(s.labels.iter().all(|l| !l.lyric_line));
    // 글 자리는 뷰포트로 자른 보이는 부분이다
    let s = build(&p, vp(3840.0, PPT, 0.0, 40.0));
    let a = s.labels.iter().find(|l| l.clip == all[0].1).unwrap();
    assert_eq!((a.rect.x, a.rect.w), (0.0, 95.0));
}

#[test]
fn scene_degenerate_viewport_is_empty() {
    let p = project();
    let mut v = vp(0.0, PPT, 0.0, 40.0);
    v.width = 0.0;
    let mut s = build(&p, vp(0.0, PPT, 0.0, 40.0));
    assert!(!s.clips.is_empty());
    // 버퍼를 재사용해도 이전 내용이 남지 않는다
    scene::build(
        &SceneInput {
            tracks: p.tracks(),
            meter: &MeterMap::default(),
            cursor: Some((0, Tick::ZERO)),
            selection: &ClipSelection::default(),
            playhead: Some(Tick::ZERO),
            viewport: v,
        },
        &mut s,
    );
    assert_eq!(s, Scene::default());
}

#[test]
fn first_bar_lyrics_joins_first_bar_only() {
    let p = project();
    let a = p.tracks()[0].clips().next().unwrap().1;
    let meter = MeterMap::default();
    assert_eq!(first_bar_lyrics(a, &meter), "반 짝");
    // 마디 중간에서 시작하는 클립: 다음 마디선까지만
    let mut c = clip(2 * BAR + 2 * QUARTER, 2 * BAR);
    c.insert_note(note(0, 240).with_lyric("a")).unwrap();
    c.insert_note(note(QUARTER, 240).with_lyric("b")).unwrap();
    c.insert_note(note(2 * QUARTER, 240).with_lyric("c"))
        .unwrap();
    assert_eq!(first_bar_lyrics(&c, &meter), "a b");
    // 클립이 한 마디보다 짧으면 클립 끝까지
    let mut short = clip(0, QUARTER);
    short.insert_note(note(0, 240).with_lyric("x")).unwrap();
    assert_eq!(first_bar_lyrics(&short, &meter), "x");
    // 가사가 없으면 빈 글
    assert_eq!(first_bar_lyrics(&clip(0, BAR), &meter), "");
    // 길면 64자에서 자른다(글자 단위)
    let mut long = clip(0, BAR);
    for i in 0..60 {
        long.insert_note(note(i * 60, 30).with_lyric("가나"))
            .unwrap();
    }
    let text = first_bar_lyrics(&long, &meter);
    assert_eq!(text.chars().count(), LYRIC_MAX_CHARS);
    assert!(text.starts_with("가나 가나"));
}

#[test]
fn moved_tick_steps_over_clip_boundaries() {
    use ArrangementMove::{NextBar, NextBoundary, PrevBar, PrevBoundary};
    let p = project();
    let t0 = &p.tracks()[0];
    let meter = MeterMap::default();
    let m = |tick: u64, d: ArrangementMove| moved_tick(Some(t0), Tick::new(tick), d, &meter).get();
    // 경계: 0, 2마디(A 끝), 3마디(B 시작), 4마디(B 끝)
    assert_eq!(m(BAR, NextBoundary), 2 * BAR);
    assert_eq!(m(BAR, PrevBoundary), 0);
    assert_eq!(m(2 * BAR, NextBoundary), 3 * BAR);
    assert_eq!(m(2 * BAR, PrevBoundary), 0);
    assert_eq!(m(4 * BAR, NextBoundary), 4 * BAR, "더 없으면 그대로");
    assert_eq!(m(9 * BAR, PrevBoundary), 4 * BAR);
    assert_eq!(m(0, PrevBoundary), 0);
    assert_eq!(
        moved_tick(None, Tick::new(BAR), NextBoundary, &meter).get(),
        BAR
    );
    assert_eq!(m(BAR + 10, PrevBar), BAR);
    assert_eq!(m(BAR, PrevBar), 0);
    assert_eq!(m(0, PrevBar), 0);
    assert_eq!(m(BAR + 10, NextBar), 2 * BAR);
}

#[test]
fn click_tick_snaps_to_bar_within_clip() {
    let meter = MeterMap::default();
    let mut t = track("T", 0);
    t.insert_clip(clip(BAR + QUARTER, QUARTER)).unwrap();
    t.insert_clip(clip(3 * BAR, BAR)).unwrap();
    let c = |tick: u64| click_tick(Some(&t), Tick::new(tick), &meter).get();
    // 클립 안, 마디 시작이 클립 시작보다 앞: 클립 시작
    assert_eq!(c(BAR + 1200), BAR + QUARTER);
    // 클립 안, 마디 시작 = 클립 시작
    assert_eq!(c(3 * BAR + 500), 3 * BAR);
    // 클립 밖: 마디 시작
    assert_eq!(c(BAR + 100), BAR);
    assert_eq!(c(5 * BAR + 7), 5 * BAR);
    assert_eq!(click_tick(None, Tick::new(BAR + 1), &meter).get(), BAR);
}

#[test]
fn clip_selection_all_and_retain_existing() {
    let p = project();
    let all = ids(&p);
    let mut s = ClipSelection::all(&p);
    assert_eq!(s.len(), 3);
    assert!(all.iter().all(|(t, c)| s.contains(*t, *c)));
    assert_eq!(s.iter().count(), 3);
    assert!(!s.retain_existing(&p));
    let mut q = p.clone();
    q.track_by_id_mut(all[1].0).unwrap().remove_clip(all[1].1);
    assert!(s.retain_existing(&q));
    assert_eq!(s.len(), 2);
    assert!(!s.contains(all[1].0, all[1].1));
    // 트랙이 사라지면 그 트랙의 클립도 빠진다
    let mut r = q.clone();
    r.remove_track(1);
    assert!(s.retain_existing(&r));
    assert_eq!(s.len(), 1);
    s.clear();
    assert!(s.is_empty());
}

#[test]
fn viewport_cell_at_maps_rows_and_ticks() {
    let v = Viewport {
        first_tick: 3840.0,
        px_per_tick: PPT,
        width: 960.0,
        first_row: 0.5,
        row_height: 40.0,
        height: 400.0,
    };
    assert_eq!(v.cell_at(48.0, 10.0, 2), Some((0, Tick::new(3840 + 1920))));
    assert_eq!(v.cell_at(48.0, 30.0, 2), Some((1, Tick::new(3840 + 1920))));
    assert_eq!(v.cell_at(48.0, 70.0, 2), None, "줄 2는 트랙이 없다");
    assert_eq!(v.cell_at(-1.0, 10.0, 2), None);
    assert_eq!(v.cell_at(960.0, 10.0, 2), None);
    assert_eq!(v.cell_at(10.0, 400.0, 2), None);
}
