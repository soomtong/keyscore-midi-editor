//! S4-T4a 적대적 리뷰 1회차의 깨뜨리기 시험. 리뷰 문서는 `docs/reports/s4-t4a/review-1.md`.
//! 도우미는 `tests/arrangement_mouse_select.rs`에서 복사했다(`setup_with`만 더함). `obs_`로 시작하는 시험은 지금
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
    MouseMoveEvent, MouseUpEvent, Pixels, Point, TestAppContext, VisualTestContext, point, px,
};
use keyscore_app::arrangement::Viewport;
use keyscore_app::arrangement::mouse::new_clip_span;
use keyscore_app::keymap::{self, Preset};
use keyscore_app::mode::{Mode, ModeEvent, View};
use keyscore_app::window::ProjectWindow;
use keyscore_app::{init, open_project_window};
use keyscore_core::{Channel, Clip, Note, Pitch, Project, Tick, Track, TrackColor, Velocity};
use proptest::prelude::*;

const QUARTER: u64 = 960;
const BAR: u64 = QUARTER * 4;
/// 시험 배율: 한 마디 = 96 px.
const PX_PER_TICK: f64 = 0.025;
/// `main-view`(패널 크기)의 4 px 여백 안쪽이 Element다.
const MAIN_PAD: f32 = 4.0;

// ---------- 픽스처 ----------

fn start(cx: &mut TestAppContext, name: &str, preset: Preset) {
    let dir = std::env::temp_dir().join(format!("ks-review-t4a-r1-{}-{name}", std::process::id()));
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

/// 스텝(4분음표)에 맞지 않는 시작의 클립. T0: X [0, 300), Y [300, 1마디). T1: Z [1마디, 2마디).
fn unaligned_project() -> Project {
    let mut p = Project::new();
    let mut t0 = Track::new("T0", Channel::new(1).unwrap(), TrackColor::new(0).unwrap());
    t0.insert_clip(clip(0, 300)).unwrap();
    t0.insert_clip(clip(300, BAR - 300)).unwrap();
    p.push_track(t0).unwrap();
    let mut t1 = Track::new("T1", Channel::new(2).unwrap(), TrackColor::new(1).unwrap());
    t1.insert_clip(clip(BAR, BAR)).unwrap();
    p.push_track(t1).unwrap();
    p
}

/// 결정 3절 6: 더블클릭(클립 위)은 「커서를 누른 칸(그 클립 안)에 둔 채」 그 클립을 연다. 누른 틱 500은 Y 안이지만
/// 스텝으로 내린 칸 0은 X 안이다. 피아노롤이 Y가 아니라 X를 연다.
#[gpui_kit::test]
fn double_click_on_unaligned_clip_opens_that_clip(cx: &mut TestAppContext) {
    let (h, view) = setup_with(cx, "dbl-unaligned", Preset::Default, unaligned_project());
    let p = at(cx, h, &view, 0.0, 500);
    double_click(cx, h, p);
    assert_eq!(view_of(cx, &view), View::PianoRoll);
    let (cursor, opened) = cx.read(|cx| {
        let this = view.read(cx);
        let p = this.document().read(cx).project();
        let t = &p.tracks()[0];
        let opened = this
            .piano_roll()
            .current_clip(Some(t))
            .and_then(|id| t.clip(id))
            .map(|c| (c.start().get(), c.end()));
        (this.piano_roll().cursor().tick.get(), opened)
    });
    assert_eq!(
        opened,
        Some((300, BAR)),
        "더블클릭한 클립 Y가 열려야 한다(커서 {cursor})"
    );
}

/// 같은 자리 한 번 클릭: 커서가 고른 클립(Y)의 시작으로 온다(지적 1 수정 뒤 결정 2절 3). 처음에는 커서가 X 안에
/// 남는 동작을 관찰로 고정했다.
#[gpui_kit::test]
fn click_on_unaligned_clip_moves_cursor_into_it(cx: &mut TestAppContext) {
    let (h, view) = setup_with(cx, "click-unaligned", Preset::Default, unaligned_project());
    let p = at(cx, h, &view, 0.0, 500);
    click(cx, h, p, none());
    assert_eq!(selected(cx, &view), vec![(0, 1)], "Y 하나");
    assert_eq!(cursor_tick(cx, &view), 300, "커서는 Y 시작");
}

/// 결정 3절 5: 러버밴드는 「누른 점과 지금 점이 마주 보는 직사각형」이고 트랙 아래 빈 자리에서 시작할 수 있다.
/// 누른 점의 행을 마지막 트랙 안으로 잘라 기억하므로 직사각형의 아래 변이 누른 점이 아니라 마지막 트랙의 아래로 간다.
#[gpui_kit::test]
fn band_rect_from_below_tracks_starts_at_press_point(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "band-below-rect", Preset::Default);
    let from = at(cx, h, &view, 5.0, 3 * BAR);
    let to = at(cx, h, &view, 1.0, 2 * BAR);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    let v = vp(cx, &view);
    let band = cx
        .read(|cx| view.read(cx).arrangement().scene().band)
        .expect("직사각형");
    let press_y = v.y_of(5.0) + v.row_height / 2.0;
    assert!(
        (band.y + band.h - press_y).abs() < 1.0,
        "아래 변 {} ≠ 누른 y {press_y} ({band:?})",
        band.y + band.h
    );
    up(cx, h, to, none());
}

/// `Esc`가 vim 프리셋에서도 러버밴드를 취소한다(vim 가로채기보다 먼저).
#[gpui_kit::test]
fn vim_escape_cancels_band_and_restores_selection(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "vim-esc", Preset::Vim);
    let a = on(cx, h, &view, Blk::A);
    click(cx, h, a, none());
    let from = at(cx, h, &view, 2.0, 2 * BAR + QUARTER);
    let to = at(cx, h, &view, 0.0, 3 * BAR + QUARTER);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::B, Blk::C]));
    press(cx, h, "escape");
    assert_eq!(selected(cx, &view), want(&[Blk::A]));
    assert!(!band_rect(cx, &view));
    up(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::A]));
}

/// 선택된 클립을 누르고 문턱을 넘겨 끌면 떼도 줄이지 않는다(T4b 자리, 이 Task에서는 아무 일 없음).
#[gpui_kit::test]
fn drag_on_selected_clip_neither_collapses_nor_bands(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "drag-sel", Preset::Default);
    press(cx, h, "cmd-a");
    let undo = undo_len(cx, &view);
    let b = on(cx, h, &view, Blk::B);
    let far = at(cx, h, &view, 2.0, 3 * BAR);
    down(cx, h, b, none());
    drag_to(cx, h, far, none());
    assert!(!band_rect(cx, &view));
    up(cx, h, far, none());
    assert_eq!(selected(cx, &view), want(&[Blk::A, Blk::B, Blk::C, Blk::D]));
    assert_eq!(undo_len(cx, &view), undo);
}

/// 선택된 클립을 누른 채 모드를 바꿨다 돌아오면 조작이 버려져 뗌이 선택을 줄이지 않는다(결정 2절 1).
#[gpui_kit::test]
fn mode_roundtrip_while_pressed_drops_collapse(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "mode-rt", Preset::Default);
    press(cx, h, "cmd-a");
    let b = on(cx, h, &view, Blk::B);
    down(cx, h, b, none());
    event(cx, h, &view, ModeEvent::Enter(Mode::Step));
    event(cx, h, &view, ModeEvent::Enter(Mode::Normal));
    let before = selected(cx, &view);
    up(cx, h, b, none());
    assert_eq!(selected(cx, &view), before);
}

/// 선택된 클립을 누른 채 `Esc`: 조작을 취소하고 뗌은 줄이지 않는다.
#[gpui_kit::test]
fn obs_escape_while_pressing_selected_clip_cancels_collapse(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "esc-collapse", Preset::Default);
    press(cx, h, "cmd-a");
    let b = on(cx, h, &view, Blk::B);
    down(cx, h, b, none());
    press(cx, h, "escape");
    up(cx, h, b, none());
    assert_eq!(selected(cx, &view), want(&[Blk::A, Blk::B, Blk::C, Blk::D]));
}

/// `Cmd+클릭`으로 같은 클립을 빠르게 넣었다 빼면 두 번째 누름도 빼기다(제안 4 수용 뒤 결정 3절 6). 처음에는
/// `clip::Open`이 되는 동작을 관찰로 고정했다.
#[gpui_kit::test]
fn cmd_double_click_toggles_twice(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "cmd-dbl", Preset::Default);
    let a = on(cx, h, &view, Blk::A);
    let c = on(cx, h, &view, Blk::C);
    click(cx, h, a, none());
    click(cx, h, c, cmd());
    down_n(cx, h, c, cmd(), 2);
    up_n(cx, h, c, cmd(), 2);
    assert_eq!(view_of(cx, &view), View::Arrangement);
    assert_eq!(selected(cx, &view), want(&[Blk::A]));
}

/// `Shift+누름`(빈 곳, 그 트랙에 선택 없음)은 보통 빈 곳 누름이다: 누를 때 선택을 그대로 두고 끌면 러버밴드
/// (제안 5 수용 뒤 결정 3절 4). 처음에는 누를 때 비우고 러버밴드가 없는 동작을 관찰로 고정했다.
#[gpui_kit::test]
fn shift_press_on_empty_without_base_is_a_plain_empty_press(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "shift-empty", Preset::Default);
    let d = on(cx, h, &view, Blk::D);
    click(cx, h, d, none());
    let from = at(cx, h, &view, 0.0, 3 * BAR + QUARTER);
    let to = at(cx, h, &view, 1.0, BAR);
    down(cx, h, from, shift());
    assert_eq!(selected(cx, &view), want(&[Blk::D]), "누를 때는 그대로");
    drag_to(cx, h, to, shift());
    assert!(band_rect(cx, &view), "끌면 러버밴드");
    up(cx, h, to, shift());
    assert_eq!(selected(cx, &view), want(&[Blk::B, Blk::C]));
    // 선택 클립이 없는 트랙(T2)의 빈 곳에서 끌지 않고 떼면 보통 빈 곳 클릭: 선택을 비운다
    let empty = at(cx, h, &view, 2.0, QUARTER);
    click(cx, h, empty, shift());
    assert_eq!(selected(cx, &view), Vec::<(usize, usize)>::new());
}

/// 트랙 아래 빈 자리 더블클릭은 아무것도 만들지 않는다(결정에 없음).
#[gpui_kit::test]
fn obs_double_click_below_tracks_creates_nothing(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "dbl-below", Preset::Default);
    let undo = undo_len(cx, &view);
    let p = at(cx, h, &view, 4.0, 3 * BAR);
    double_click(cx, h, p);
    assert_eq!(undo_len(cx, &view), undo);
    assert_eq!(view_of(cx, &view), View::Arrangement);
}

/// 배치 뷰 밖(위 툴바 쪽)으로 끌어 떼면 직사각형은 가장자리에서 멈추고 선택도 그만큼이다.
#[gpui_kit::test]
fn band_released_outside_view_is_clamped(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "band-out", Preset::Default);
    let from = at(cx, h, &view, 2.0, 2 * BAR + QUARTER);
    let main = cx
        .update_window(h, |_, window, _| window.find("main-view").bounds())
        .unwrap();
    let outside = point(from.x + px(30.0), main.origin.y - px(20.0));
    down(cx, h, from, none());
    drag_to(cx, h, outside, none());
    up(cx, h, outside, none());
    assert_eq!(selected(cx, &view), want(&[Blk::B, Blk::C]));
}

/// 더블클릭 생성 뒤 같은 자리를 다시 더블클릭하면(이제 클립 위) 그 새 클립을 연다.
#[gpui_kit::test]
fn double_click_twice_creates_then_opens(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "dbl-twice", Preset::Default);
    let p = at(cx, h, &view, 2.0, BAR + 2 * QUARTER);
    double_click(cx, h, p);
    assert_eq!(
        clips_of(cx, &view, 2),
        vec![(BAR, 2 * BAR), (4 * BAR, 5 * BAR)]
    );
    double_click(cx, h, p);
    assert_eq!(view_of(cx, &view), View::PianoRoll);
    assert_eq!(current_index(cx, &view), Some(2));
    assert_eq!(cursor_tick(cx, &view), BAR + 2 * QUARTER);
}

// ---------- 순수 계산 ----------

proptest! {
    /// 더블클릭 빈 곳 구간: 누른 틱을 품고, 누른 틱의 마디 안이며, 어떤 클립과도 겹치지 않는다. 클립 안이면 `None`.
    #[test]
    fn new_clip_span_is_free_and_within_bar(
        raw in prop::collection::vec((0u64..8 * BAR, 1u64..2 * BAR), 0..6),
        tick in 0u64..10 * BAR,
    ) {
        let mut t = Track::new("T", Channel::new(1).unwrap(), TrackColor::new(0).unwrap());
        for (s, l) in raw {
            let _ = t.insert_clip(Clip::new(Tick::new(s), l).unwrap());
        }
        let p = Project::new();
        let meter = p.meter_map();
        let inside = t.clips().any(|(_, c)| c.start().get() <= tick && tick < c.end());
        let span = new_clip_span(meter, &t, Tick::new(tick));
        if inside {
            prop_assert!(span.is_none());
        } else {
            let (s, len) = span.expect("빈 자리");
            let (s, e) = (s.get(), s.get() + len);
            prop_assert!(s <= tick && tick < e);
            prop_assert!(s >= tick / BAR * BAR && e <= (tick / BAR + 1) * BAR);
            for (_, c) in t.clips() {
                prop_assert!(c.end() <= s || c.start().get() >= e, "{:?}", (s, e));
            }
        }
    }
}
