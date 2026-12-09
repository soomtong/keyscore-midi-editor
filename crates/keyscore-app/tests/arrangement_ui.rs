//! S4-T1a 배치 뷰 Element를 헤드리스 창에서(REQ 5.10, 5.11, 7.4 MS-5·MS-7, A13). 규칙은
//! `docs/decisions/2026-12-09-s4-t1-arrangement-view.md`, 시험 목록은 `docs/reports/s4-t1a/plan.md`.
//! 재생 헤드만 같은 프로세스의 CoreMIDI 엔진을 쓴다.
#![allow(
    clippy::float_cmp,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation
)]

use std::path::PathBuf;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    Action, AnyWindowHandle, AppContext as _, Entity, Modifiers, MouseButton, MouseDownEvent,
    MouseUpEvent, PinchEvent, Pixels, Point, ScrollDelta, ScrollWheelEvent, TestAppContext,
    TouchPhase, VisualTestContext, point, px,
};
use keyscore_app::actions::{transport, view as view_actions};
use keyscore_app::arrangement::{DEFAULT_PX_PER_TICK, Viewport};
use keyscore_app::engine::{self, EngineOptions};
use keyscore_app::mode::{Mode, View};
use keyscore_app::pianoroll::ZOOM_FACTOR;
use keyscore_app::window::ProjectWindow;
use keyscore_app::{init, open_project_window};
use keyscore_core::{
    Channel, Clip, Note, Pitch, Project, Tick, Track, TrackColor, TrackId, Velocity,
};

const QUARTER: u64 = 960;
const BAR: u64 = QUARTER * 4;

fn start(cx: &mut TestAppContext, name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ks-arr-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| init(cx, dir.join("settings.json")));
    dir
}

fn render(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .unwrap();
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    cx.run_until_parked();
    render(cx, handle);
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, action: impl Action) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_action(Box::new(action), cx);
    })
    .unwrap();
    cx.run_until_parked();
    render(cx, handle);
}

fn note(start: u64, lyric: &str) -> Note {
    Note::new(
        Tick::new(start),
        480,
        Pitch::new(60).unwrap(),
        Velocity::from_midi1(100).unwrap(),
    )
    .unwrap()
    .with_lyric(lyric)
}

/// T0: A [0, 2마디) 「Verse」 가사 반·짝, B [3, 4마디). T1: C [1, 2마디) 「Chorus」. T2: 클립 없음.
fn project() -> Project {
    let mut t0 = Track::new("T0", Channel::new(1).unwrap(), TrackColor::new(0).unwrap());
    let mut a = Clip::new(Tick::ZERO, 2 * BAR).unwrap();
    a.set_name("Verse");
    a.insert_note(note(0, "반")).unwrap();
    a.insert_note(note(QUARTER, "짝")).unwrap();
    t0.insert_clip(a).unwrap();
    t0.insert_clip(Clip::new(Tick::new(3 * BAR), BAR).unwrap())
        .unwrap();
    let mut t1 = Track::new("T1", Channel::new(2).unwrap(), TrackColor::new(1).unwrap());
    let mut c = Clip::new(Tick::new(BAR), BAR).unwrap();
    c.set_name("Chorus");
    t1.insert_clip(c).unwrap();
    let t2 = Track::new("T2", Channel::new(3).unwrap(), TrackColor::new(2).unwrap());
    let mut p = Project::new();
    p.push_track(t0).unwrap();
    p.push_track(t1).unwrap();
    p.push_track(t2).unwrap();
    p
}

fn setup(cx: &mut TestAppContext, name: &str) -> (AnyWindowHandle, Entity<ProjectWindow>) {
    start(cx, name);
    let (handle, view) = cx.update(|cx| open_project_window(project(), cx)).unwrap();
    cx.update_window(handle, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    render(cx, handle);
    assert_eq!(view_of(cx, &view), View::Arrangement);
    (handle, view)
}

fn view_of(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> View {
    cx.read(|cx| view.read(cx).mode_state().view())
}

fn track_ids(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Vec<TrackId> {
    cx.read(|cx| {
        view.read(cx)
            .document()
            .read(cx)
            .project()
            .tracks()
            .iter()
            .map(Track::id)
            .collect()
    })
}

/// 배치 뷰 커서(줄, 틱).
fn cursor(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> (usize, u64) {
    let (row, tick) = cx
        .read(|cx| view.read(cx).arrangement_cursor(cx))
        .expect("커서");
    (row, tick.get())
}

fn arr_viewport(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Viewport {
    cx.read(|cx| view.read(cx).arrangement().viewport())
}

fn main_view_origin(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Point<Pixels> {
    cx.update_window(handle, |_, window, _| {
        window.find("main-view").bounds().origin
    })
    .unwrap()
}

fn label(cx: &mut TestAppContext, handle: AnyWindowHandle, id: &'static str) -> String {
    cx.update_window(handle, |_, window, _| {
        window.find(id).label().unwrap_or_default().to_owned()
    })
    .unwrap()
}

fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, at: Point<Pixels>) {
    let mut vcx = VisualTestContext::from_window(handle, cx);
    vcx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: at,
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    });
    vcx.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position: at,
        modifiers: Modifiers::default(),
        click_count: 1,
    });
    cx.run_until_parked();
    render(cx, handle);
}

fn wheel(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    at: Point<Pixels>,
    dx: f32,
    dy: f32,
    modifiers: Modifiers,
) {
    VisualTestContext::from_window(handle, cx).simulate_event(ScrollWheelEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(dx), px(dy))),
        modifiers,
        touch_phase: TouchPhase::Moved,
    });
    cx.run_until_parked();
    render(cx, handle);
}

// ---------- 14. v / Enter / Esc 전이(게이트) ----------

#[gpui_kit::test]
fn arrangement_v_enter_esc_transitions(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "transitions");
    assert_eq!(label(cx, handle, "main-view"), "배치 뷰");
    press(cx, handle, "v");
    assert_eq!(view_of(cx, &view), View::PianoRoll);
    assert_eq!(label(cx, handle, "main-view"), "피아노롤");
    press(cx, handle, "v");
    assert_eq!(view_of(cx, &view), View::Arrangement);
    // 클립 B(3마디) 위로 옮겨 Enter: 피아노롤, 커서는 그 클립 안 그대로
    press(cx, handle, "l l");
    assert_eq!(cursor(cx, &view), (0, 3 * BAR));
    press(cx, handle, "enter");
    assert_eq!(view_of(cx, &view), View::PianoRoll);
    assert_eq!(
        cx.read(|cx| view.read(cx).piano_roll().cursor().tick.get()),
        3 * BAR
    );
    // 피아노롤의 Esc는 배치 뷰로 나가지 않는다(A13)
    press(cx, handle, "escape");
    assert_eq!(view_of(cx, &view), View::PianoRoll);
    press(cx, handle, "v");
    // 배치 뷰 선택 없는 Esc: 아무것도 하지 않는다
    press(cx, handle, "escape");
    assert_eq!(view_of(cx, &view), View::Arrangement);
    assert_eq!(
        cx.read(|cx| view.read(cx).mode_state().mode()),
        Mode::Normal
    );
    // 선택이 있으면 Esc는 선택만 지운다
    press(cx, handle, "cmd-a");
    assert!(cx.read(|cx| view.read(cx).mode_state().has_selection()));
    press(cx, handle, "escape");
    assert!(cx.read(|cx| view.read(cx).clip_selection().is_empty()));
    assert!(!cx.read(|cx| view.read(cx).mode_state().has_selection()));
    assert_eq!(view_of(cx, &view), View::Arrangement);
    assert_eq!(cursor(cx, &view), (0, 3 * BAR), "커서 그대로");
}

// ---------- 15. 그리기 ----------

#[gpui_kit::test]
fn arrangement_paints_clips_with_names_and_lyrics(cx: &mut TestAppContext) {
    let (_handle, view) = setup(cx, "paint");
    let (clips, labels) = cx.read(|cx| {
        let a = view.read(cx).arrangement();
        (a.painted_clips(), a.painted_labels())
    });
    assert_eq!(clips, 3);
    assert_eq!(labels, vec!["Verse", "반 짝", "Chorus"]);
    let vp = arr_viewport(cx, &view);
    assert_eq!(vp.px_per_tick, DEFAULT_PX_PER_TICK);
    assert!(vp.width > 400.0 && vp.height > 100.0, "{vp:?}");
    // 장면: 커서는 줄 0 틱 0, 커서 클립은 A
    let scene = cx.read(|cx| view.read(cx).arrangement().scene());
    assert_eq!(scene.rows.len(), 3);
    assert_eq!(scene.clips.iter().filter(|c| c.current).count(), 1);
    assert!(scene.clips[0].current);
    assert!(scene.cursor.is_some());
}

// ---------- 16. 키 이동 ----------

#[gpui_kit::test]
fn arrangement_keys_move_cursor_and_follow(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "keys");
    assert_eq!(cursor(cx, &view), (0, 0));
    let steps: [(&str, (usize, u64)); 12] = [
        ("l", (0, 2 * BAR)),
        ("l", (0, 3 * BAR)),
        ("h", (0, 2 * BAR)),
        ("j", (1, 2 * BAR)),
        ("j", (2, 2 * BAR)),
        ("j", (2, 2 * BAR)),
        ("k", (1, 2 * BAR)),
        ("ctrl-k", (0, 2 * BAR)),
        ("ctrl-j", (2, 2 * BAR)),
        ("ctrl-l", (2, 3 * BAR)),
        ("ctrl-h", (2, 2 * BAR)),
        ("right", (2, 2 * BAR)),
    ];
    for (keys, expected) in steps {
        press(cx, handle, keys);
        assert_eq!(cursor(cx, &view), expected, "{keys}");
    }
    let ids = track_ids(cx, &view);
    assert_eq!(cx.read(|cx| view.read(cx).current_track()), Some(ids[2]));
    // 오른쪽으로 멀리: 뷰포트가 따라간다
    for _ in 0..40 {
        press(cx, handle, "ctrl-l");
    }
    assert_eq!(cursor(cx, &view), (2, 42 * BAR));
    let vp = arr_viewport(cx, &view);
    let x = vp.x_of(42.0 * BAR as f64);
    assert!(
        vp.first_tick > 0.0 && (0.0..vp.width).contains(&x),
        "{vp:?}"
    );
    // Tab(트랙 다음)도 배치 뷰 줄을 바꾼다
    press(cx, handle, "ctrl-k");
    press(cx, handle, "tab");
    assert_eq!(cursor(cx, &view).0, 1);
}

// ---------- 17. 줌은 지금 뷰의 것만(S3-T1 리뷰 1 제안 7 이월) ----------

#[gpui_kit::test]
fn arrangement_zoom_keys_do_not_touch_piano_roll(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "zoom");
    let roll =
        |cx: &mut TestAppContext| cx.read(|cx| view.read(cx).piano_roll().viewport().px_per_tick);
    let roll0 = roll(cx);
    run(cx, handle, view_actions::ZoomIn);
    assert!(
        (arr_viewport(cx, &view).px_per_tick - DEFAULT_PX_PER_TICK * ZOOM_FACTOR).abs() < 1e-12
    );
    assert_eq!(roll(cx), roll0);
    run(cx, handle, view_actions::ZoomOut);
    run(cx, handle, view_actions::ZoomOut);
    assert!(
        (arr_viewport(cx, &view).px_per_tick - DEFAULT_PX_PER_TICK / ZOOM_FACTOR).abs() < 1e-12
    );
    run(cx, handle, view_actions::ZoomReset);
    assert_eq!(arr_viewport(cx, &view).px_per_tick, DEFAULT_PX_PER_TICK);
    press(cx, handle, "v");
    run(cx, handle, view_actions::ZoomIn);
    assert!((roll(cx) - roll0 * ZOOM_FACTOR).abs() < 1e-12);
    assert_eq!(arr_viewport(cx, &view).px_per_tick, DEFAULT_PX_PER_TICK);
    // 가운데 맞추기도 지금 뷰만
    press(cx, handle, "v");
    for _ in 0..40 {
        press(cx, handle, "ctrl-l");
    }
    let before = cx.read(|cx| view.read(cx).piano_roll().viewport().first_tick);
    run(cx, handle, view_actions::CenterCursor);
    let vp = arr_viewport(cx, &view);
    let mid = vp.first_tick + f64::from(vp.width) / vp.px_per_tick / 2.0;
    assert!(
        (mid - (40 * BAR) as f64).abs() < f64::from(vp.width) / vp.px_per_tick / 4.0,
        "{vp:?}"
    );
    assert_eq!(
        cx.read(|cx| view.read(cx).piano_roll().viewport().first_tick),
        before
    );
}

// ---------- 18. 선택 ----------

#[gpui_kit::test]
fn arrangement_select_all_and_escape(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "select");
    press(cx, handle, "cmd-a");
    let selection = cx.read(|cx| view.read(cx).clip_selection());
    assert_eq!(selection.len(), 3);
    let scene = cx.read(|cx| view.read(cx).arrangement().scene());
    assert!(scene.clips.iter().all(|c| c.selected));
    assert!(cx.read(|cx| view.read(cx).mode_state().has_selection()));
    // 뷰 전환은 선택을 비운다
    press(cx, handle, "v");
    assert!(cx.read(|cx| view.read(cx).clip_selection().is_empty()));
    press(cx, handle, "v");
    // 문서에서 사라진 클립은 선택에서 빠진다: 트랙을 지우고(undo 가능한 편집) 확인
    press(cx, handle, "cmd-a");
    let ids = track_ids(cx, &view);
    cx.update(|cx| {
        view.update(cx, |w, cx| {
            w.document().update(cx, |doc, cx| {
                doc.apply(vec![keyscore_core::Edit::RemoveTrack { track: ids[1] }])
                    .unwrap();
                cx.notify();
            });
        });
    });
    cx.run_until_parked();
    render(cx, handle);
    let selection = cx.read(|cx| view.read(cx).clip_selection());
    assert_eq!(selection.len(), 2);
    assert!(selection.iter().all(|(t, _)| t == ids[0]));
}

// ---------- 19. 휠·핀치 ----------

#[gpui_kit::test]
fn arrangement_wheel_scrolls_and_pinch_zooms(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "wheel");
    let at = main_view_origin(cx, handle) + point(px(200.0), px(20.0));
    // 가로: Shift+휠은 세로 델타를 가로로
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    wheel(cx, handle, at, 0.0, -96.0, shift);
    let vp = arr_viewport(cx, &view);
    assert_eq!(vp.first_tick, 96.0 / DEFAULT_PX_PER_TICK);
    // 왼쪽 끝은 0틱
    wheel(cx, handle, at, 500.0, 0.0, Modifiers::default());
    assert_eq!(arr_viewport(cx, &view).first_tick, 0.0);
    // Cmd+휠: 포인터 아래 틱을 제자리에 둔 줌
    let before = arr_viewport(cx, &view);
    let under = before.first_tick + 200.0 / before.px_per_tick;
    wheel(
        cx,
        handle,
        at,
        0.0,
        20.0,
        Modifiers {
            platform: true,
            ..Modifiers::default()
        },
    );
    let after = arr_viewport(cx, &view);
    assert!((after.px_per_tick - before.px_per_tick * ZOOM_FACTOR).abs() < 1e-12);
    assert!((after.first_tick + 200.0 / after.px_per_tick - under).abs() < 0.5);
    // 핀치도 가로 줌
    VisualTestContext::from_window(handle, cx).simulate_event(PinchEvent {
        position: at,
        delta: 0.5,
        modifiers: Modifiers::default(),
        phase: TouchPhase::Moved,
    });
    cx.run_until_parked();
    render(cx, handle);
    assert!((arr_viewport(cx, &view).px_per_tick - after.px_per_tick * 1.5).abs() < 1e-12);
    // 세로 휠: 트랙 줄이 3개뿐이라 창이 넉넉하면 움직이지 않는다
    wheel(cx, handle, at, 0.0, -400.0, Modifiers::default());
    assert_eq!(arr_viewport(cx, &view).first_row, 0.0);
    // 피아노롤 뷰포트는 그대로
    assert_eq!(
        cx.read(|cx| view.read(cx).piano_roll().viewport().first_tick),
        0.0
    );
}

// ---------- 20. 클릭 ----------

#[gpui_kit::test]
fn arrangement_click_moves_cursor(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "click");
    let vp = arr_viewport(cx, &view);
    let origin = main_view_origin(cx, handle);
    let spot = |row: f32, tick: u64| {
        origin
            + point(
                px(vp.x_of(tick as f64) + 1.0),
                px(vp.y_of(row) + vp.row_height / 2.0),
            )
    };
    // T1의 클립 C 안(1마디 + 반): 마디 시작 = 클립 시작
    click(cx, handle, spot(1.0, BAR + 2 * QUARTER));
    assert_eq!(cursor(cx, &view), (1, BAR));
    let ids = track_ids(cx, &view);
    assert_eq!(cx.read(|cx| view.read(cx).current_track()), Some(ids[1]));
    // T2 빈 자리(2마디 + 3박): 그 마디 시작
    click(cx, handle, spot(2.0, 2 * BAR + 3 * QUARTER));
    assert_eq!(cursor(cx, &view), (2, 2 * BAR));
    // 트랙 없는 줄 아래를 누르면 아무것도 바뀌지 않는다
    if vp.height > vp.row_height * 3.5 {
        click(cx, handle, spot(3.2, BAR));
        assert_eq!(cursor(cx, &view), (2, 2 * BAR));
    }
}

// ---------- 21. 재생 헤드 ----------

#[gpui_kit::test]
fn arrangement_playhead_follows_transport(cx: &mut TestAppContext) {
    start(cx, "playhead");
    let options = EngineOptions {
        client_name: format!("ks-arr-{}", std::process::id()),
        port_name: format!("KS arr {}", std::process::id()),
    };
    cx.update(|cx| engine::install(cx, &options)).unwrap();
    let (handle, view) = cx.update(|cx| open_project_window(project(), cx)).unwrap();
    render(cx, handle);
    assert!(cx.read(|cx| view.read(cx).arrangement().scene().playhead.is_none()));
    run(cx, handle, transport::Play);
    std::thread::sleep(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    render(cx, handle);
    let x = cx.read(|cx| view.read(cx).arrangement().scene().playhead);
    run(cx, handle, transport::Stop);
    let x = x.expect("재생 중 재생 헤드");
    assert!(x > 0.0, "{x}");
    assert!(cx.read(|cx| view.read(cx).arrangement().scene().playhead.is_none()));
}

// ---------- 23. 따라가기는 커서가 바뀔 때만(S4-T1a 리뷰 2) ----------

/// 그릴 때 커서가 바뀌었으면 따라간다(`observe_cursor`). 휠로 멀리 간 뒤 커서와 상관없는 편집(트랙 이름)은 뷰포트를
/// 되돌리지 않고, 위에 트랙을 여럿 넣어 커서 줄이 내려가면 따라간다.
#[gpui_kit::test]
fn arrangement_follows_cursor_changes_but_not_unrelated_edits(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "follow-only-on-change");
    let at = main_view_origin(cx, handle) + point(px(200.0), px(20.0));
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    wheel(cx, handle, at, 0.0, -9600.0, shift);
    let away = arr_viewport(cx, &view);
    assert!(away.first_tick > 0.0);
    let ids = track_ids(cx, &view);
    let edit = |cx: &mut TestAppContext, edits: Vec<keyscore_core::Edit>| {
        cx.update(|cx| {
            view.update(cx, |w, cx| {
                w.document().update(cx, |doc, cx| {
                    doc.apply(edits).unwrap();
                    cx.notify();
                });
            });
        });
        cx.run_until_parked();
        render(cx, handle);
    };
    edit(
        cx,
        vec![keyscore_core::Edit::SetTrackProp {
            track: ids[1],
            prop: keyscore_core::TrackProp::Name("Renamed".into()),
        }],
    );
    assert_eq!(
        arr_viewport(cx, &view),
        away,
        "커서가 그대로면 되돌리지 않는다"
    );
    // 줄 0(현재 트랙) 위에 트랙 40개: 커서 줄이 40으로 내려가고 뷰포트가 따라간다
    let inserts = (0..40)
        .map(|i| keyscore_core::Edit::InsertTrack {
            index: 0,
            track: Box::new(Track::new(
                format!("N{i}"),
                Channel::new(4).unwrap(),
                TrackColor::new(3).unwrap(),
            )),
        })
        .collect();
    edit(cx, inserts);
    let (row, tick) = cursor(cx, &view);
    assert_eq!((row, tick), (40, 0));
    let vp = arr_viewport(cx, &view);
    assert_eq!(vp.first_tick, 0.0, "틱 0이 보인다");
    let y = vp.y_of(40.0);
    assert!(y >= 0.0 && y + vp.row_height <= vp.height + 0.5, "{vp:?}");
}
