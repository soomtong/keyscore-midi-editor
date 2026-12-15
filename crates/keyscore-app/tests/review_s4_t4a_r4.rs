//! S4-T4a 적대적 리뷰 4회차(좁은 확인)의 깨뜨리기 시험. 리뷰 문서는 `docs/reports/s4-t4a/review-4.md`.
//! 도우미는 `tests/review_s4_t4a_r3.rs`에서 복사했다. 범위는 3회차 지적 둘의 수정(d94ca98 문서 판이 바뀌면 러버밴드
//! 취소, e838f09 `set_current_track`의 다시 계산)이다. `obs_`로 시작하는 시험은 지금 동작을 고정하는 관찰이다.
#![allow(
    clippy::float_cmp,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::many_single_char_names,
    dead_code,
    unused_imports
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
    let dir = std::env::temp_dir().join(format!("ks-review-t4a-r4-{}-{name}", std::process::id()));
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

fn track_count(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> usize {
    cx.read(|cx| view.read(cx).document().read(cx).project().tracks().len())
}

// ---------- 깨뜨리기 ----------

/// 지적 1 수정(d94ca98)의 거짓 취소 확인: 문서를 바꾸지 않는 키(커서 이동 `right`, 트랙 바꾸기 `tab`)를 누른 채 쳐도
/// 판은 그대로라 러버밴드는 살아 있고, 이어지는 끌기가 선택을 다시 계산한다.
#[gpui_kit::test]
fn non_edit_keys_during_band_keep_band_live(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "band-non-edit", Preset::Default);
    let from = at(cx, h, &view, 2.0, 2 * BAR);
    let to = at(cx, h, &view, 2.0, 4 * BAR + QUARTER);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::D]));
    let undo = undo_len(cx, &view);
    press(cx, h, "right tab");
    assert_eq!(undo_len(cx, &view), undo, "문서는 그대로");
    assert!(band_rect(cx, &view), "러버밴드는 살아 있다");
    assert_eq!(selected(cx, &view), want(&[Blk::D]));
    let to2 = at(cx, h, &view, 1.0, 4 * BAR + QUARTER);
    drag_to(cx, h, to2, none());
    assert_eq!(selected(cx, &view), want(&[Blk::C, Blk::D]), "다시 계산");
    up(cx, h, to2, none());
    assert_eq!(selected(cx, &view), want(&[Blk::C, Blk::D]));
}

/// 누름 처리 안의 편집(더블클릭 생성)이 판을 올린 뒤에도, 다음 누름이 새 판을 기억하므로 그 러버밴드는 취소되지
/// 않는다. 새로 만든 클립도 고른다.
#[gpui_kit::test]
fn band_after_double_click_create_is_not_cancelled(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "band-after-create", Preset::Default);
    let empty = at(cx, h, &view, 1.0, 3 * BAR + QUARTER);
    double_click(cx, h, empty);
    let t1 = clips_of(cx, &view, 1);
    assert_eq!(t1.len(), 2, "빈 클립을 만들었다: {t1:?}");
    assert_eq!(t1[1].0, 3 * BAR);
    let from = at(cx, h, &view, 1.0, 2 * BAR + 3 * QUARTER);
    let to = at(cx, h, &view, 1.0, 3 * BAR + QUARTER);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    assert!(band_rect(cx, &view));
    assert_eq!(selected(cx, &view), vec![(1, 1)]);
    let to2 = at(cx, h, &view, 2.0, 4 * BAR + QUARTER);
    drag_to(cx, h, to2, none());
    assert_eq!(selected(cx, &view), vec![(1, 1), (2, 0)], "다시 계산");
    up(cx, h, to2, none());
    assert_eq!(selected(cx, &view), vec![(1, 1), (2, 0)]);
}

/// undo·redo는 판을 올린다(같은 값으로 돌아가지 않는다). 누른 채 `cmd-z`면 러버밴드가 취소되고 선택은 그대로이며,
/// 그 뒤 끌기·뗌이 선택을 바꾸지 않는다. undo 뒤 새 러버밴드는 정상으로 다시 계산한다.
#[gpui_kit::test]
fn undo_during_band_cancels_and_later_band_works(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "band-undo", Preset::Default);
    let d = on(cx, h, &view, Blk::D);
    click(cx, h, d, none());
    press(cx, h, "alt-l");
    assert_eq!(clips_of(cx, &view, 2), vec![(5 * BAR, 6 * BAR)]);
    let from = at(cx, h, &view, 2.0, 3 * BAR);
    let to = at(cx, h, &view, 2.0, 5 * BAR + QUARTER);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::D]));
    press(cx, h, "cmd-z");
    assert_eq!(clips_of(cx, &view, 2), vec![(4 * BAR, 5 * BAR)], "되돌렸다");
    assert!(!band_rect(cx, &view), "러버밴드 취소");
    assert_eq!(selected(cx, &view), want(&[Blk::D]), "선택은 그대로");
    let far = at(cx, h, &view, 0.0, 5 * BAR + QUARTER);
    drag_to(cx, h, far, none());
    assert_eq!(selected(cx, &view), want(&[Blk::D]), "취소 뒤 끌기는 무시");
    up(cx, h, far, none());
    assert_eq!(selected(cx, &view), want(&[Blk::D]), "뗀 뒤에도");
    // 새 러버밴드(redo 뒤)도 정상으로 다시 계산한다
    press(cx, h, "cmd-shift-z");
    assert_eq!(
        clips_of(cx, &view, 2),
        vec![(5 * BAR, 6 * BAR)],
        "다시 했다"
    );
    let from = at(cx, h, &view, 2.0, 2 * BAR);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    assert!(band_rect(cx, &view));
    assert_eq!(selected(cx, &view), want(&[Blk::D]));
    let to2 = at(cx, h, &view, 1.0, 5 * BAR + QUARTER);
    drag_to(cx, h, to2, none());
    assert_eq!(selected(cx, &view), want(&[Blk::C, Blk::D]));
    up(cx, h, to2, none());
    assert_eq!(selected(cx, &view), want(&[Blk::C, Blk::D]));
}

/// 누른 채 redo도 같다(판이 오른다).
#[gpui_kit::test]
fn redo_during_band_cancels_and_keeps_selection(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "band-redo", Preset::Default);
    let d = on(cx, h, &view, Blk::D);
    click(cx, h, d, none());
    press(cx, h, "alt-l cmd-z");
    assert_eq!(clips_of(cx, &view, 2), vec![(4 * BAR, 5 * BAR)]);
    let from = at(cx, h, &view, 2.0, 3 * BAR);
    let to = at(cx, h, &view, 2.0, 4 * BAR + QUARTER);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::D]));
    press(cx, h, "cmd-shift-z");
    assert_eq!(clips_of(cx, &view, 2), vec![(5 * BAR, 6 * BAR)]);
    assert!(!band_rect(cx, &view));
    assert_eq!(selected(cx, &view), want(&[Blk::D]), "민 D가 남는다");
    up(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::D]));
}

/// 3회차 지적 1의 같은 모양(`clip_move_track`): 처리기 안 `set_clip_selection` 뒤 `select_track_at` →
/// `set_current_track` → `arrangement_view_changed`(e838f09가 더한 호출)가 판 어긋남으로 취소만 하고, 옮긴 D 선택을
/// 덮지 않는다. 재귀도 없다.
#[gpui_kit::test]
fn move_track_during_band_keeps_moved_clip_selected(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "band-move-track", Preset::Default);
    let from = at(cx, h, &view, 2.0, 3 * BAR);
    let to = at(cx, h, &view, 2.0, 4 * BAR + QUARTER);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::D]));
    press(cx, h, "right");
    assert_eq!(cursor_tick(cx, &view), 4 * BAR);
    press(cx, h, "alt-k");
    assert_eq!(clips_of(cx, &view, 2), vec![], "D가 T1으로");
    assert_eq!(
        clips_of(cx, &view, 1),
        vec![(BAR, 2 * BAR + 2 * QUARTER), (4 * BAR, 5 * BAR)]
    );
    assert_eq!(current_index(cx, &view), Some(1));
    assert!(!band_rect(cx, &view));
    assert_eq!(selected(cx, &view), vec![(1, 1)], "옮긴 D가 선택에 남는다");
    up(cx, h, to, none());
    assert_eq!(selected(cx, &view), vec![(1, 1)]);
}

/// 대조: 러버밴드 없이 같은 `alt-k`.
#[gpui_kit::test]
fn obs_move_track_without_band_keeps_selection(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "move-track-plain", Preset::Default);
    let d = on(cx, h, &view, Blk::D);
    click(cx, h, d, none());
    press(cx, h, "alt-k");
    assert_eq!(selected(cx, &view), vec![(1, 1)]);
    assert_eq!(current_index(cx, &view), Some(1));
}

/// 문서를 바꾸며 현재 트랙도 바꾸는 키(`cmd-t` 새 트랙): `set_current_track`의 다시 계산이 새 문서로 러버밴드를 계산하지
/// 않고 취소한다. 끄는 동안 = 뗀 뒤.
#[gpui_kit::test]
fn new_track_during_band_cancels(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "band-new-track", Preset::Default);
    let from = at(cx, h, &view, 2.0, 3 * BAR);
    let to = at(cx, h, &view, 2.0, 4 * BAR + QUARTER);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::D]));
    press(cx, h, "cmd-t");
    assert_eq!(track_count(cx, &view), 4);
    assert!(!band_rect(cx, &view), "문서가 바뀌었으니 취소");
    let live = selected(cx, &view);
    let far = at(cx, h, &view, 0.0, QUARTER);
    drag_to(cx, h, far, none());
    assert_eq!(selected(cx, &view), live);
    up(cx, h, far, none());
    assert_eq!(selected(cx, &view), live);
}

/// e838f09: 누름이 다른 트랙 행을 고를 때(`select_track_at` → `set_current_track` → `arrangement_view_changed`)는
/// 조작이 비어 있어 앞 러버밴드를 되살리거나 선택을 덮지 않는다. 행 0 클립 A를 누른 뒤 행 2 빈 곳에서 시작한
/// 러버밴드는 그 자리부터다.
#[gpui_kit::test]
fn press_on_other_track_does_not_revive_or_overwrite(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "press-other-track", Preset::Default);
    let from = at(cx, h, &view, 0.0, 3 * BAR + QUARTER);
    let to = at(cx, h, &view, 1.0, BAR / 2);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::A, Blk::B, Blk::C]));
    up(cx, h, to, none());
    let a = on(cx, h, &view, Blk::A);
    click(cx, h, a, none());
    assert_eq!(selected(cx, &view), want(&[Blk::A]));
    let c = on(cx, h, &view, Blk::C);
    click(cx, h, c, cmd());
    assert_eq!(selected(cx, &view), want(&[Blk::A, Blk::C]));
    assert_eq!(current_index(cx, &view), Some(1));
    let from = at(cx, h, &view, 2.0, 3 * BAR);
    down(cx, h, from, none());
    assert_eq!(current_index(cx, &view), Some(2));
    assert!(!band_rect(cx, &view));
    let to = at(cx, h, &view, 2.0, 4 * BAR + QUARTER);
    drag_to(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::D]));
    up(cx, h, to, none());
    assert_eq!(selected(cx, &view), want(&[Blk::D]));
}
