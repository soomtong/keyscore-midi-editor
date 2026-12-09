//! S4-T1a 적대적 리뷰 3회차의 깨뜨리기 시험(`docs/reports/s4-t1a/review-3.md`). 도우미는
//! `tests/review_s4_t1a_r2.rs`와 같은 짜임이다. 2회차 지적을 고친 그리기 때 따라가기(`Inner::observe_cursor`)가
//! 따라가야 할 때 따라가고, 뷰만 바꾸는 입력 뒤에는 뷰포트를 되돌리지 않는지 본다.
#![allow(
    clippy::float_cmp,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use std::path::PathBuf;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
    PinchEvent, Pixels, Point, ScrollDelta, ScrollWheelEvent, TestAppContext, TouchPhase,
    VisualTestContext, point, px,
};
use keyscore_app::actions::{cursor as cursor_actions, select, view as view_actions};
use keyscore_app::arrangement::Viewport;
use keyscore_app::mode::View;
use keyscore_app::window::ProjectWindow;
use keyscore_app::{init, open_project_window};
use keyscore_core::{Channel, Clip, Note, Pitch, Project, Tick, Track, TrackColor, Velocity};

const QUARTER: u64 = 960;
const BAR: u64 = QUARTER * 4;

fn start(cx: &mut TestAppContext, name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ks-rv3-s4t1a-{}-{name}", std::process::id()));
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
    for key in keys.split_whitespace() {
        cx.simulate_keystrokes(handle, key);
        cx.run_until_parked();
        render(cx, handle);
    }
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, action: impl gpui_kit::Action) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_action(Box::new(action), cx);
    })
    .unwrap();
    cx.run_until_parked();
    render(cx, handle);
}

fn track(i: usize) -> Track {
    Track::new(
        format!("T{i}"),
        Channel::new(u8::try_from(i % 16 + 1).unwrap()).unwrap(),
        TrackColor::new(u8::try_from(i % 12).unwrap()).unwrap(),
    )
}

/// 트랙 `n`개, 첫 트랙에 [`clip_bar`마디, +2마디) 클립 하나(노트 하나).
fn project(n: usize, clip_bar: u64) -> Project {
    let mut p = Project::new();
    for i in 0..n {
        let mut t = track(i);
        if i == 0 {
            let mut c = Clip::new(Tick::new(clip_bar * BAR), 2 * BAR).unwrap();
            c.insert_note(
                Note::new(
                    Tick::ZERO,
                    480,
                    Pitch::new(60).unwrap(),
                    Velocity::from_midi1(100).unwrap(),
                )
                .unwrap(),
            )
            .unwrap();
            t.insert_clip(c).unwrap();
        }
        p.push_track(t).unwrap();
    }
    p
}

fn open(
    cx: &mut TestAppContext,
    name: &str,
    p: Project,
) -> (AnyWindowHandle, Entity<ProjectWindow>) {
    start(cx, name);
    let (handle, view) = cx.update(|cx| open_project_window(p, cx)).unwrap();
    cx.update_window(handle, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    render(cx, handle);
    assert_eq!(
        cx.read(|cx| view.read(cx).mode_state().view()),
        View::Arrangement
    );
    (handle, view)
}

fn viewport(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Viewport {
    cx.read(|cx| view.read(cx).arrangement().viewport())
}

fn cursor(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> (usize, u64) {
    let (r, t) = cx
        .read(|cx| view.read(cx).arrangement_cursor(cx))
        .expect("커서");
    (r, t.get())
}

fn origin(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Point<Pixels> {
    cx.update_window(handle, |_, window, _| {
        window.find("main-view").bounds().origin
    })
    .unwrap()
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

/// 커서 (줄, 틱)이 화면 안에 그려지는가.
fn cursor_on_screen(vp: &Viewport, c: (usize, u64)) -> bool {
    let x = vp.x_of(c.1 as f64);
    let y = vp.y_of(c.0 as f32);
    (0.0..vp.width).contains(&x) && y >= -0.5 && y + vp.row_height <= vp.height + 0.5
}

// ---------- 시도 1. 휠로 멀리 간 뒤 CenterCursor: 그리기 때 따라가기가 가운데 맞춤을 덮지 않는가 ----------

/// `CenterCursor`는 커서를 바꾸지 않는다. 그리기 때 `observe_cursor`가 다시 `ensure_visible`로 밀면 가운데가
/// 아니게 된다. 여러 번 그려도 가운데에 남아야 한다.
#[gpui_kit::test]
fn brk3_center_cursor_after_wheel_is_kept_across_paints(cx: &mut TestAppContext) {
    let (handle, view) = open(cx, "center", project(60, 0));
    // 커서를 (줄 30, 40마디)로
    for _ in 0..30 {
        press(cx, handle, "j");
    }
    for _ in 0..40 {
        press(cx, handle, "ctrl-l");
    }
    let c = cursor(cx, &view);
    assert_eq!(c, (30, 40 * BAR));
    assert!(cursor_on_screen(&viewport(cx, &view), c));
    // 휠로 왼쪽 위로 멀리
    let at = origin(cx, handle) + point(px(200.0), px(20.0));
    wheel(cx, handle, at, 20_000.0, 20_000.0, Modifiers::default());
    let away = viewport(cx, &view);
    assert_eq!(away.first_tick, 0.0);
    assert_eq!(away.first_row, 0.0);
    assert!(!cursor_on_screen(&away, c), "전제: 커서가 화면 밖 {away:?}");
    // 그리기만 여러 번: 되돌리지 않는다
    render(cx, handle);
    render(cx, handle);
    assert_eq!(viewport(cx, &view), away, "커서가 그대로면 되돌리지 않는다");
    run(cx, handle, view_actions::CenterCursor);
    let centered = viewport(cx, &view);
    let x = centered.x_of(c.1 as f64);
    assert!(
        (x - centered.width / 2.0).abs() < 1.0,
        "가운데 x: {x} vs {}",
        centered.width / 2.0
    );
    let mid_row = centered.first_row + centered.rows_visible() / 2.0;
    assert!((mid_row - 30.5).abs() < 0.01, "가운데 줄: {centered:?}");
    render(cx, handle);
    render(cx, handle);
    assert_eq!(viewport(cx, &view), centered, "다시 그려도 가운데에 남는다");
}

// ---------- 시도 2. 뷰만 바꾸는 입력(휠·Cmd+휠·핀치·Cmd+A·Esc·패널 토글)은 되돌리지 않는다 ----------

#[gpui_kit::test]
fn brk3_view_only_inputs_never_yank_back_to_cursor(cx: &mut TestAppContext) {
    let (handle, view) = open(cx, "no-yank", project(60, 0));
    for _ in 0..20 {
        press(cx, handle, "ctrl-l");
    }
    let c = cursor(cx, &view);
    assert_eq!(c, (0, 20 * BAR));
    let at = origin(cx, handle) + point(px(200.0), px(20.0));
    // 오른쪽 아래로 멀리(커서는 왼쪽 위 밖)
    wheel(cx, handle, at, -40_000.0, -800.0, Modifiers::default());
    let mut expect = viewport(cx, &view);
    assert!(!cursor_on_screen(&expect, c), "전제: {expect:?}");
    assert!(expect.first_row > 0.0);

    // 핀치 줌: 포인터 아래가 제자리, 커서로 끌려가지 않는다
    VisualTestContext::from_window(handle, cx).simulate_event(PinchEvent {
        position: at,
        delta: 0.5,
        modifiers: Modifiers::default(),
        phase: TouchPhase::Moved,
    });
    cx.run_until_parked();
    render(cx, handle);
    let pinched = viewport(cx, &view);
    assert!((pinched.px_per_tick - expect.px_per_tick * 1.5).abs() < 1e-12);
    assert_eq!(pinched.first_row, expect.first_row);
    assert!(
        !cursor_on_screen(&pinched, c),
        "핀치 뒤 되돌림: {pinched:?}"
    );
    expect = pinched;

    // Cmd+휠 줌
    wheel(
        cx,
        handle,
        at,
        0.0,
        -20.0,
        Modifiers {
            platform: true,
            ..Modifiers::default()
        },
    );
    let zoomed = viewport(cx, &view);
    assert!(zoomed.px_per_tick < expect.px_per_tick);
    assert_eq!(zoomed.first_row, expect.first_row);
    assert!(
        !cursor_on_screen(&zoomed, c),
        "Cmd+휠 뒤 되돌림: {zoomed:?}"
    );
    expect = zoomed;

    // 선택만 바꾸는 키
    run(cx, handle, select::All);
    assert!(!cx.read(|cx| view.read(cx).clip_selection().is_empty()));
    assert_eq!(viewport(cx, &view), expect, "Cmd+A 뒤 되돌림");
    run(cx, handle, select::Clear);
    assert!(cx.read(|cx| view.read(cx).clip_selection().is_empty()));
    assert_eq!(viewport(cx, &view), expect, "Esc 뒤 되돌림");

    // 패널 토글(주 뷰 폭만 바뀜)
    run(cx, handle, view_actions::ToggleInspector);
    let toggled = viewport(cx, &view);
    assert!(
        (toggled.width - expect.width).abs() > 1.0,
        "전제: 폭이 바뀐다"
    );
    assert_eq!(toggled.first_tick, expect.first_tick, "패널 토글 뒤 되돌림");
    assert_eq!(toggled.first_row, expect.first_row);
    assert_eq!(cursor(cx, &view), c);
}

// ---------- 시도 3. 보이는 칸을 눌렀는데 뷰포트가 움직이는가 ----------

/// 클릭은 커서를 그 마디 시작으로 옮긴다(결정 5절 1). 따라가기는 오른쪽 끝에서 뷰 폭 1/8을 남기므로, 오른쪽
/// 끝 가까이를 누르면 이미 보이는 칸인데도 뷰포트가 왼쪽으로 밀린다. 누른 자리 아래 내용이 움직이면 이어지는
/// 더블클릭(7.4 「클립 안으로 들어감」·「빈 클립 생성」)이 다른 칸에 떨어진다. 피아노롤 따라가기에는 이 여유가
/// 없어 보이는 칸을 눌러도 움직이지 않는다.
#[gpui_kit::test]
fn brk3_click_on_visible_cell_near_right_edge_does_not_scroll(cx: &mut TestAppContext) {
    let (handle, view) = open(cx, "click-edge", project(3, 0));
    let before = viewport(cx, &view);
    let at = origin(cx, handle)
        + point(
            px(before.width - 4.0),
            px(before.y_of(1.0) + before.row_height / 2.0),
        );
    click(cx, handle, at);
    let c = cursor(cx, &view);
    assert_eq!(c.0, 1, "전제: 누른 줄이 현재 트랙");
    assert!(c.1 > 0, "전제: 커서가 오른쪽 마디로 {c:?}");
    let after = viewport(cx, &view);
    assert!(
        cursor_on_screen(&before, c),
        "전제: 누른 칸은 처음부터 보였다"
    );
    assert_eq!(
        after.first_tick, before.first_tick,
        "보이는 칸을 눌렀는데 뷰포트가 움직였다: {before:?} → {after:?}, 커서 {c:?}"
    );
}

// ---------- 시도 4. 배치 뷰 커서 Action을 피아노롤에서 실행(명령 팔레트·사용자 키맵) ----------

/// `cursor::NextClipBoundary`·`TrackDown` 처리기는 뷰를 가리지 않고 창 뿌리에 붙는다(`arrangement_handlers`).
/// 기본 키맵은 `Normal > Arrangement`에만 묶지만 명령 팔레트(명령 표에 있다)나 사용자 키맵으로 피아노롤에서도
/// 실행된다. 그때 커서 틱이 옮겨지는데 피아노롤 뷰포트는 따라가지 않는다(`arrangement_cursor_moved`는 배치 뷰만
/// 따라간다). 기대: 피아노롤에서는 아무것도 하지 않거나, 옮겼으면 피아노롤이 커서를 보인다.
#[gpui_kit::test]
fn brk3_clip_boundary_action_in_piano_roll_keeps_cursor_visible(cx: &mut TestAppContext) {
    let (handle, view) = open(cx, "pr-boundary", project(3, 40));
    press(cx, handle, "v");
    assert_eq!(
        cx.read(|cx| view.read(cx).mode_state().view()),
        View::PianoRoll
    );
    let before = cx.read(|cx| view.read(cx).piano_roll().cursor().tick.get());
    run(cx, handle, cursor_actions::NextClipBoundary);
    let after = cx.read(|cx| view.read(cx).piano_roll().cursor().tick.get());
    let vp = cx.read(|cx| view.read(cx).piano_roll().viewport());
    let visible = (vp.first_tick..vp.last_tick()).contains(&(after as f64));
    assert!(
        after == before || visible,
        "피아노롤 커서가 {before} → {after}로 옮겨졌는데 피아노롤 뷰포트({:.0}..{:.0})가 따라가지 않았다",
        vp.first_tick,
        vp.last_tick()
    );
}
