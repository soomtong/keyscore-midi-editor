//! S4-T1a 적대적 리뷰 2회차의 깨뜨리기 시험(`docs/reports/s4-t1a/review-2.md`). 도우미는
//! `tests/review_s4_t1a.rs`와 같은 짜임이다.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use std::path::PathBuf;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::actions::args::KeyLayout;
use keyscore_app::actions::{track as track_actions, view as view_actions};
use keyscore_app::app_state::AppSettings;
use keyscore_app::arrangement::Viewport;
use keyscore_app::arrangement::scene::Scene;
use keyscore_app::mode::{Mode, ModeEvent, View};
use keyscore_app::window::ProjectWindow;
use keyscore_app::{init, open_project_window};
use keyscore_core::{Channel, Clip, Note, Pitch, Project, Tick, Track, TrackColor, Velocity};

const QUARTER: u64 = 960;
const BAR: u64 = QUARTER * 4;

fn start(cx: &mut TestAppContext, name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ks-rv2-s4t1a-{}-{name}", std::process::id()));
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

fn track(i: usize) -> Track {
    Track::new(
        format!("T{i}"),
        Channel::new(u8::try_from(i % 16 + 1).unwrap()).unwrap(),
        TrackColor::new(u8::try_from(i % 12).unwrap()).unwrap(),
    )
}

/// 트랙 `n`개, 첫 트랙에 [0, 2마디) 클립 하나(노트 하나).
fn project(n: usize) -> Project {
    let mut p = Project::new();
    for i in 0..n {
        let mut t = track(i);
        if i == 0 {
            let mut c = Clip::new(Tick::ZERO, 2 * BAR).unwrap();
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

fn scene(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Scene {
    cx.read(|cx| view.read(cx).arrangement().scene())
}

fn viewport(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Viewport {
    cx.read(|cx| view.read(cx).arrangement().viewport())
}

fn cursor(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Option<(usize, u64)> {
    cx.read(|cx| view.read(cx).arrangement_cursor(cx))
        .map(|(r, t)| (r, t.get()))
}

// ---------- 시도 1. 배치 뷰 Step에서 쓴 뒤 Normal로: 커서가 보이는가 ----------

/// 지적 1의 형제 길. 배치 뷰 Step은 Element 대신 글 표시를 그리고(S3-T4c), 음을 쓸 때마다 커서 틱이 나아간다
/// (`step_move_to`). 그 길은 `cursor_moved`·`follow_arrangement_cursor`를 거치지 않는다. Normal로 돌아오면
/// 뷰는 그대로 배치 뷰라 `entered_arrangement`도 거짓이다.
#[gpui_kit::test]
fn brk2_cursor_after_step_input_in_arrangement_is_visible(cx: &mut TestAppContext) {
    let (handle, view) = open(cx, "step-follow", project(3));
    cx.update(|cx| AppSettings::update(cx, |s| s.input.key_layout = KeyLayout::Solfege));
    cx.run_until_parked();
    render(cx, handle);
    let vp = viewport(cx, &view);
    let span_bars = f64::from(vp.width) / vp.px_per_tick / BAR as f64;
    event(cx, handle, &view, ModeEvent::Enter(Mode::Step));
    assert_eq!(cx.read(|cx| view.read(cx).mode_state().mode()), Mode::Step);
    // 4분음표 60개 = 15마디. 뷰 폭(약 11마디)을 넘는다
    for _ in 0..60 {
        press(cx, handle, "c enter");
    }
    event(cx, handle, &view, ModeEvent::ToNormal);
    assert_eq!(
        cx.read(|cx| view.read(cx).mode_state().mode()),
        Mode::Normal
    );
    assert_eq!(
        cx.read(|cx| view.read(cx).mode_state().view()),
        View::Arrangement
    );
    let c = cursor(cx, &view).unwrap();
    assert!(
        c.1 as f64 / BAR as f64 > span_bars,
        "전제: 커서({c:?})가 처음 뷰 폭({span_bars:.1}마디) 밖"
    );
    let vp = viewport(cx, &view);
    assert!(
        scene(cx, &view).cursor.is_some(),
        "Step에서 돌아온 배치 뷰는 커서 막대를 보여야 한다: cursor {c:?}, {vp:?}"
    );
}

// ---------- 시도 2. 현재 트랙을 아래로 옮김(track::MoveDown): 커서 줄이 보이는가 ----------

/// 지적 2의 형제 길. 현재 트랙의 줄 번호는 트랙 id가 그대로여도 문서 편집으로 바뀐다(순서 바꾸기, 위 트랙의
/// 삭제·undo). 따라가기는 `set_current_track`(id가 바뀔 때)과 커서 이동에만 걸려 있다.
#[gpui_kit::test]
fn brk2_moving_current_track_down_is_followed(cx: &mut TestAppContext) {
    let (handle, view) = open(cx, "move-down", project(60));
    assert_eq!(cursor(cx, &view).map(|c| c.0), Some(0));
    for _ in 0..40 {
        run(cx, handle, track_actions::MoveDown);
    }
    assert_eq!(
        cursor(cx, &view).map(|c| c.0),
        Some(40),
        "전제: 현재 트랙이 줄 40"
    );
    let vp = viewport(cx, &view);
    assert!(
        scene(cx, &view).cursor_row.is_some(),
        "옮긴 현재 트랙 줄이 보여야 한다: {vp:?}"
    );
}

// ---------- 시도 3. 피아노롤에 있는 동안 주 뷰 폭이 줄어든 뒤 `v` ----------

/// 지적 1 수정의 따라가기는 마지막으로 그린 크기를 쓴다. 피아노롤에 있는 동안 배치 뷰는 그리지 않으므로 패널을
/// 펴서 주 뷰가 좁아지면 낡은 폭으로 따라가고, 다음 그리기의 `set_size`는 다시 따라가지 않는다.
#[gpui_kit::test]
fn brk2_follow_on_v_uses_current_width(cx: &mut TestAppContext) {
    let (handle, view) = open(cx, "narrow", project(3));
    let w0 = viewport(cx, &view).width;
    run(cx, handle, view_actions::ToggleInspector);
    let w1 = viewport(cx, &view).width;
    assert!(
        (w0 - w1).abs() > 50.0,
        "전제: 인스펙터 토글이 폭을 바꾼다({w0} → {w1})"
    );
    // 넓은 상태에서 시작한다
    if w1 < w0 {
        run(cx, handle, view_actions::ToggleInspector);
    }
    let (wide, narrow) = (w0.max(w1), w0.min(w1));
    assert!((viewport(cx, &view).width - wide).abs() < 1.0);
    let px_per_tick = viewport(cx, &view).px_per_tick;
    // 좁은 폭 바깥, 넓은 폭의 따라가기 여유(1/8) 안쪽 마디
    let target = (f64::from(narrow) / px_per_tick / BAR as f64).ceil() as u64;
    assert!(
        (target * BAR) as f64 * px_per_tick < f64::from(wide) * 7.0 / 8.0,
        "전제: 목표 마디 {target}가 넓은 폭의 여유 안({wide} px)"
    );
    press(cx, handle, "v");
    assert_eq!(
        cx.read(|cx| view.read(cx).mode_state().view()),
        View::PianoRoll
    );
    for _ in 0..target {
        press(cx, handle, "ctrl-l");
    }
    run(cx, handle, view_actions::ToggleInspector);
    press(cx, handle, "v");
    assert_eq!(
        cx.read(|cx| view.read(cx).mode_state().view()),
        View::Arrangement
    );
    let vp = viewport(cx, &view);
    assert!((vp.width - narrow).abs() < 1.0, "전제: 이제 좁은 폭 {vp:?}");
    assert_eq!(cursor(cx, &view).map(|c| c.1), Some(target * BAR));
    assert!(
        scene(cx, &view).cursor.is_some(),
        "좁아진 배치 뷰로 돌아와도 커서 막대가 보여야 한다: {vp:?}"
    );
}

// ---------- 시도 4. 수정 회귀: 새 트랙 뒤 undo, 다시 맨 위로 ----------

/// 지적 2 수정은 따라가기 때 `rows`를 커서 줄까지 늘린다. undo로 트랙이 줄어든 뒤 스크롤 한계와 장면이 실제
/// 트랙 수로 돌아오는가.
#[gpui_kit::test]
fn brk2_new_track_then_undo_restores_row_limit(cx: &mut TestAppContext) {
    let (handle, view) = open(cx, "new-undo", project(60));
    press(cx, handle, "ctrl-j");
    run(cx, handle, track_actions::New);
    assert_eq!(cursor(cx, &view).map(|c| c.0), Some(60));
    press(cx, handle, "cmd-z");
    assert_eq!(cursor(cx, &view).map(|c| c.0), Some(59));
    let vp = viewport(cx, &view);
    let max_first = 60.0 - vp.rows_visible();
    assert!(
        vp.first_row <= max_first + 0.01,
        "첫 줄이 실제 트랙 수 한계 안: {vp:?}"
    );
    let s = scene(cx, &view);
    assert!(s.cursor_row.is_some());
    assert!(s.rows.iter().all(|b| b.row < 60));
    // 휠 대신 맨 위 트랙으로 가도 한계가 맞다
    press(cx, handle, "ctrl-k");
    assert!(viewport(cx, &view).first_row.abs() < 0.01);
}

// ---------- 시도 5. 줄바꿈 변형: CRLF·줄바꿈만 있는 이름 ----------

#[gpui_kit::test]
fn brk2_crlf_and_newline_only_names_paint(cx: &mut TestAppContext) {
    let mut p = Project::new();
    let mut t = track(0);
    let mut a = Clip::new(Tick::ZERO, 2 * BAR).unwrap();
    a.set_name("A\r\nB\u{2028}C");
    t.insert_clip(a).unwrap();
    let mut b = Clip::new(Tick::new(2 * BAR), 2 * BAR).unwrap();
    b.set_name("\n");
    t.insert_clip(b).unwrap();
    p.push_track(t).unwrap();
    let (_handle, view) = open(cx, "crlf", p);
    let labels = cx.read(|cx| view.read(cx).arrangement().painted_labels());
    assert!(
        labels
            .iter()
            .all(|l| !l.contains('\n') && !l.contains('\r')),
        "{labels:?}"
    );
}

// ---------- 시도 6. 배치 뷰 Step에서 `select::All`(메뉴·`Cmd+A`) ----------

/// `select_all`은 뷰가 피아노롤이 아니면 모드와 상관없이 클립 선택을 만든다. Step의 FSM이 선택을 받지 않으면
/// 클립 선택과 FSM 선택이 어긋난다.
#[gpui_kit::test]
fn brk2_select_all_in_arrangement_step_keeps_fsm_consistent(cx: &mut TestAppContext) {
    use keyscore_app::actions::select as select_actions;
    let (handle, view) = open(cx, "step-select-all", project(2));
    event(cx, handle, &view, ModeEvent::Enter(Mode::Step));
    assert_eq!(cx.read(|cx| view.read(cx).mode_state().mode()), Mode::Step);
    run(cx, handle, select_actions::All);
    let has = cx.read(|cx| view.read(cx).mode_state().has_selection());
    let clips = cx.read(|cx| view.read(cx).clip_selection().len());
    assert_eq!(has, clips > 0, "FSM 선택 {has}, 클립 선택 {clips}");
    event(cx, handle, &view, ModeEvent::ToNormal);
    let has = cx.read(|cx| view.read(cx).mode_state().has_selection());
    let clips = cx.read(|cx| view.read(cx).clip_selection().len());
    assert_eq!(
        has,
        clips > 0,
        "Normal로 돌아온 뒤 FSM 선택 {has}, 클립 선택 {clips}"
    );
}
