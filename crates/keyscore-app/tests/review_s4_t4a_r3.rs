//! S4-T4a 적대적 리뷰 3회차의 깨뜨리기 시험. 리뷰 문서는 `docs/reports/s4-t4a/review-3.md`.
//! 도우미는 `tests/review_s4_t4a_r2.rs`에서 복사했다. `obs_`로 시작하는 시험은 지금
//! 동작을 고정하는 관찰이고, 그 밖의 시험은 결정 `2026-12-15-s4-t4-clip-mouse.md`가 정한 동작을 요구한다.
#![allow(
    clippy::float_cmp,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::many_single_char_names,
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
use keyscore_app::arrangement::mouse::{Anchor, Band, band_between};
use keyscore_app::keymap::{self, Preset};
use keyscore_app::mode::Mode;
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
    let dir = std::env::temp_dir().join(format!("ks-review-t4a-r3-{}-{name}", std::process::id()));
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

/// 트랙 `n`개, 트랙마다 [0, 1마디) 클립 하나.
fn tall_project(n: usize) -> Project {
    let mut p = Project::new();
    for i in 0..n {
        let mut t = Track::new(
            format!("T{i}"),
            Channel::new(u8::try_from(i % 9).unwrap() + 1).unwrap(),
            TrackColor::new(u8::try_from(i % 8).unwrap()).unwrap(),
        );
        t.insert_clip(clip(0, BAR)).unwrap();
        p.push_track(t).unwrap();
    }
    p
}

fn rows_of(sel: &[(usize, usize)]) -> Vec<usize> {
    sel.iter().map(|&(r, _)| r).collect()
}

/// 지적 2 수정(커서 따라가기 → `arrangement_view_changed`)의 부작용. 러버밴드로 D를 고른 채 커서를 D로 옮기고
/// `Alt+l`(클립 밀기)을 치면, 처리기 안의 `put_cursor` → `cursor_moved_quietly`가 문서 관찰자(조작 취소)보다 먼저
/// 러버밴드를 새 문서로 다시 계산한다. 민 D는 직사각형 밖이라 선택이 비고, 그 뒤 관찰자가 조작을 취소해 빈 선택이
/// 남는다. 결정 3절 5 「문서가 바뀌면 러버밴드를 취소하고 선택은 바뀐 문서에 맞춘 그대로 둔다」와 다르다(키 밀기는
/// 선택을 유지한다, `arrangement_clip_keys`).
#[gpui_kit::test]
fn nudge_during_band_keeps_nudged_clip_selected(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "band-nudge", Preset::Default);
    let from = at(cx, h, &view, 2.0, 3 * BAR);
    let to = at(cx, h, &view, 2.0, 4 * BAR + QUARTER);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::D]));
    // 커서를 D 시작으로(배치 뷰 `right` = 다음 클립 경계)
    press(cx, h, "right");
    assert_eq!(cursor_tick(cx, &view), 4 * BAR);
    assert_eq!(selected(cx, &view), want(&[Blk::D]));
    let undo = undo_len(cx, &view);
    press(cx, h, "alt-l");
    assert_eq!(undo_len(cx, &view), undo + 1, "밀었다");
    assert_eq!(clips_of(cx, &view, 2), vec![(5 * BAR, 6 * BAR)]);
    assert_eq!(
        selected(cx, &view),
        want(&[Blk::D]),
        "민 클립은 선택에 남아야 한다"
    );
    up(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::D]), "뗀 뒤에도");
}

/// 같은 처리기 순서를 러버밴드 없이: 키로 고른 D를 밀면 선택이 남는다(대조).
#[gpui_kit::test]
fn obs_nudge_without_band_keeps_selection(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "nudge-plain", Preset::Default);
    let d = on(cx, h, &view, Blk::D);
    click(cx, h, d, none());
    press(cx, h, "alt-l");
    assert_eq!(clips_of(cx, &view, 2), vec![(5 * BAR, 6 * BAR)]);
    assert_eq!(selected(cx, &view), want(&[Blk::D]));
}

/// 결정 3절 5(리뷰 2 대응 뒤): 「커서 따라가기로 뷰포트가 바뀌면 포인터를 움직이지 않아도 선택이 다시 계산된다」.
/// `cursor::LastTrack`(배치 뷰 `ctrl-j`)은 `select_track_at` → `set_current_track`의 `ensure_visible`로 세로
/// 스크롤하지만 `cursor_moved_quietly`를 지나지 않아 `arrangement_view_changed`가 불리지 않는다. 직사각형은 새
/// 뷰포트로 아래로 늘어나는데 선택 강조는 앞 행에 남고, 뗄 때만 다시 계산된다(MS-1).
#[gpui_kit::test]
fn last_track_key_during_band_recomputes_selection(cx: &mut TestAppContext) {
    let (h, view) = setup_with(cx, "band-last-track", Preset::Default, tall_project(40));
    let from = at(cx, h, &view, 0.0, 2 * BAR);
    let to = at(cx, h, &view, 2.0, BAR / 2);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    assert_eq!(rows_of(&selected(cx, &view)), vec![0, 1, 2]);
    press(cx, h, "ctrl-j");
    assert_eq!(current_index(cx, &view), Some(39));
    let v = vp(cx, &view);
    assert!(v.first_row > 5.0, "세로로 스크롤해야 한다: {v:?}");
    let live = selected(cx, &view);
    up(cx, h, to, none());
    let released = selected(cx, &view);
    assert!(
        released.len() > 3,
        "뗀 선택은 새 뷰포트의 직사각형: {released:?}"
    );
    assert_eq!(live, released, "끄는 동안 강조 = 뗀 뒤 선택(그린 직사각형)");
}

/// 같은 길의 `Tab`(`track::Next`)도 `ensure_visible`만 한다. 맨 아래 보이는 행에서 한 번 더 내려가면 세로로 스크롤하고
/// 선택은 다시 계산되지 않는다.
#[gpui_kit::test]
fn tab_scroll_during_band_recomputes_selection(cx: &mut TestAppContext) {
    let (h, view) = setup_with(cx, "band-tab", Preset::Default, tall_project(40));
    let v = vp(cx, &view);
    let last_full = (v.rows_visible().floor() as usize).saturating_sub(1);
    let from = at(cx, h, &view, last_full as f32, 2 * BAR);
    let to = at(cx, h, &view, 0.0, BAR / 2);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    assert_eq!(current_index(cx, &view), Some(last_full));
    let first = rows_of(&selected(cx, &view));
    assert_eq!(first, (0..=last_full).collect::<Vec<_>>());
    press(cx, h, "tab tab");
    assert!(vp(cx, &view).first_row > 0.0, "{:?}", vp(cx, &view));
    let live = selected(cx, &view);
    up(cx, h, to, none());
    assert_eq!(live, selected(cx, &view), "끄는 동안 강조 = 뗀 뒤 선택");
}

/// 지적 2 수정 확인: `cmd-0`(줌 초기화)도 다시 계산한다.
#[gpui_kit::test]
fn zoom_reset_key_during_band_recomputes_selection(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "band-zoom-reset", Preset::Default);
    let from = at(cx, h, &view, 2.0, 3 * BAR);
    let to = at(cx, h, &view, 2.0, 4 * BAR + QUARTER);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::D]));
    let before = vp(cx, &view).px_per_tick;
    press(cx, h, "cmd-0");
    assert!(
        (vp(cx, &view).px_per_tick - before).abs() > 1e-6,
        "줌이 바뀌어야 의미가 있다"
    );
    let live = selected(cx, &view);
    up(cx, h, to, none());
    assert_eq!(live, selected(cx, &view));
}

/// 지적 1 수정 확인(세로): 위가 반쯤 잘린 행의 클립을 눌러도 세로로 스크롤하지 않고, 더블클릭이 그 클립을 연다.
#[gpui_kit::test]
fn press_on_half_hidden_top_row_does_not_scroll_and_double_click_opens(cx: &mut TestAppContext) {
    let (h, view) = setup_with(cx, "half-row", Preset::Default, tall_project(40));
    let rh = vp(cx, &view).row_height;
    cx.read(|cx| view.read(cx).arrangement().scroll_by(0.0, rh * 1.5));
    render(cx, h);
    let v = vp(cx, &view);
    assert!((v.first_row - 1.5).abs() < 1e-3, "{v:?}");
    let main = cx
        .update_window(h, |_, window, _| window.find("main-view").bounds())
        .unwrap();
    // 행 1의 보이는 아래 절반 가운데
    let y = MAIN_PAD + v.y_of(1.0) + v.row_height * 0.75;
    let x = MAIN_PAD + v.x_of((BAR / 2) as f64);
    let p = main.origin + point(px(x), px(y));
    click(cx, h, p, none());
    assert_eq!(current_index(cx, &view), Some(1));
    assert_eq!(rows_of(&selected(cx, &view)), vec![1]);
    assert!(
        (vp(cx, &view).first_row - 1.5).abs() < 1e-3,
        "{:?}",
        vp(cx, &view)
    );
    let undo = undo_len(cx, &view);
    down_n(cx, h, p, none(), 2);
    up_n(cx, h, p, none(), 2);
    assert_eq!(undo_len(cx, &view), undo);
    assert_eq!(view_of(cx, &view), View::PianoRoll);
}

/// 지적 1 수정 확인: `Cmd`·`Shift` 누름(오른쪽 끝의 스텝에 안 맞는 클립)도 스크롤하지 않는다.
#[gpui_kit::test]
fn modified_press_near_right_edge_does_not_scroll(cx: &mut TestAppContext) {
    let (h, view, s) = edge_setup(cx, "edge-mods", (20 * BAR + 400) as f64);
    let before = vp(cx, &view).first_tick;
    let p = at(cx, h, &view, 0.0, s + 5);
    click(cx, h, p, cmd());
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    assert_eq!(vp(cx, &view).first_tick, before);
    click(cx, h, p, shift());
    assert_eq!(vp(cx, &view).first_tick, before);
    assert_eq!(cursor_tick(cx, &view), s);
}

/// 관찰: Step 모드 누름은 되돌리기 밖이라(결정 2절 1 「지금처럼」) 오른쪽 끝에 걸친 칸을 누르면 지금도 스크롤한다.
/// 같은 자리 Normal 누름은 스크롤하지 않는다.
#[gpui_kit::test]
fn obs_step_mode_press_on_edge_cell_scrolls_but_normal_does_not(cx: &mut TestAppContext) {
    let (h, view, _) = edge_setup(cx, "edge-step", (20 * BAR - 400) as f64);
    let before = vp(cx, &view).first_tick;
    // 칸 [19마디 + 3/4, 20마디)는 오른쪽 끝(20마디 − 400)에 걸친다
    let p = at(cx, h, &view, 0.0, 20 * BAR - 600);
    click(cx, h, p, none());
    assert_eq!(cursor_tick(cx, &view), 20 * BAR - QUARTER);
    assert_eq!(
        vp(cx, &view).first_tick,
        before,
        "Normal은 스크롤하지 않는다"
    );
    let (h2, view2, _) = edge_setup(cx, "edge-step-2", (20 * BAR - 400) as f64);
    event(cx, h2, &view2, ModeEvent::Enter(Mode::Step));
    let before = vp(cx, &view2).first_tick;
    let p = at(cx, h2, &view2, 0.0, 20 * BAR - 600);
    click(cx, h2, p, none());
    assert_eq!(cursor_tick(cx, &view2), 20 * BAR - QUARTER);
    assert!(
        vp(cx, &view2).first_tick > before,
        "Step은 커서 칸을 보이려고 스크롤한다"
    );
}

/// 관찰: 피아노롤에서 커서를 옮겨도(`cursor_moved_quietly` → `arrangement_view_changed`) 배치 뷰 선택·뷰포트는
/// 그대로다.
#[gpui_kit::test]
fn obs_piano_roll_cursor_move_leaves_arrangement_alone(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "pr-side", Preset::Default);
    let c = on(cx, h, &view, Blk::C);
    double_click(cx, h, c);
    assert_eq!(view_of(cx, &view), View::PianoRoll);
    let before = vp(cx, &view);
    let sel = selected(cx, &view);
    press(cx, h, "right right down ctrl-right");
    assert_eq!(selected(cx, &view), sel);
    assert_eq!(vp(cx, &view).first_tick, before.first_tick);
    assert_eq!(vp(cx, &view).first_row, before.first_row);
}

/// 지적 3 수정의 경계: 위쪽 점이 마지막 트랙 행 안(2.999)이면 고르고, 정확히 트랙 아래(3.0)부터 없다. 위쪽 점이 트랙
/// 안이고 아래쪽이 멀리 아래여도 마지막 트랙까지.
#[test]
fn band_between_boundary_rows() {
    let a = |row: f32| Anchor { tick: 0.0, row };
    let b = |row: f32| Anchor { tick: 3840.0, row };
    assert_eq!(
        band_between(a(2.999), b(7.0), 3),
        Some(Band {
            top: 2,
            bottom: 2,
            lo: Tick::new(0),
            hi: Tick::new(3840),
        })
    );
    assert_eq!(band_between(a(3.0), b(7.0), 3), None);
    assert_eq!(band_between(b(7.0), a(3.0), 3), None);
    assert_eq!(
        band_between(a(0.0), b(100.0), 3).map(|x| (x.top, x.bottom)),
        Some((0, 2))
    );
    // 음수(뷰포트 위)는 0으로
    assert_eq!(
        band_between(a(-5.0), b(4.0), 3).map(|x| (x.top, x.bottom)),
        Some((0, 2))
    );
}
