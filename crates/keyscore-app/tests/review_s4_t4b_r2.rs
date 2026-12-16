//! S4-T4b 적대적 리뷰 2회차(app). 1회차 지적 1 수정(칸 누름이 비주얼을 끝내되 선택을 남김)이 다른 누름·키 상태를
//! 깨뜨리지 않는지 본다. 도우미는 `review_s4_t4b.rs`에서 복사했다. `obs_`는 지금 동작을 고정하는 관찰 시험이다.
//! MIDI는 쓰지 않는다.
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
    let dir = std::env::temp_dir().join(format!("ks-rev2-s4t4b-{}-{name}", std::process::id()));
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

fn visual_on(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> bool {
    cx.read(|cx| view.read(cx).arrangement_visual().is_some())
}

fn mode_has_selection(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> bool {
    cx.read(|cx| view.read(cx).mode_state().has_selection())
}

/// 선택된 클립의 (행, 시작, 끝). 행·시작 순.
fn selected_spans(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Vec<(usize, u64, u64)> {
    cx.read(|cx| {
        let this = view.read(cx);
        let p = this.document().read(cx).project();
        let sel = this.arrangement().selection();
        let mut out = Vec::new();
        for (row, t) in p.tracks().iter().enumerate() {
            for (cid, c) in t.clips() {
                if sel.contains(t.id(), cid) {
                    out.push((row, c.start().get(), c.end()));
                }
            }
        }
        out
    })
}

fn all_clips(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Vec<Vec<(u64, u64)>> {
    (0..3).map(|r| clips_of(cx, view, r)).collect()
}

// ---------- 비주얼 + 누름 ----------

/// 비주얼로 A·B를 고른 뒤 A를 끌지 않고 클릭: 비주얼은 끝나고 선택은 A로 접힌다(보통 클릭과 같다). 모드는 선택 중.
#[gpui_kit::test]
fn visual_click_selected_clip_collapses_and_mode_stays_selected(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "v-click", Preset::Vim);
    press(cx, h, "v l l");
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, 1)]);
    let a = at(cx, h, &view, 0.0, BAR / 2);
    click(cx, h, a, none());
    assert!(!visual_on(cx, &view));
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    assert!(mode_has_selection(cx, &view));
}

/// 비주얼 중 빈 칸 클릭: 뗄 때 선택이 비고 모드 FSM도 선택 없음으로 돌아간다(결정 2절 3, 3절 2).
#[gpui_kit::test]
fn visual_click_empty_cell_clears_selection_and_mode(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "v-empty", Preset::Vim);
    press(cx, h, "v l l");
    let empty = at(cx, h, &view, 1.0, 4 * BAR + QUARTER);
    down(cx, h, empty, none());
    assert!(!visual_on(cx, &view), "누름이 비주얼을 끝낸다");
    up(cx, h, empty, none());
    assert_eq!(selected(cx, &view), vec![]);
    assert!(!mode_has_selection(cx, &view));
}

/// 비주얼 중 트랙 아래 빈 자리 클릭도 같다.
#[gpui_kit::test]
fn visual_click_below_tracks_clears_selection(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "v-below", Preset::Vim);
    press(cx, h, "v l l");
    let below = at(cx, h, &view, 4.0, BAR);
    click(cx, h, below, none());
    assert!(!visual_on(cx, &view));
    assert_eq!(selected(cx, &view), vec![]);
    assert!(!mode_has_selection(cx, &view));
}

/// 비주얼 중 `Cmd+클릭`으로 고른 클립을 빼면 나머지는 남는다(선택이 남으므로 넣기·빼기가 비주얼 선택에 작용).
#[gpui_kit::test]
fn obs_visual_cmd_click_selected_clip_removes_only_it(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "v-cmd", Preset::Vim);
    press(cx, h, "v l l");
    let b = at(cx, h, &view, 0.0, 2 * BAR + BAR / 2);
    click(cx, h, b, cmd());
    assert!(!visual_on(cx, &view));
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    assert!(mode_has_selection(cx, &view));
}

/// 비주얼 중 `Shift+클릭`: 비주얼 선택을 기준으로 같은 트랙을 넓힌다.
#[gpui_kit::test]
fn obs_visual_shift_click_extends_from_visual_selection(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "v-shift", Preset::Vim);
    press(cx, h, "v");
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    let b = at(cx, h, &view, 0.0, 2 * BAR + BAR / 2);
    click(cx, h, b, shift());
    assert!(!visual_on(cx, &view));
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, 1)]);
}

/// 비주얼 중 러버밴드는 선택을 바꾸고, 밴드 중 `Esc`는 누르기 전(비주얼이 고른) 선택으로 돌린다. 비주얼은 끝난 채다.
#[gpui_kit::test]
fn obs_visual_band_then_escape_restores_visual_selection(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "v-band", Preset::Vim);
    press(cx, h, "v l l");
    let from = at(cx, h, &view, 1.0, 3 * BAR + QUARTER);
    let to = at(cx, h, &view, 2.0, 4 * BAR + QUARTER);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    assert_eq!(selected(cx, &view), vec![(2, 0)], "밴드가 D를 고른다");
    press(cx, h, "escape");
    up(cx, h, to, none());
    assert!(!visual_on(cx, &view));
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, 1)]);
    assert!(mode_has_selection(cx, &view));
}

/// 비주얼 중 러버밴드를 끝까지: 밴드 선택만 남는다(`Cmd` 없음).
#[gpui_kit::test]
fn visual_band_release_replaces_selection(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "v-band2", Preset::Vim);
    press(cx, h, "v l l");
    let from = at(cx, h, &view, 1.0, 3 * BAR + QUARTER);
    let to = at(cx, h, &view, 2.0, 4 * BAR + QUARTER);
    down(cx, h, from, none());
    drag_to(cx, h, to, none());
    up(cx, h, to, none());
    assert_eq!(selected(cx, &view), vec![(2, 0)]);
}

/// `V`(줄 비주얼)로 두 트랙을 고른 뒤 끌기: 고른 클립 전부가 같은 양만큼 옮겨진다.
#[gpui_kit::test]
fn visual_line_drag_moves_all_selected_tracks(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "v-line", Preset::Vim);
    press(cx, h, "shift-v j");
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, 1), (1, 0)]);
    drag(
        cx,
        h,
        &view,
        (0.0, BAR / 2),
        (0.0, BAR / 2 + 4 * BAR),
        none(),
    );
    assert_eq!(
        all_clips(cx, &view),
        vec![
            vec![(4 * BAR, 5 * BAR), (6 * BAR, 7 * BAR)],
            vec![(5 * BAR, 6 * BAR + 2 * QUARTER)],
            vec![(4 * BAR, 5 * BAR)],
        ]
    );
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, 1), (1, 0)]);
    assert!(!visual_on(cx, &view));
}

/// `Ctrl+v`(블록 비주얼)로 고른 뒤 끌기: 고른 것 전부가 옮겨지고 선택은 옮긴 클립이다.
#[gpui_kit::test]
fn visual_block_drag_moves_whole_selection(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "v-block", Preset::Vim);
    press(cx, h, "ctrl-v l j");
    let before = selected_spans(cx, &view);
    assert!(before.len() >= 2, "블록이 둘 이상 고른다: {before:?}");
    let grab = before[0];
    let from = (grab.0 as f32, grab.1 + QUARTER);
    drag(cx, h, &view, from, (from.0, from.1 + 4 * BAR), none());
    let want: Vec<_> = before
        .iter()
        .map(|&(r, s, e)| (r, s + 4 * BAR, e + 4 * BAR))
        .collect();
    assert_eq!(selected_spans(cx, &view), want);
}

/// 비주얼 선택 밖의 클립을 끌면 그 클립만 옮겨진다.
#[gpui_kit::test]
fn visual_then_drag_unselected_clip_moves_only_it(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "v-other", Preset::Vim);
    press(cx, h, "v l l");
    drag(
        cx,
        h,
        &view,
        (1.0, BAR + QUARTER),
        (1.0, BAR + QUARTER + 4 * BAR),
        none(),
    );
    assert_eq!(
        all_clips(cx, &view),
        vec![
            vec![(0, BAR), (2 * BAR, 3 * BAR)],
            vec![(5 * BAR, 6 * BAR + 2 * QUARTER)],
            vec![(4 * BAR, 5 * BAR)],
        ]
    );
    assert_eq!(selected(cx, &view), vec![(1, 0)]);
}

/// 비주얼 선택을 끄는 중 `Esc`: 편집 없음, undo 그대로, 선택은 비주얼이 고른 그대로(비주얼은 끝남).
#[gpui_kit::test]
fn visual_drag_escape_keeps_selection_without_edit(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "v-esc", Preset::Vim);
    press(cx, h, "v l l");
    let undo = undo_len(cx, &view);
    let a = at(cx, h, &view, 0.0, BAR / 2);
    let b = at(cx, h, &view, 0.0, BAR / 2 + 4 * BAR);
    down(cx, h, a, none());
    drag_to(cx, h, b, none());
    assert!(ghosts(cx, &view).iter().any(|g| g.1 == 4 * BAR));
    press(cx, h, "escape");
    up(cx, h, b, none());
    assert_eq!(clips_of(cx, &view, 0), vec![(0, BAR), (2 * BAR, 3 * BAR)]);
    assert_eq!(undo_len(cx, &view), undo);
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, 1)]);
    assert!(!visual_on(cx, &view));
    assert!(mode_has_selection(cx, &view));
}

/// 빈 칸에서 시작한 비주얼(선택 없음, 비주얼만): 클립을 누르면 그 클립만 고르고 비주얼은 끝난다.
#[gpui_kit::test]
fn visual_from_empty_cell_then_click_clip_selects_only_it(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "v-emptystart", Preset::Vim);
    press(cx, h, "l v");
    assert!(visual_on(cx, &view));
    assert_eq!(selected(cx, &view), vec![]);
    assert!(mode_has_selection(cx, &view));
    let c = at(cx, h, &view, 1.0, BAR + QUARTER);
    click(cx, h, c, none());
    assert!(!visual_on(cx, &view));
    assert_eq!(selected(cx, &view), vec![(1, 0)]);
    assert!(mode_has_selection(cx, &view));
}

/// 빈 칸에서 시작한 비주얼 중 빈 곳 클릭: 선택 없음, 모드도 선택 없음.
#[gpui_kit::test]
fn visual_from_empty_cell_then_click_empty_clears_mode(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "v-emptyempty", Preset::Vim);
    press(cx, h, "l v");
    let empty = at(cx, h, &view, 2.0, BAR + QUARTER);
    down(cx, h, empty, none());
    // 누름만으로 비주얼이 끝났고 고른 것이 없으니 모드도 선택 없음이어야 한다
    assert!(!visual_on(cx, &view));
    assert!(!mode_has_selection(cx, &view));
    up(cx, h, empty, none());
    assert!(!mode_has_selection(cx, &view));
}

/// 비주얼 선택을 끈 뒤 `v`: 새 비주얼은 커서(잡은 클립을 따라간 자리)에서 시작하고 옛 기준 칸은 돌아오지 않는다.
#[gpui_kit::test]
fn visual_drag_then_v_starts_fresh_visual_at_cursor(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "v-again", Preset::Vim);
    press(cx, h, "v l l");
    drag(
        cx,
        h,
        &view,
        (0.0, BAR / 2),
        (0.0, BAR / 2 + 4 * BAR),
        none(),
    );
    assert_eq!(cursor_tick(cx, &view), 4 * BAR + BAR / 2);
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, 1)]);
    press(cx, h, "v");
    assert!(visual_on(cx, &view));
    assert_eq!(selected_spans(cx, &view), vec![(0, 4 * BAR, 5 * BAR)]);
}

/// 비주얼 중 고른 클립 더블클릭: 첫 누름이 비주얼을 끝내고 두 번째 누름이 클립을 연다.
#[gpui_kit::test]
fn visual_double_click_opens_clip(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "v-dbl", Preset::Vim);
    press(cx, h, "v l l");
    let a = at(cx, h, &view, 0.0, BAR / 2);
    down_n(cx, h, a, none(), 1);
    up_n(cx, h, a, none(), 1);
    down_n(cx, h, a, none(), 2);
    up_n(cx, h, a, none(), 2);
    assert_eq!(view_of(cx, &view), View::PianoRoll);
}

// ---------- 오퍼레이터 대기 + 누름 ----------

/// `d` 대기 중 클립을 끌기: 대기는 끝나고 끌기는 옮기기만 한다. 다음 이동 키가 범위가 되어 지우지 않는다.
#[gpui_kit::test]
fn operator_pending_then_drag_moves_without_deleting(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "op-drag", Preset::Vim);
    press(cx, h, "d");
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
        vec![(2 * BAR, 3 * BAR), (4 * BAR, 5 * BAR)]
    );
    press(cx, h, "l");
    assert_eq!(
        clips_of(cx, &view, 0),
        vec![(2 * BAR, 3 * BAR), (4 * BAR, 5 * BAR)]
    );
    assert_eq!(clips_of(cx, &view, 1).len(), 1);
}

/// 비주얼 중 누른 클립을 끈 뒤 `u`: 한 번에 되돌아가고 선택은 낡은 자리를 가리키지 않는다.
#[gpui_kit::test]
fn visual_drag_then_undo_restores_in_one_step(cx: &mut TestAppContext) {
    let (h, view) = setup(cx, "v-undo", Preset::Vim);
    press(cx, h, "v l l");
    let undo = undo_len(cx, &view);
    drag(
        cx,
        h,
        &view,
        (0.0, BAR / 2),
        (0.0, BAR / 2 + 4 * BAR),
        none(),
    );
    assert_eq!(undo_len(cx, &view), undo + 1);
    press(cx, h, "u");
    assert_eq!(clips_of(cx, &view, 0), vec![(0, BAR), (2 * BAR, 3 * BAR)]);
    for (r, s, e) in selected_spans(cx, &view) {
        assert!(clips_of(cx, &view, r).contains(&(s, e)));
    }
}
