//! S4-T4a 적대적 리뷰 2회차의 깨뜨리기 시험. 리뷰 문서는 `docs/reports/s4-t4a/review-2.md`.
//! 도우미는 `tests/review_s4_t4a_r1.rs`에서 복사했다. `obs_`로 시작하는 시험은 지금
//! 동작을 고정하는 관찰이고, 그 밖의 시험은 결정 `2026-12-15-s4-t4-clip-mouse.md`가 정한 동작을 요구한다.
#![allow(
    clippy::float_cmp,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    dead_code
)]

mod support;
use support::OpenNow as _;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Entity, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollDelta, ScrollEvent, TestAppContext,
    TouchPhase, VisualTestContext, point, px,
};
use keyscore_app::arrangement::Viewport;
use keyscore_app::keymap::{self, Preset};
use keyscore_app::mode::{ModeEvent, View};
use keyscore_app::window::ProjectWindow;
use keyscore_app::{init, open_project_window};
use keyscore_core::{Channel, Clip, Note, Pitch, Project, Tick, Track, TrackColor, Velocity};

const QUARTER: u64 = 960;
const BAR: u64 = QUARTER * 4;
/// 시험 배율: 한 마디 = 96 px.
const PX_PER_TICK: f64 = 0.025;
/// `main-view`(패널 크기)의 4 px 여백 안쪽이 Element다.
const MAIN_PAD: f32 = 4.0;

// ---------- 픽스처 ----------

fn start(cx: &mut TestAppContext, name: &str, preset: Preset) {
    let dir = std::env::temp_dir().join(format!("ks-review-t4a-r2-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| {
        init(cx, dir.join("settings.json"));
        if preset == Preset::Vim {
            keymap::set_preset(cx, Preset::Vim);
        }
    });
}

fn clip(start: u64, len: u64) -> Clip {
    let mut clip = Clip::new(Tick::new(start), len).unwrap();
    clip.insert_note(
        Note::new(
            Tick::ZERO,
            240,
            Pitch::new(72).unwrap(),
            Velocity::from_midi1(100).unwrap(),
        )
        .unwrap(),
    )
    .unwrap();
    clip
}

/// T0: A [0, 1마디), B [2, 3마디). T1: C [1마디, 2.5마디). T2: D [4, 5마디).
fn project() -> Project {
    let mut p = Project::new();
    let layout: [&[(u64, u64)]; 3] = [
        &[(0, BAR), (2 * BAR, BAR)],
        &[(BAR, BAR + 2 * QUARTER)],
        &[(4 * BAR, BAR)],
    ];
    for (i, clips) in layout.iter().enumerate() {
        let mut t = Track::new(
            format!("T{i}"),
            Channel::new(u8::try_from(i).unwrap() + 1).unwrap(),
            TrackColor::new(u8::try_from(i).unwrap()).unwrap(),
        );
        for &(s, l) in *clips {
            t.insert_clip(clip(s, l)).unwrap();
        }
        p.push_track(t).unwrap();
    }
    p
}

/// 이름 있는 클립: (트랙 행, 클립 순서).
#[derive(Clone, Copy, Debug)]
enum Blk {
    A,
    B,
    C,
    D,
}

impl Blk {
    fn at(self) -> (usize, usize) {
        match self {
            Blk::A => (0, 0),
            Blk::B => (0, 1),
            Blk::C => (1, 0),
            Blk::D => (2, 0),
        }
    }
}

fn render(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .unwrap();
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    for key in keys.split_whitespace() {
        cx.simulate_keystrokes(handle, key);
        cx.run_until_parked();
        render(cx, handle);
    }
}

fn event(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    view: &Entity<ProjectWindow>,
    e: ModeEvent,
) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |this, cx| this.apply_mode_event(e, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    render(cx, handle);
}

/// 창을 열고(배치 뷰) 배율을 한 마디 96 px로 맞춘다.
fn setup(
    cx: &mut TestAppContext,
    name: &str,
    preset: Preset,
) -> (AnyWindowHandle, Entity<ProjectWindow>) {
    setup_with(cx, name, preset, project())
}

fn setup_with(
    cx: &mut TestAppContext,
    name: &str,
    preset: Preset,
    project: Project,
) -> (AnyWindowHandle, Entity<ProjectWindow>) {
    start(cx, name, preset);
    let (handle, view) = cx.open_now(|cx| open_project_window(project, cx)).unwrap();
    cx.update_window(handle, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    render(cx, handle);
    assert_eq!(view_of(cx, &view), View::Arrangement);
    cx.read(|cx| {
        let arr = view.read(cx).arrangement();
        let factor = PX_PER_TICK / arr.viewport().px_per_tick;
        arr.zoom_at(factor, 0.0);
    });
    render(cx, handle);
    let v = vp(cx, &view);
    assert!((v.px_per_tick - PX_PER_TICK).abs() < 1e-9, "{v:?}");
    assert_eq!(v.first_tick, 0.0);
    assert_eq!(v.first_row, 0.0);
    assert!(v.width >= 600.0, "창이 좁다: {v:?}");
    assert!(v.height >= 6.0 * v.row_height, "창이 낮다: {v:?}");
    (handle, view)
}

fn view_of(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> View {
    cx.read(|cx| view.read(cx).mode_state().view())
}

fn vp(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Viewport {
    cx.read(|cx| view.read(cx).arrangement().viewport())
}

/// 선택된 클립을 (트랙 행, 클립 순서)로.
fn selected(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Vec<(usize, usize)> {
    cx.read(|cx| {
        let this = view.read(cx);
        let p = this.document().read(cx).project();
        let sel = this.arrangement().selection();
        let mut out = Vec::new();
        for (row, t) in p.tracks().iter().enumerate() {
            for (n, (cid, _)) in t.clips().enumerate() {
                if sel.contains(t.id(), cid) {
                    out.push((row, n));
                }
            }
        }
        out
    })
}

fn want(cs: &[Blk]) -> Vec<(usize, usize)> {
    let mut v: Vec<_> = cs.iter().map(|c| c.at()).collect();
    v.sort_unstable();
    v
}

fn has_selection(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> bool {
    cx.read(|cx| view.read(cx).mode_state().has_selection())
}

fn band_rect(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> bool {
    cx.read(|cx| view.read(cx).arrangement().scene().band.is_some())
}

fn cursor_tick(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> u64 {
    cx.read(|cx| view.read(cx).piano_roll().cursor().tick.get())
}

fn current_index(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Option<usize> {
    cx.read(|cx| {
        let this = view.read(cx);
        let id = this.current_track()?;
        this.document().read(cx).project().track_index(id)
    })
}

fn undo_len(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> usize {
    cx.read(|cx| view.read(cx).document().read(cx).undo_len())
}

fn clips_of(cx: &mut TestAppContext, view: &Entity<ProjectWindow>, row: usize) -> Vec<(u64, u64)> {
    cx.read(|cx| {
        view.read(cx).document().read(cx).project().tracks()[row]
            .clips()
            .map(|(_, c)| (c.start().get(), c.end()))
            .collect()
    })
}

/// (트랙 행, 틱) 자리의 창 좌표. 세로는 행 가운데. 행은 소수도 된다(트랙 아래 빈 자리).
fn at(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    view: &Entity<ProjectWindow>,
    row: f32,
    tick: u64,
) -> Point<Pixels> {
    let main = cx
        .update_window(handle, |_, window, _| window.find("main-view").bounds())
        .unwrap();
    let v = vp(cx, view);
    let x = MAIN_PAD + v.x_of(tick as f64);
    let y = MAIN_PAD + v.y_of(row) + v.row_height / 2.0;
    assert!(
        (0.0..v.width).contains(&(x - MAIN_PAD)) && (0.0..v.height).contains(&(y - MAIN_PAD)),
        "뷰포트 밖: {row} {tick} {v:?}"
    );
    main.origin + point(px(x), px(y))
}

fn cmd() -> Modifiers {
    Modifiers {
        platform: true,
        ..Modifiers::default()
    }
}

fn shift() -> Modifiers {
    Modifiers {
        shift: true,
        ..Modifiers::default()
    }
}

fn none() -> Modifiers {
    Modifiers::default()
}

fn hover(cx: &mut TestAppContext, handle: AnyWindowHandle, at: Point<Pixels>) {
    VisualTestContext::from_window(handle, cx).simulate_event(MouseMoveEvent {
        position: at,
        pressed_button: None,
        modifiers: none(),
    });
}

fn down_n(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    at: Point<Pixels>,
    modifiers: Modifiers,
    count: usize,
) {
    // 포인터를 먼저 옮겨 히트박스의 hover가 선다(실제 입력 순서와 같다)
    hover(cx, handle, at);
    VisualTestContext::from_window(handle, cx).simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: at,
        modifiers,
        click_count: count,
        first_mouse: false,
    });
    cx.run_until_parked();
    render(cx, handle);
}

fn down(cx: &mut TestAppContext, handle: AnyWindowHandle, at: Point<Pixels>, modifiers: Modifiers) {
    down_n(cx, handle, at, modifiers, 1);
}

fn drag_to(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    at: Point<Pixels>,
    modifiers: Modifiers,
) {
    VisualTestContext::from_window(handle, cx).simulate_event(MouseMoveEvent {
        position: at,
        pressed_button: Some(MouseButton::Left),
        modifiers,
    });
    cx.run_until_parked();
    render(cx, handle);
}

fn up_n(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    at: Point<Pixels>,
    modifiers: Modifiers,
    count: usize,
) {
    VisualTestContext::from_window(handle, cx).simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position: at,
        modifiers,
        click_count: count,
    });
    cx.run_until_parked();
    render(cx, handle);
}

fn up(cx: &mut TestAppContext, handle: AnyWindowHandle, at: Point<Pixels>, modifiers: Modifiers) {
    up_n(cx, handle, at, modifiers, 1);
}

fn click(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    at: Point<Pixels>,
    modifiers: Modifiers,
) {
    down(cx, handle, at, modifiers);
    up(cx, handle, at, modifiers);
}

fn double_click(cx: &mut TestAppContext, handle: AnyWindowHandle, at: Point<Pixels>) {
    click(cx, handle, at, none());
    down_n(cx, handle, at, none(), 2);
    up_n(cx, handle, at, none(), 2);
}

/// 클립 가운데 자리(행, 틱).
fn mid(c: Blk) -> (f32, u64) {
    match c {
        Blk::A => (0.0, BAR / 2),
        Blk::B => (0.0, 2 * BAR + BAR / 2),
        Blk::C => (1.0, BAR + BAR / 2),
        Blk::D => (2.0, 4 * BAR + BAR / 2),
    }
}

fn on(
    cx: &mut TestAppContext,
    h: AnyWindowHandle,
    v: &Entity<ProjectWindow>,
    c: Blk,
) -> Point<Pixels> {
    let (row, tick) = mid(c);
    at(cx, h, v, row, tick)
}

// ---------- 깨뜨리기 ----------

/// 오른쪽 끝 가까이에 스텝(4분음표)에 맞지 않는 짧은 클립 P [20마디 − 10, 20마디 + 10)을 둔다. T1에는 먼 클립을 두어
/// 내용을 늘린다. 뷰포트 오른쪽 끝 틱이 `last`가 되게 가로로 스크롤한다.
fn edge_setup(
    cx: &mut TestAppContext,
    name: &str,
    last: f64,
) -> (AnyWindowHandle, Entity<ProjectWindow>, u64) {
    let s = 20 * BAR - 10;
    let mut p = Project::new();
    let mut t0 = Track::new("T0", Channel::new(1).unwrap(), TrackColor::new(0).unwrap());
    // 노트 없는 짧은 클립(가져온 MIDI의 조각처럼)
    t0.insert_clip(Clip::new(Tick::new(s), 20).unwrap())
        .unwrap();
    p.push_track(t0).unwrap();
    let mut t1 = Track::new("T1", Channel::new(2).unwrap(), TrackColor::new(1).unwrap());
    t1.insert_clip(clip(40 * BAR, BAR)).unwrap();
    p.push_track(t1).unwrap();
    let (h, view) = setup_with(cx, name, Preset::Default, p);
    let v = vp(cx, &view);
    let dx = (last - v.last_tick()) * v.px_per_tick;
    cx.read(|cx| view.read(cx).arrangement().scroll_by(dx as f32, 0.0));
    render(cx, h);
    let v = vp(cx, &view);
    assert!((v.last_tick() - last).abs() < 2.0, "스크롤 실패: {v:?}");
    (h, view, s)
}

/// 지적 1 수정(커서를 클립 시작으로)의 부작용: 누른 칸 [19마디 + 3분음표, 20마디)는 뷰포트 안에 다 보이지만 커서 칸
/// [P 시작, P 시작 + 4분음표)는 오른쪽 끝을 넘어 `ensure_visible`이 뷰를 스크롤한다. 누르는 동안 포인터 아래 내용이
/// 움직인다.
#[gpui_kit::test]
fn press_inside_visible_cell_on_unaligned_clip_does_not_scroll(cx: &mut TestAppContext) {
    let (h, view, s) = edge_setup(cx, "edge-scroll", (20 * BAR + 400) as f64);
    let before = vp(cx, &view).first_tick;
    let p = at(cx, h, &view, 0.0, s + 5);
    click(cx, h, p, none());
    assert_eq!(selected(cx, &view), vec![(0, 0)], "P 하나");
    assert_eq!(cursor_tick(cx, &view), s, "커서는 P 시작");
    assert_eq!(
        vp(cx, &view).first_tick,
        before,
        "누른 칸이 다 보이는데 뷰가 스크롤했다"
    );
}

/// 같은 자리 더블클릭: 첫 누름이 뷰를 약 550틱(14 px) 스크롤해 두 번째 누름이 P 뒤 빈 곳에 떨어진다. P를 열지 않고
/// 빈 클립을 만든다.
#[gpui_kit::test]
fn double_click_near_right_edge_on_unaligned_clip_opens_it(cx: &mut TestAppContext) {
    let (h, view, s) = edge_setup(cx, "edge-dbl", (20 * BAR + 400) as f64);
    let undo = undo_len(cx, &view);
    let p = at(cx, h, &view, 0.0, s + 5);
    double_click(cx, h, p);
    assert_eq!(undo_len(cx, &view), undo, "클립을 만들면 안 된다");
    assert_eq!(view_of(cx, &view), View::PianoRoll, "P를 열어야 한다");
}

/// 결정 3절 5: 누른 채 「줌 키로 뷰포트가 바뀌면 포인터를 움직이지 않아도 선택이 다시 계산된다」. 배치 뷰의 줌 키
/// (`view::ZoomIn`)는 `arrangement_view_changed`를 부르지 않아, 직사각형은 새 뷰포트로 줄어드는데 선택은 줌
/// 앞의 범위(D 포함)에 남는다.
#[gpui_kit::test]
fn zoom_key_during_band_recomputes_selection(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "band-zoom-key", Preset::Default);
    let from = at(cx, h, &view, 2.0, 3 * BAR);
    let to = at(cx, h, &view, 2.0, 4 * BAR + QUARTER);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::D]));
    // 커서 칸(3마디)의 x를 지키며 1.25² 배 확대: 포인터 아래 틱은 3마디 + 3072 < 4마디
    press(cx, h, "cmd-= cmd-=");
    let v = vp(cx, &view);
    let pointer_tick =
        (3 * BAR) as f64 + f64::from(f32::from(to.x) - f32::from(from.x)) / v.px_per_tick;
    assert!(pointer_tick < (4 * BAR) as f64, "{pointer_tick} {v:?}");
    assert_eq!(
        selected(cx, &view),
        Vec::<(usize, usize)>::new(),
        "직사각형 [3마디, {pointer_tick})는 D에 닿지 않는다"
    );
    up(cx, h, to, none());
    assert_eq!(selected(cx, &view), Vec::<(usize, usize)>::new());
}

/// 지적 2 수정 뒤: 트랙 아래 빈 자리 안에서만 끈 직사각형은 어떤 트랙 행과도 겹치지 않는데(누른 점에서 그린다)
/// 마지막 트랙의 클립 D를 고른다. REQ 7.4 「사각형 안의 클립 선택」·MS-1 미리보기와 다르다.
#[gpui_kit::test]
fn band_entirely_below_tracks_selects_nothing(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "band-all-below", Preset::Default);
    let from = at(cx, h, &view, 4.0, 4 * BAR + QUARTER);
    let to = at(cx, h, &view, 5.0, 4 * BAR + 3 * QUARTER);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    let v = vp(cx, &view);
    let band = cx
        .read(|cx| view.read(cx).arrangement().scene().band)
        .expect("직사각형");
    assert!(
        band.y >= v.y_of(3.0),
        "직사각형은 트랙 아래에만 있다: {band:?}"
    );
    assert_eq!(
        selected(cx, &view),
        Vec::<(usize, usize)>::new(),
        "끄는 동안 강조"
    );
    up(cx, h, to, none());
    assert_eq!(selected(cx, &view), Vec::<(usize, usize)>::new());
}

/// 지적 2 수정 확인: 트랙 아래에서 누르고 가로로 스크롤해도 직사각형의 아래 변은 누른 y, 왼쪽(누른 점)은 내용을
/// 따라간다. 선택은 트랙 1–2.
#[gpui_kit::test]
fn band_from_below_keeps_press_point_through_scroll(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "band-below-scroll", Preset::Default);
    let from = at(cx, h, &view, 4.5, 3 * BAR);
    let to = at(cx, h, &view, 1.0, 5 * BAR);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::D]));
    // `Shift+휠` 반 마디 오른쪽으로
    VisualTestContext::from_window(h, cx).simulate_event(ScrollEvent {
        position: to,
        delta: ScrollDelta::Pixels(point(px(0.0), px(-48.0))),
        modifiers: shift(),
        touch_phase: TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    cx.run_until_parked();
    render(cx, h);
    assert_eq!(vp(cx, &view).first_tick, (BAR / 2) as f64);
    let v = vp(cx, &view);
    let band = cx
        .read(|cx| view.read(cx).arrangement().scene().band)
        .expect("직사각형");
    let press_y = v.y_of(4.5) + v.row_height / 2.0;
    assert!((band.y + band.h - press_y).abs() < 1.0, "{band:?}");
    assert!((band.x - v.x_of((3 * BAR) as f64)).abs() < 1.0, "{band:?}");
    up(cx, h, to, none());
}

/// 제안 4 수정 확인: `Cmd`를 쥔 빈 곳 더블클릭은 아무것도 만들지 않는다(`Cmd+클릭` 빈 곳 = 선택 그대로).
#[gpui_kit::test]
fn obs_cmd_double_click_on_empty_creates_nothing(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "cmd-dbl-empty", Preset::Default);
    let a = on(cx, h, &view, Blk::A);
    click(cx, h, a, none());
    let undo = undo_len(cx, &view);
    let p = at(cx, h, &view, 2.0, BAR + QUARTER);
    click(cx, h, p, cmd());
    down_n(cx, h, p, cmd(), 2);
    up_n(cx, h, p, cmd(), 2);
    assert_eq!(undo_len(cx, &view), undo);
    assert_eq!(selected(cx, &view), want(&[Blk::A]));
}

/// 제안 4: `Shift` 두 번째 누름(빈 곳, 기준 있음)은 넓히기를 한 번 더 할 뿐이고 클립을 만들지 않는다.
#[gpui_kit::test]
fn obs_shift_double_click_on_empty_with_base_extends(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "shift-dbl-empty", Preset::Default);
    let a = on(cx, h, &view, Blk::A);
    click(cx, h, a, none());
    let undo = undo_len(cx, &view);
    let p = at(cx, h, &view, 0.0, 3 * BAR + QUARTER);
    click(cx, h, p, shift());
    down_n(cx, h, p, shift(), 2);
    up_n(cx, h, p, shift(), 2);
    assert_eq!(undo_len(cx, &view), undo);
    assert_eq!(selected(cx, &view), want(&[Blk::A, Blk::B]));
    assert_eq!(view_of(cx, &view), View::Arrangement);
}

/// 제안 4: `Alt`는 빠지지 않아 `Alt` 두 번째 누름(클립 위)은 연다(`Alt` 복제는 끌기라 T4b와 부딪치지 않는다).
#[gpui_kit::test]
fn obs_alt_double_click_on_clip_opens(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "alt-dbl", Preset::Default);
    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    let c = on(cx, h, &view, Blk::C);
    click(cx, h, c, alt);
    down_n(cx, h, c, alt, 2);
    up_n(cx, h, c, alt, 2);
    assert_eq!(view_of(cx, &view), View::PianoRoll);
}

/// 제안 5: 기준 없는 `Shift+빈 곳` 끌기는 더하기가 아닌 바꾸기 러버밴드다(다른 트랙 선택 D는 빠진다).
#[gpui_kit::test]
fn obs_shift_band_without_base_replaces_selection(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "shift-band", Preset::Default);
    let d = on(cx, h, &view, Blk::D);
    click(cx, h, d, none());
    let from = at(cx, h, &view, 0.0, 3 * BAR + QUARTER);
    let to = at(cx, h, &view, 1.0, 2 * BAR);
    down(cx, h, from, shift());
    drag_to(cx, h, to, shift());
    up(cx, h, to, shift());
    assert_eq!(selected(cx, &view), want(&[Blk::B, Blk::C]));
}

/// 지적 1 수정: `Cmd+클릭`으로 스텝에 안 맞는 클립을 빼도 커서는 그 클립 시작으로 간다(선택 밖 클립 안).
#[gpui_kit::test]
fn obs_cmd_click_removing_unaligned_clip_moves_cursor_to_its_start(cx: &mut TestAppContext) {
    let mut p = Project::new();
    let mut t0 = Track::new("T0", Channel::new(1).unwrap(), TrackColor::new(0).unwrap());
    t0.insert_clip(clip(0, 300)).unwrap();
    t0.insert_clip(clip(300, BAR - 300)).unwrap();
    p.push_track(t0).unwrap();
    let (h, view) = setup_with(cx, "cmd-unaligned", Preset::Default, p);
    let y = at(cx, h, &view, 0.0, 500);
    click(cx, h, y, none());
    press(cx, h, "left");
    click(cx, h, y, cmd());
    assert_eq!(selected(cx, &view), Vec::<(usize, usize)>::new());
    assert_eq!(cursor_tick(cx, &view), 300);
}

/// 대조: 같은 칸 [19마디 + 3분음표, 20마디)의 빈 곳(P 앞)을 누르면 스크롤하지 않는다. 스크롤은 지적 1 수정이 커서를
/// 다음 칸으로 옮긴 탓이다.
#[gpui_kit::test]
fn obs_press_on_empty_in_same_cell_does_not_scroll(cx: &mut TestAppContext) {
    let (h, view, s) = edge_setup(cx, "edge-control", (20 * BAR + 400) as f64);
    let before = vp(cx, &view).first_tick;
    let p = at(cx, h, &view, 0.0, s - 200);
    click(cx, h, p, none());
    assert_eq!(cursor_tick(cx, &view), 20 * BAR - QUARTER);
    assert_eq!(vp(cx, &view).first_tick, before);
}
