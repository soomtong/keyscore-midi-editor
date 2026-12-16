//! S4-T4b 배치 뷰 클립 드래그 이동·조절(REQ 7.4 「배치 뷰 (클립)」 열, MS-1 고스트, MS-2, MS-3, MS-6). 헤드리스 창에
//! 마우스 사건을 보낸다. 규칙은 `docs/decisions/2026-12-15-s4-t4-clip-mouse.md` 5절, 시험 목록은
//! `docs/reports/s4-t4b/plan.md`. MIDI는 쓰지 않는다.
#![allow(
    clippy::float_cmp,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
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
    let dir = std::env::temp_dir().join(format!("ks-arr-drag-{}-{name}", std::process::id()));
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

#[gpui_kit::test]
fn drag_body_moves_selection_by_bars(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "body", Preset::Default);
    let undo = undo_len(cx, &view);
    let a = at(cx, h, &view, 0.0, BAR / 2);
    // 4마디 + 300틱 → 가장 가까운 마디선(4마디)
    let b = at(cx, h, &view, 0.0, BAR / 2 + 4 * BAR + 300);
    down(cx, h, a, none());
    drag_to(cx, h, b, none());
    assert_eq!(ghosts(cx, &view), vec![(0, 4 * BAR, 5 * BAR, false)]);
    // 원래 클립은 그대로다(고스트만)
    assert_eq!(clips_of(cx, &view, 0), vec![(0, BAR), (2 * BAR, 3 * BAR)]);
    up(cx, h, b, none());
    assert_eq!(
        clips_of(cx, &view, 0),
        vec![(2 * BAR, 3 * BAR), (4 * BAR, 5 * BAR)]
    );
    assert_eq!(undo_len(cx, &view), undo + 1);
    assert_eq!(ghosts(cx, &view), vec![]);
    // 선택은 옮긴 클립, 커서는 같은 차이로 따라간다
    assert_eq!(selected(cx, &view), vec![(0, 1)]);
    assert_eq!(cursor_tick(cx, &view), BAR / 2 + 4 * BAR);
    // undo 한 번에 돌아온다
    press(cx, h, "cmd-z");
    assert_eq!(clips_of(cx, &view, 0), vec![(0, BAR), (2 * BAR, 3 * BAR)]);
}

#[gpui_kit::test]
fn small_drag_snaps_back_and_does_not_edit(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "small", Preset::Default);
    let undo = undo_len(cx, &view);
    drag(cx, h, &view, (0.0, BAR / 2), (0.0, BAR / 2 + 300), none());
    assert_eq!(clips_of(cx, &view, 0), vec![(0, BAR), (2 * BAR, 3 * BAR)]);
    assert_eq!(undo_len(cx, &view), undo);
    // 끌었으니 선택은 그대로 A
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
}

#[gpui_kit::test]
fn drag_body_to_other_track_follows_and_warns(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "track", Preset::Default);
    drag(cx, h, &view, (0.0, BAR / 2), (2.0, BAR / 2), none());
    assert_eq!(clips_of(cx, &view, 0), vec![(2 * BAR, 3 * BAR)]);
    assert_eq!(clips_of(cx, &view, 2), vec![(0, BAR), (4 * BAR, 5 * BAR)]);
    assert_eq!(selected(cx, &view), vec![(2, 0)]);
    assert_eq!(current_index(cx, &view), Some(2));
    assert_eq!(cursor_tick(cx, &view), BAR / 2);
    let message = last_message(cx, &view);
    assert!(message.contains("채널 1 → 3"), "{message}");
}

#[gpui_kit::test]
fn drag_body_pushes_later_clips(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "push", Preset::Default);
    let a = at(cx, h, &view, 0.0, BAR / 2);
    let b = at(cx, h, &view, 0.0, BAR / 2 + 2 * BAR);
    down(cx, h, a, none());
    drag_to(cx, h, b, none());
    // 고스트: 옮긴 A와 밀려나는 B
    assert_eq!(
        ghosts(cx, &view),
        vec![(0, 2 * BAR, 3 * BAR, false), (0, 3 * BAR, 4 * BAR, false)]
    );
    up(cx, h, b, none());
    assert_eq!(
        clips_of(cx, &view, 0),
        vec![(2 * BAR, 3 * BAR), (3 * BAR, 4 * BAR)]
    );
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
}

#[gpui_kit::test]
fn drag_clamps_at_song_start_and_last_track(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "clamp", Preset::Default);
    // C[1, 2.5)를 두 마디 앞으로: 0에서 멈춘다
    drag(cx, h, &view, (1.0, BAR + BAR / 2), (1.0, 0), none());
    assert_eq!(clips_of(cx, &view, 1), vec![(0, BAR + 2 * QUARTER)]);
    // A를 트랙 아래 빈 자리까지: 마지막 트랙에서 멈춘다
    drag(cx, h, &view, (0.0, BAR / 2), (3.5, BAR / 2), none());
    assert_eq!(clips_of(cx, &view, 2), vec![(0, BAR), (4 * BAR, 5 * BAR)]);
}

#[gpui_kit::test]
fn cmd_drag_disables_snap(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "nosnap", Preset::Default);
    drag(cx, h, &view, (0.0, BAR / 2), (0.0, BAR / 2 + 300), cmd());
    assert_eq!(
        clips_of(cx, &view, 0),
        vec![(300, BAR + 300), (2 * BAR, 3 * BAR)]
    );
}

#[gpui_kit::test]
fn shift_drag_locks_axis(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "axis", Preset::Default);
    // 가로가 크면 시간만
    drag(
        cx,
        h,
        &view,
        (0.0, BAR / 2),
        (1.0, BAR / 2 + 4 * BAR),
        shift(),
    );
    assert_eq!(
        clips_of(cx, &view, 0),
        vec![(2 * BAR, 3 * BAR), (4 * BAR, 5 * BAR)]
    );
    // 세로가 크면 트랙만: C[1, 2.5)를 T2로
    drag(
        cx,
        h,
        &view,
        (1.0, BAR + BAR / 2),
        (2.0, BAR + BAR / 2 + 200),
        shift(),
    );
    assert_eq!(clips_of(cx, &view, 1), vec![]);
    assert_eq!(
        clips_of(cx, &view, 2),
        vec![(BAR, 2 * BAR + 2 * QUARTER), (4 * BAR, 5 * BAR)]
    );
}

// ---------- 끝 조절 ----------

#[gpui_kit::test]
fn drag_right_edge_trims_all_by_same_amount(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "end", Preset::Default);
    let a = at(cx, h, &view, 0.0, BAR / 2);
    let c = at(cx, h, &view, 1.0, BAR + BAR / 2);
    down(cx, h, a, none());
    up(cx, h, a, none());
    down(cx, h, c, cmd());
    up(cx, h, c, cmd());
    assert_eq!(selected(cx, &view), vec![(0, 0), (1, 0)]);
    let undo = undo_len(cx, &view);
    // A의 오른쪽 끝을 한 마디 뒤로: A·C 모두 끝 +1마디
    drag(
        cx,
        h,
        &view,
        (0.0, BAR - EDGE),
        (0.0, 2 * BAR - EDGE),
        none(),
    );
    assert_eq!(
        clips_of(cx, &view, 0),
        vec![(0, 2 * BAR), (2 * BAR, 3 * BAR)]
    );
    assert_eq!(clips_of(cx, &view, 1), vec![(BAR, 3 * BAR + 2 * QUARTER)]);
    assert_eq!(undo_len(cx, &view), undo + 1);
    assert_eq!(selected(cx, &view), vec![(0, 0), (1, 0)]);
}

#[gpui_kit::test]
fn drag_left_edge_trims_start(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "start", Preset::Default);
    drag(cx, h, &view, (1.0, BAR + EDGE), (1.0, EDGE), none());
    assert_eq!(clips_of(cx, &view, 1), vec![(0, 2 * BAR + 2 * QUARTER)]);
    assert_eq!(selected(cx, &view), vec![(1, 0)]);
}

#[gpui_kit::test]
fn blocked_trim_shows_blocked_ghost_and_says_why(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "blocked", Preset::Default);
    let undo = undo_len(cx, &view);
    let a = at(cx, h, &view, 0.0, BAR - EDGE);
    let b = at(cx, h, &view, 0.0, 3 * BAR - EDGE);
    down(cx, h, a, none());
    drag_to(cx, h, b, none());
    assert_eq!(ghosts(cx, &view), vec![(0, 0, 3 * BAR, true)]);
    up(cx, h, b, none());
    assert_eq!(clips_of(cx, &view, 0), vec![(0, BAR), (2 * BAR, 3 * BAR)]);
    assert_eq!(undo_len(cx, &view), undo);
    let message = last_message(cx, &view);
    assert!(message.starts_with("길이 조절"), "{message}");
}

// ---------- 복제·수식키·취소 ----------

#[gpui_kit::test]
fn alt_drag_copies(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "copy", Preset::Default);
    let undo = undo_len(cx, &view);
    drag(
        cx,
        h,
        &view,
        (0.0, BAR / 2),
        (0.0, BAR / 2 + 4 * BAR),
        alt(),
    );
    assert_eq!(
        clips_of(cx, &view, 0),
        vec![(0, BAR), (2 * BAR, 3 * BAR), (4 * BAR, 5 * BAR)]
    );
    assert_eq!(undo_len(cx, &view), undo + 1);
    assert_eq!(selected(cx, &view), vec![(0, 2)]);
}

#[gpui_kit::test]
fn modifier_change_during_drag_recomputes_ghost(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "mods", Preset::Default);
    let a = at(cx, h, &view, 0.0, BAR / 2);
    let b = at(cx, h, &view, 0.0, BAR);
    down(cx, h, a, none());
    // 스냅 없이 반 마디: 옮기기면 [½, 1½)
    drag_to(cx, h, b, cmd());
    assert_eq!(ghosts(cx, &view), vec![(0, BAR / 2, BAR + BAR / 2, false)]);
    // 움직이지 않고 `Alt`만 더하면 복제: 원래 A 한가운데라 A 끝(1마디)으로
    let both = Modifiers {
        platform: true,
        alt: true,
        ..Modifiers::default()
    };
    modifiers_changed(cx, h, both);
    assert_eq!(ghosts(cx, &view), vec![(0, BAR, 2 * BAR, false)]);
    up(cx, h, b, both);
    assert_eq!(
        clips_of(cx, &view, 0),
        vec![(0, BAR), (BAR, 2 * BAR), (2 * BAR, 3 * BAR)]
    );
}

#[gpui_kit::test]
fn escape_during_drag_cancels(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "esc", Preset::Default);
    let undo = undo_len(cx, &view);
    let a = at(cx, h, &view, 0.0, BAR / 2);
    let b = at(cx, h, &view, 0.0, BAR / 2 + 2 * BAR);
    down(cx, h, a, none());
    drag_to(cx, h, b, none());
    assert_eq!(ghosts(cx, &view).len(), 2);
    press(cx, h, "escape");
    assert_eq!(ghosts(cx, &view), vec![]);
    up(cx, h, b, none());
    assert_eq!(clips_of(cx, &view, 0), vec![(0, BAR), (2 * BAR, 3 * BAR)]);
    assert_eq!(undo_len(cx, &view), undo);
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
}

#[gpui_kit::test]
fn drag_after_cmd_toggle_out_does_nothing(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "toggled", Preset::Default);
    let undo = undo_len(cx, &view);
    let a = at(cx, h, &view, 0.0, BAR / 2);
    let b = at(cx, h, &view, 0.0, BAR / 2 + 4 * BAR);
    click(cx, h, a, none());
    down(cx, h, a, cmd());
    assert_eq!(selected(cx, &view), vec![]);
    drag_to(cx, h, b, none());
    assert_eq!(ghosts(cx, &view), vec![]);
    up(cx, h, b, none());
    assert_eq!(clips_of(cx, &view, 0), vec![(0, BAR), (2 * BAR, 3 * BAR)]);
    assert_eq!(undo_len(cx, &view), undo);
}

#[gpui_kit::test]
fn multi_selection_moves_together_across_tracks(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "multi", Preset::Default);
    let a = at(cx, h, &view, 0.0, BAR / 2);
    let c = at(cx, h, &view, 1.0, BAR + BAR / 2);
    click(cx, h, a, none());
    click(cx, h, c, cmd());
    // A를 잡고 한 트랙 아래·네 마디 뒤로: A → T1 4마디, C → T2 5마디. 기준 자리(4마디) 뒤의 D는 C 끝까지 밀린다
    // (붙여넣기 밀기 규칙, 결정 5절 7)
    drag(
        cx,
        h,
        &view,
        (0.0, BAR / 2),
        (1.0, BAR / 2 + 4 * BAR),
        none(),
    );
    assert_eq!(clips_of(cx, &view, 0), vec![(2 * BAR, 3 * BAR)]);
    assert_eq!(clips_of(cx, &view, 1), vec![(4 * BAR, 5 * BAR)]);
    assert_eq!(
        clips_of(cx, &view, 2),
        vec![
            (5 * BAR, 6 * BAR + 2 * QUARTER),
            (6 * BAR + 2 * QUARTER, 7 * BAR + 2 * QUARTER)
        ]
    );
    assert_eq!(selected(cx, &view), vec![(1, 0), (2, 0)]);
    assert_eq!(current_index(cx, &view), Some(1));
}
