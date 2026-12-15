//! S4-T4a 배치 뷰 마우스 선택(REQ 7.4 「배치 뷰 (클립)」 열, MS-1 러버밴드 미리보기, MS-5, MS-7). 헤드리스 창에
//! 마우스 사건을 보낸다. 규칙은 `docs/decisions/2026-12-15-s4-t4-clip-mouse.md` 2–3절, 시험 목록은
//! `docs/reports/s4-t4a/plan.md`. MIDI는 쓰지 않는다.
#![allow(
    clippy::float_cmp,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation
)]

mod support;
use support::OpenNow as _;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Entity, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PinchEvent, Pixels, Point, ScrollDelta, ScrollEvent,
    TestAppContext, TouchPhase, VisualTestContext, point, px,
};
use keyscore_app::arrangement::Viewport;
use keyscore_app::keymap::{self, Preset};
use keyscore_app::mode::{Mode, ModeEvent, View};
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
    let dir = std::env::temp_dir().join(format!("ks-arr-mouse-{}-{name}", std::process::id()));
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
    start(cx, name, preset);
    let (handle, view) = cx
        .open_now(|cx| open_project_window(project(), cx))
        .unwrap();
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

// ---------- 7–11. 클릭 ----------

#[gpui_kit::test]
fn click_selects_only_that_clip_and_moves_cursor(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "click", Preset::Default);
    let p = at(cx, h, &view, 1.0, BAR + QUARTER + 100);
    click(cx, h, p, none());
    assert_eq!(selected(cx, &view), want(&[Blk::C]));
    assert!(has_selection(cx, &view), "모드 FSM도 선택 중");
    assert_eq!(current_index(cx, &view), Some(1));
    assert_eq!(
        cursor_tick(cx, &view),
        BAR + QUARTER,
        "칸은 스텝으로 내린 틱"
    );
    // 다른 클립을 누르면 그 클립 하나
    let p = on(cx, h, &view, Blk::D);
    click(cx, h, p, none());
    assert_eq!(selected(cx, &view), want(&[Blk::D]));
    assert_eq!(current_index(cx, &view), Some(2));
}

#[gpui_kit::test]
fn click_on_selected_clip_collapses_on_release(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "collapse", Preset::Default);
    press(cx, h, "cmd-a");
    assert_eq!(selected(cx, &view), want(&[Blk::A, Blk::B, Blk::C, Blk::D]));
    let p = on(cx, h, &view, Blk::B);
    down(cx, h, p, none());
    assert_eq!(
        selected(cx, &view),
        want(&[Blk::A, Blk::B, Blk::C, Blk::D]),
        "누를 때는 그대로(끌면 선택 전부를 옮긴다)"
    );
    up(cx, h, p, none());
    assert_eq!(selected(cx, &view), want(&[Blk::B]));
}

#[gpui_kit::test]
fn click_on_empty_clears_selection(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "empty", Preset::Default);
    press(cx, h, "cmd-a");
    let p = at(cx, h, &view, 2.0, QUARTER);
    click(cx, h, p, none());
    assert_eq!(selected(cx, &view), Vec::<(usize, usize)>::new());
    assert!(!has_selection(cx, &view));
    assert_eq!(current_index(cx, &view), Some(2), "빈 곳도 커서는 온다");
    // 트랙 아래 빈 자리: 선택만 비우고 커서·현재 트랙은 그대로
    press(cx, h, "cmd-a");
    let before = (current_index(cx, &view), cursor_tick(cx, &view));
    let p = at(cx, h, &view, 4.0, 3 * BAR);
    click(cx, h, p, none());
    assert_eq!(selected(cx, &view), Vec::<(usize, usize)>::new());
    assert_eq!((current_index(cx, &view), cursor_tick(cx, &view)), before);
}

#[gpui_kit::test]
fn cmd_click_toggles_across_tracks(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "toggle", Preset::Default);
    let a = on(cx, h, &view, Blk::A);
    let c = on(cx, h, &view, Blk::C);
    click(cx, h, a, none());
    click(cx, h, c, cmd());
    assert_eq!(selected(cx, &view), want(&[Blk::A, Blk::C]));
    click(cx, h, a, cmd());
    assert_eq!(selected(cx, &view), want(&[Blk::C]));
    // 빈 곳 `Cmd+클릭`은 선택을 바꾸지 않는다
    let empty = at(cx, h, &view, 2.0, QUARTER);
    click(cx, h, empty, cmd());
    assert_eq!(selected(cx, &view), want(&[Blk::C]));
    // 마지막 하나를 빼면 선택이 빈다
    click(cx, h, c, cmd());
    assert_eq!(selected(cx, &view), Vec::<(usize, usize)>::new());
    assert!(!has_selection(cx, &view));
}

#[gpui_kit::test]
fn shift_click_extends_on_the_same_track(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "shift", Preset::Default);
    let (pa, pb, pc, pd) = (
        on(cx, h, &view, Blk::A),
        on(cx, h, &view, Blk::B),
        on(cx, h, &view, Blk::C),
        on(cx, h, &view, Blk::D),
    );
    // 다른 트랙의 선택(C)은 그대로, 기준은 마지막으로 클릭한 A
    click(cx, h, pc, none());
    click(cx, h, pa, cmd());
    click(cx, h, pb, shift());
    assert_eq!(selected(cx, &view), want(&[Blk::A, Blk::B, Blk::C]));
    // 넓히기는 좁히지 않는다
    click(cx, h, pa, shift());
    assert_eq!(selected(cx, &view), want(&[Blk::A, Blk::B, Blk::C]));
    // 누른 트랙에 선택이 없으면 보통 클릭
    click(cx, h, pd, shift());
    assert_eq!(selected(cx, &view), want(&[Blk::D]));
    // 빈 곳까지: 기준 A [0, 1마디)와 누른 틱 2.75마디 → B까지
    click(cx, h, pa, none());
    let empty = at(cx, h, &view, 0.0, 3 * BAR + QUARTER);
    click(cx, h, empty, shift());
    assert_eq!(selected(cx, &view), want(&[Blk::A, Blk::B]));
    // 기준이 선택에서 빠지면 그 트랙의 가장 이른 선택 클립
    click(cx, h, pb, none());
    click(cx, h, pa, cmd());
    click(cx, h, pa, cmd());
    click(cx, h, pa, shift());
    assert_eq!(selected(cx, &view), want(&[Blk::A, Blk::B]));
}

// ---------- 12–17. 러버밴드 ----------

#[gpui_kit::test]
fn rubber_band_selects_tracks_by_time_live_and_draws_rect(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "band", Preset::Default);
    let from = at(cx, h, &view, 2.0, 2 * BAR + QUARTER);
    let to = at(cx, h, &view, 0.0, 3 * BAR + QUARTER);
    down(cx, h, from, none());
    assert!(!band_rect(cx, &view), "문턱 전에는 직사각형이 없다");
    drag_to(cx, h, to, none());
    assert!(band_rect(cx, &view), "끄는 동안 직사각형을 그린다");
    assert_eq!(
        selected(cx, &view),
        want(&[Blk::B, Blk::C]),
        "끄는 동안 선택이 바뀐다"
    );
    assert!(has_selection(cx, &view));
    // 되돌아 끌면 다시 계산한다
    let back = at(cx, h, &view, 1.0, 2 * BAR + 3 * QUARTER);
    drag_to(cx, h, back, none());
    assert_eq!(
        selected(cx, &view),
        want(&[Blk::C]),
        "트랙 1–2 × [2.25, 2.75마디)"
    );
    drag_to(cx, h, to, none());
    up(cx, h, to, none());
    assert!(!band_rect(cx, &view));
    assert_eq!(selected(cx, &view), want(&[Blk::B, Blk::C]));
    assert_eq!(current_index(cx, &view), Some(2), "커서는 누른 칸에 남는다");
    assert_eq!(cursor_tick(cx, &view), 2 * BAR + QUARTER);
}

#[gpui_kit::test]
fn cmd_rubber_band_adds_to_selection(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "band-add", Preset::Default);
    let d = on(cx, h, &view, Blk::D);
    click(cx, h, d, none());
    let from = at(cx, h, &view, 2.0, 2 * BAR + QUARTER);
    let to = at(cx, h, &view, 0.0, 3 * BAR + QUARTER);
    down(cx, h, from, cmd());
    drag_to(cx, h, to, cmd());
    up(cx, h, to, cmd());
    assert_eq!(selected(cx, &view), want(&[Blk::B, Blk::C, Blk::D]));
    // 보통 드래그는 바꾼다
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    up(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::B, Blk::C]));
}

#[gpui_kit::test]
fn rubber_band_from_below_tracks(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "band-below", Preset::Default);
    let a = on(cx, h, &view, Blk::A);
    click(cx, h, a, none());
    let before = (current_index(cx, &view), cursor_tick(cx, &view));
    let from = at(cx, h, &view, 4.0, 3 * BAR + 2 * QUARTER);
    let to = at(cx, h, &view, 1.0, 2 * BAR + QUARTER);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    up(cx, h, to, none());
    assert_eq!(
        selected(cx, &view),
        want(&[Blk::C]),
        "트랙 1–2 × [2.25, 3.5마디)"
    );
    assert_eq!((current_index(cx, &view), cursor_tick(cx, &view)), before);
}

#[gpui_kit::test]
fn escape_cancels_rubber_band_and_restores_selection(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "band-esc", Preset::Default);
    let a = on(cx, h, &view, Blk::A);
    click(cx, h, a, none());
    let from = at(cx, h, &view, 2.0, 2 * BAR + QUARTER);
    let to = at(cx, h, &view, 0.0, 3 * BAR + QUARTER);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::B, Blk::C]));
    press(cx, h, "escape");
    assert_eq!(selected(cx, &view), want(&[Blk::A]), "누르기 전 선택");
    assert!(!band_rect(cx, &view));
    let far = on(cx, h, &view, Blk::D);
    drag_to(cx, h, far, none());
    up(cx, h, far, none());
    assert_eq!(
        selected(cx, &view),
        want(&[Blk::A]),
        "취소 뒤 끌기·뗌은 아무 일 없음"
    );
    // 수식키를 쥔 `Esc`도 같다
    down(cx, h, from, cmd());
    drag_to(cx, h, to, cmd());
    assert_eq!(selected(cx, &view), want(&[Blk::A, Blk::B, Blk::C]));
    press(cx, h, "cmd-escape");
    assert_eq!(selected(cx, &view), want(&[Blk::A]));
    up(cx, h, to, cmd());
    assert_eq!(selected(cx, &view), want(&[Blk::A]));
}

#[gpui_kit::test]
fn rubber_band_follows_scroll_and_zoom(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "band-scroll", Preset::Default);
    let from = at(cx, h, &view, 2.0, 2 * BAR + QUARTER);
    let to = at(cx, h, &view, 0.0, 2 * BAR + 2 * QUARTER);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::B, Blk::C]));
    // 누른 채 두 마디 오른쪽으로 스크롤: 포인터 아래는 4.5마디, 누른 점은 내용에 붙어 있다 → D까지
    VisualTestContext::from_window(h, cx).simulate_event(ScrollEvent {
        position: to,
        delta: ScrollDelta::Pixels(point(px(0.0), px(-192.0))),
        modifiers: shift(),
        touch_phase: TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    cx.run_until_parked();
    render(cx, h);
    assert_eq!(vp(cx, &view).first_tick, (2 * BAR) as f64);
    assert_eq!(selected(cx, &view), want(&[Blk::B, Blk::C, Blk::D]));
    // `Cmd+휠` 줌(포인터 아래 틱 고정)도 다시 계산한다: 크게 확대하면 범위가 4.5마디 근처로 줄어든다
    VisualTestContext::from_window(h, cx).simulate_event(ScrollEvent {
        position: to,
        delta: ScrollDelta::Pixels(point(px(0.0), px(200.0))),
        modifiers: cmd(),
        touch_phase: TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    cx.run_until_parked();
    render(cx, h);
    up(cx, h, to, none());
    let sel = selected(cx, &view);
    assert!(
        sel.contains(&Blk::D.at()) && sel.contains(&Blk::B.at()),
        "누른 점 2.25마디 ~ 포인터 4.5마디: {sel:?}"
    );
}

#[gpui_kit::test]
fn document_change_or_view_switch_cancels_band(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "band-doc", Preset::Default);
    let a = on(cx, h, &view, Blk::A);
    click(cx, h, a, none());
    press(cx, h, "alt-l");
    assert_eq!(
        clips_of(cx, &view, 0),
        vec![(BAR, 2 * BAR), (2 * BAR, 3 * BAR)]
    );
    let from = at(cx, h, &view, 2.0, 2 * BAR + QUARTER);
    let to = at(cx, h, &view, 1.0, 2 * BAR + 2 * QUARTER);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::C]));
    press(cx, h, "cmd-z");
    assert_eq!(clips_of(cx, &view, 0), vec![(0, BAR), (2 * BAR, 3 * BAR)]);
    assert!(!band_rect(cx, &view), "문서가 바뀌면 러버밴드를 취소한다");
    let after = selected(cx, &view);
    let far = at(cx, h, &view, 0.0, 4 * BAR + 2 * QUARTER);
    drag_to(cx, h, far, none());
    up(cx, h, far, none());
    assert_eq!(selected(cx, &view), after, "취소 뒤 끌기·뗌은 아무 일 없음");
    // 뷰 전환(`v`)도 조작을 버린다
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    press(cx, h, "v");
    assert_eq!(view_of(cx, &view), View::PianoRoll);
    press(cx, h, "v");
    assert_eq!(view_of(cx, &view), View::Arrangement);
    let kept = selected(cx, &view);
    drag_to(cx, h, far, none());
    up(cx, h, far, none());
    assert_eq!(selected(cx, &view), kept);
}

// ---------- 18–19. 더블클릭 ----------

#[gpui_kit::test]
fn double_click_clip_opens_it_in_piano_roll(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "dbl-clip", Preset::Default);
    let undo = undo_len(cx, &view);
    let p = at(cx, h, &view, 1.0, BAR + 2 * QUARTER + 100);
    double_click(cx, h, p);
    assert_eq!(view_of(cx, &view), View::PianoRoll, "클립 안으로 들어간다");
    assert_eq!(
        selected(cx, &view),
        Vec::<(usize, usize)>::new(),
        "뷰 전환은 키 `Enter`처럼 선택을 비운다"
    );
    assert_eq!(current_index(cx, &view), Some(1));
    assert_eq!(
        cursor_tick(cx, &view),
        BAR + 2 * QUARTER,
        "커서는 그 클립 안"
    );
    assert_eq!(undo_len(cx, &view), undo, "문서는 그대로");
}

#[gpui_kit::test]
fn double_click_empty_creates_bar_clip_with_one_undo(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "dbl-empty", Preset::Default);
    let undo = undo_len(cx, &view);
    let p = at(cx, h, &view, 2.0, BAR + 2 * QUARTER + 100);
    double_click(cx, h, p);
    assert_eq!(view_of(cx, &view), View::Arrangement);
    assert_eq!(
        clips_of(cx, &view, 2),
        vec![(BAR, 2 * BAR), (4 * BAR, 5 * BAR)]
    );
    assert_eq!(selected(cx, &view), vec![(2, 0)], "새 클립이 선택");
    assert_eq!(undo_len(cx, &view), undo + 1, "undo 한 단위");
    assert_eq!(cursor_tick(cx, &view), BAR + 2 * QUARTER, "커서는 누른 칸");
    press(cx, h, "cmd-z");
    assert_eq!(clips_of(cx, &view, 2), vec![(4 * BAR, 5 * BAR)]);
    // 이웃이 마디에 걸치면 빈 구간으로 줄인다: C 끝 2.5마디 ~ 마디 끝 3마디
    let p = at(cx, h, &view, 1.0, 2 * BAR + 3 * QUARTER);
    double_click(cx, h, p);
    assert_eq!(
        clips_of(cx, &view, 1),
        vec![
            (BAR, 2 * BAR + 2 * QUARTER),
            (2 * BAR + 2 * QUARTER, 3 * BAR)
        ]
    );
}

// ---------- 20–23. 키·모드와의 관계, 휠·핀치 ----------

#[gpui_kit::test]
fn mouse_selection_drives_clip_keys(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "keys", Preset::Default);
    let from = at(cx, h, &view, 2.0, 2 * BAR + QUARTER);
    let to = at(cx, h, &view, 0.0, 2 * BAR + 2 * QUARTER);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    up(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::B, Blk::C]));
    // 가장 이른 시작(C, 1마디)을 다음 마디선으로 미는 차이를 모두에
    press(cx, h, "alt-l");
    assert_eq!(clips_of(cx, &view, 0), vec![(0, BAR), (3 * BAR, 4 * BAR)]);
    assert_eq!(
        clips_of(cx, &view, 1),
        vec![(2 * BAR, 3 * BAR + 2 * QUARTER)]
    );
    press(cx, h, "x");
    assert_eq!(clips_of(cx, &view, 0), vec![(0, BAR)]);
    assert_eq!(clips_of(cx, &view, 1), Vec::<(u64, u64)>::new());
}

#[gpui_kit::test]
fn step_mode_press_only_moves_cursor(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "step", Preset::Default);
    event(cx, h, &view, ModeEvent::Enter(Mode::Step));
    let c = on(cx, h, &view, Blk::C);
    click(cx, h, c, none());
    assert_eq!(selected(cx, &view), Vec::<(usize, usize)>::new());
    assert_eq!(current_index(cx, &view), Some(1));
    assert_eq!(cursor_tick(cx, &view), BAR + 2 * QUARTER);
    let from = at(cx, h, &view, 2.0, 2 * BAR + QUARTER);
    let to = at(cx, h, &view, 0.0, 3 * BAR + QUARTER);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    up(cx, h, to, none());
    assert_eq!(
        selected(cx, &view),
        Vec::<(usize, usize)>::new(),
        "Step 모드는 러버밴드가 없다"
    );
    assert!(!band_rect(cx, &view));
    let empty = at(cx, h, &view, 2.0, QUARTER);
    double_click(cx, h, empty);
    assert_eq!(
        clips_of(cx, &view, 2),
        vec![(4 * BAR, 5 * BAR)],
        "더블클릭 생성도 없다"
    );
}

#[gpui_kit::test]
fn vim_visual_ends_on_press(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "vim", Preset::Vim);
    press(cx, h, "v");
    assert!(cx.read(|cx| view.read(cx).arrangement_visual().is_some()));
    let c = on(cx, h, &view, Blk::C);
    click(cx, h, c, none());
    assert!(cx.read(|cx| view.read(cx).arrangement_visual().is_none()));
    assert_eq!(selected(cx, &view), want(&[Blk::C]));
}

#[gpui_kit::test]
fn wheel_pinch_and_cmd_wheel_zoom_keep_pointer_tick(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "zoom", Preset::Default);
    let pt = at(cx, h, &view, 1.0, 2 * BAR);
    let x = f32::from(pt.x - at(cx, h, &view, 1.0, 0).x);
    let tick_under = |v: Viewport| v.first_tick + f64::from(x) / v.px_per_tick;
    hover(cx, h, pt);
    VisualTestContext::from_window(h, cx).simulate_event(ScrollEvent {
        position: pt,
        delta: ScrollDelta::Pixels(point(px(0.0), px(40.0))),
        modifiers: cmd(),
        touch_phase: TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    cx.run_until_parked();
    render(cx, h);
    let v = vp(cx, &view);
    assert!(v.px_per_tick > PX_PER_TICK, "위로 굴리면 확대: {v:?}");
    assert!((tick_under(v) - (2 * BAR) as f64).abs() < 1.0, "{v:?}");
    VisualTestContext::from_window(h, cx).simulate_event(PinchEvent {
        position: pt,
        delta: -0.2,
        modifiers: none(),
        phase: TouchPhase::Moved,
    });
    cx.run_until_parked();
    render(cx, h);
    let w = vp(cx, &view);
    assert!(w.px_per_tick < v.px_per_tick, "{w:?}");
    assert!((tick_under(w) - (2 * BAR) as f64).abs() < 1.0, "{w:?}");
    assert_eq!(
        cursor_tick(cx, &view),
        0,
        "마우스 줌은 커서를 옮기지 않는다"
    );
}
