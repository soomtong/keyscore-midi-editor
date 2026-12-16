//! S4-T4b 적대적 리뷰 1회차(app). 배치 뷰 클립 드래그를 헤드리스 창에서 깨뜨려 본다. 도우미는
//! `arrangement_mouse_drag.rs`에서 복사했다. `obs_`는 지금 동작을 고정하는 관찰 시험이다. MIDI는 쓰지 않는다.
#![allow(
    clippy::float_cmp,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    dead_code
)]

mod support;
use support::OpenNow as _;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Capslock, Entity, Modifiers, ModifiersChangedEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, TestAppContext,
    VisualTestContext, point, px,
};
use keyscore_app::arrangement::Viewport;
use keyscore_app::keymap::{self, Preset};
use keyscore_app::mode::View;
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
    let dir = std::env::temp_dir().join(format!("ks-rev-s4t4b-{}-{name}", std::process::id()));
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

fn alt() -> Modifiers {
    Modifiers {
        alt: true,
        ..Modifiers::default()
    }
}

fn modifiers_changed(cx: &mut TestAppContext, handle: AnyWindowHandle, modifiers: Modifiers) {
    VisualTestContext::from_window(handle, cx).simulate_event(ModifiersChangedEvent {
        modifiers,
        capslock: Capslock::default(),
    });
    cx.run_until_parked();
    render(cx, handle);
}

fn messages(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Vec<String> {
    cx.read(|cx| {
        view.read(cx)
            .messages()
            .iter()
            .map(ToString::to_string)
            .collect()
    })
}

fn last_message(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> String {
    messages(cx, view).last().cloned().unwrap_or_default()
}

/// 그린 드래그 고스트: (트랙 행, 시작 틱, 끝 틱, 거부). 행·틱 순.
fn ghosts(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Vec<(usize, u64, u64, bool)> {
    let v = vp(cx, view);
    let scene = cx.read(|cx| view.read(cx).arrangement().scene());
    let mut out: Vec<_> = scene
        .drag
        .iter()
        .map(|g| {
            let tick = |x: f32| (v.first_tick + f64::from(x) / v.px_per_tick).round() as u64;
            let row = (v.first_row + g.rect.y / v.row_height).round() as usize;
            (row, tick(g.rect.x), tick(g.rect.x + g.rect.w), g.blocked)
        })
        .collect();
    out.sort_unstable();
    out
}

/// 누르고 `to`까지 끌어 뗀다. 누름은 수식키 없이, 끌기·뗌은 `modifiers`.
#[allow(clippy::too_many_arguments)]
fn drag(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    view: &Entity<ProjectWindow>,
    from: (f32, u64),
    to: (f32, u64),
    modifiers: Modifiers,
) {
    let a = at(cx, handle, view, from.0, from.1);
    let b = at(cx, handle, view, to.0, to.1);
    down(cx, handle, a, none());
    drag_to(cx, handle, b, modifiers);
    up(cx, handle, b, modifiers);
}

/// 끝 영역 안쪽 한 픽셀(40틱 = 1 px).
const EDGE: u64 = 40;

// ---------- 본체 이동 ----------

/// REQ 7.4 「`v`로 고른 뒤 마우스로 끌어도 된다」: vim 비주얼로 A·B를 고른 뒤 A를 끌면 A·B가 함께 옮겨져야 한다.
#[gpui_kit::test]
fn visual_selection_then_drag_moves_whole_selection(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "visual", Preset::Vim);
    press(cx, h, "v l l");
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, 1)]);
    drag(
        cx,
        h,
        &view,
        (0.0, BAR / 2),
        (0.0, BAR / 2 + 4 * BAR),
        none(),
    );
    assert_eq!(
        clips_of(cx, &view, 0),
        vec![(4 * BAR, 5 * BAR), (6 * BAR, 7 * BAR)],
        "비주얼 선택 전부가 옮겨져야 한다"
    );
}

/// 같은 동작을 기본 프리셋의 `Shift+이동` 선택으로: 키로 고른 선택은 누름 뒤에도 남는다(대조군).
#[gpui_kit::test]
fn key_selection_then_drag_moves_whole_selection(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "keysel", Preset::Default);
    let a = at(cx, h, &view, 0.0, BAR / 2);
    let b = at(cx, h, &view, 0.0, 2 * BAR + BAR / 2);
    click(cx, h, a, none());
    click(cx, h, b, cmd());
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, 1)]);
    drag(
        cx,
        h,
        &view,
        (0.0, BAR / 2),
        (0.0, BAR / 2 + 4 * BAR),
        none(),
    );
    assert_eq!(
        clips_of(cx, &view, 0),
        vec![(4 * BAR, 5 * BAR), (6 * BAR, 7 * BAR)]
    );
}

/// 끄는 중 키 undo로 문서가 바뀌면 조작이 취소되고, 떼어도 편집하지 않는다(결정 5절 12).
#[gpui_kit::test]
fn undo_during_drag_cancels_and_release_does_nothing(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "undo-mid", Preset::Default);
    // 먼저 D를 한 마디 옮겨 undo할 것을 만든다
    drag(
        cx,
        h,
        &view,
        (2.0, 4 * BAR + BAR / 2),
        (2.0, 5 * BAR + BAR / 2),
        none(),
    );
    assert_eq!(clips_of(cx, &view, 2), vec![(5 * BAR, 6 * BAR)]);
    let a = at(cx, h, &view, 0.0, BAR / 2);
    let b = at(cx, h, &view, 0.0, BAR / 2 + 4 * BAR);
    down(cx, h, a, none());
    drag_to(cx, h, b, none());
    assert_eq!(ghosts(cx, &view), vec![(0, 4 * BAR, 5 * BAR, false)]);
    press(cx, h, "cmd-z");
    assert_eq!(clips_of(cx, &view, 2), vec![(4 * BAR, 5 * BAR)]);
    assert_eq!(ghosts(cx, &view), vec![]);
    let undo = undo_len(cx, &view);
    up(cx, h, b, none());
    assert_eq!(clips_of(cx, &view, 0), vec![(0, BAR), (2 * BAR, 3 * BAR)]);
    assert_eq!(undo_len(cx, &view), undo);
}

/// 놓는 순간에만 `Alt`를 쥐어도 복제다(결정 5절 9 「놓는 순간 `Alt`가 눌려 있으면」).
#[gpui_kit::test]
fn alt_only_at_release_copies(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "alt-up", Preset::Default);
    let a = at(cx, h, &view, 0.0, BAR / 2);
    let b = at(cx, h, &view, 0.0, BAR / 2 + 4 * BAR);
    down(cx, h, a, none());
    drag_to(cx, h, b, none());
    up(cx, h, b, alt());
    assert_eq!(
        clips_of(cx, &view, 0),
        vec![(0, BAR), (2 * BAR, 3 * BAR), (4 * BAR, 5 * BAR)]
    );
}

/// 고스트는 놓은 결과와 같다: 여러 트랙 이동에서 밀려나는 클립까지 모든 고스트가 결과 배치에 있다(MS-1).
#[gpui_kit::test]
fn ghost_matches_result_for_multi_track_push(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "ghost-eq", Preset::Default);
    let a = at(cx, h, &view, 0.0, BAR / 2);
    let c = at(cx, h, &view, 1.0, BAR + BAR / 2);
    click(cx, h, a, none());
    click(cx, h, c, cmd());
    let from = at(cx, h, &view, 0.0, BAR / 2);
    let to = at(cx, h, &view, 1.0, BAR / 2 + 4 * BAR);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    let g = ghosts(cx, &view);
    up(cx, h, to, none());
    let mut result = Vec::new();
    for row in 0..3 {
        for (s, e) in clips_of(cx, &view, row) {
            result.push((row, s, e, false));
        }
    }
    for ghost in &g {
        assert!(
            result.contains(ghost),
            "고스트 {ghost:?}가 결과 {result:?}에 없다"
        );
    }
}

/// 다른 트랙으로 끈 뒤 undo: 클립은 돌아오고, 옮긴 자리(트랙, id)를 가리키던 선택은 비워진다(낡은 선택이 남지 않는다).
#[gpui_kit::test]
fn obs_undo_after_cross_track_drag_clears_selection(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "undo-sel", Preset::Default);
    drag(cx, h, &view, (0.0, BAR / 2), (2.0, BAR / 2), none());
    assert_eq!(selected(cx, &view), vec![(2, 0)]);
    press(cx, h, "cmd-z");
    assert_eq!(clips_of(cx, &view, 0), vec![(0, BAR), (2 * BAR, 3 * BAR)]);
    // undo 뒤 선택: 지금 동작을 기록한다
    let sel = selected(cx, &view);
    let raw = cx.read(|cx| view.read(cx).arrangement().selection().iter().count());
    assert_eq!((sel, raw), (vec![], 0), "undo 뒤 선택");
}

/// `Alt` 복제 뒤 커서·현재 트랙은 그대로다(본체 이동과 달리 따라가지 않는다).
#[gpui_kit::test]
fn obs_alt_copy_to_other_track_keeps_cursor_and_current_track(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "copy-cursor", Preset::Default);
    drag(
        cx,
        h,
        &view,
        (0.0, BAR / 2),
        (1.0, BAR / 2 + 4 * BAR),
        alt(),
    );
    assert_eq!(
        clips_of(cx, &view, 1),
        vec![(BAR, 2 * BAR + 2 * QUARTER), (4 * BAR, 5 * BAR)]
    );
    assert_eq!(selected(cx, &view), vec![(1, 1)]);
    assert_eq!(current_index(cx, &view), Some(0));
    assert_eq!(cursor_tick(cx, &view), BAR / 2);
}

/// 대상 가운데 하나가 틱 0에서 시작하면 왼쪽 끝을 앞으로 끌어도 아무 대상도 늘지 않는다(결정 5절 5의 자르기).
#[gpui_kit::test]
fn obs_left_trim_blocked_by_target_at_zero(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "ltrim0", Preset::Default);
    let a = at(cx, h, &view, 0.0, BAR / 2);
    let c = at(cx, h, &view, 1.0, BAR + BAR / 2);
    click(cx, h, a, none());
    click(cx, h, c, cmd());
    let undo = undo_len(cx, &view);
    drag(cx, h, &view, (1.0, BAR + EDGE), (1.0, EDGE), none());
    assert_eq!(clips_of(cx, &view, 1), vec![(BAR, 2 * BAR + 2 * QUARTER)]);
    assert_eq!(undo_len(cx, &view), undo);
}

/// 마지막 끌기 자리와 다른 자리에서 떼면 뗀 자리로 계산한다(고스트는 끌기 자리의 것이었다).
#[gpui_kit::test]
fn obs_release_elsewhere_applies_release_point(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "release-else", Preset::Default);
    let a = at(cx, h, &view, 0.0, BAR / 2);
    let b = at(cx, h, &view, 0.0, BAR / 2 + 4 * BAR);
    let c = at(cx, h, &view, 0.0, BAR / 2 + 5 * BAR);
    down(cx, h, a, none());
    drag_to(cx, h, b, none());
    assert_eq!(ghosts(cx, &view), vec![(0, 4 * BAR, 5 * BAR, false)]);
    up(cx, h, c, none());
    assert_eq!(
        clips_of(cx, &view, 0),
        vec![(2 * BAR, 3 * BAR), (5 * BAR, 6 * BAR)]
    );
}
