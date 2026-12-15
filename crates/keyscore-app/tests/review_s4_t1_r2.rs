//! S4-T1 적대적 리뷰 2회차의 깨뜨리기 시험(`docs/reports/s4-t1/review-2.md` 3절).
//!
//! 리뷰 1 대응 코드가 새로 만든 경계를 노린다: `admit_row`(세로 따라가기), 막힌 고스트의 포화 덧셈, 클립 끝
//! 이어 쓰기 고스트(`ExtendClip`), 마디 중간에서 시작하는 클립의 첫 마디 가사. `brk_` 접두는 실행해서 실패한
//! 시험이며 실패한 채로 둔다(실패 출력은 리뷰 문서).
#![allow(
    clippy::float_cmp,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

mod support;
use support::OpenNow as _;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::actions::args::KeyLayout;
use keyscore_app::actions::track as track_action;
use keyscore_app::app_state::AppSettings;
use keyscore_app::arrangement::scene::{self, Scene, SceneInput};
use keyscore_app::arrangement::{ArrangementState, Cell, ClipSelection, Viewport};
use keyscore_app::mode::{Mode, ModeEvent, View};
use keyscore_app::pianoroll::Cursor;
use keyscore_app::window::ProjectWindow;
use keyscore_app::{init, open_project_window};
use keyscore_core::{
    Channel, Clip, MeterMap, Note, Pitch, Project, Tick, TimeSignature, Track, TrackColor, Velocity,
};

const QUARTER: u64 = 960;
const BAR: u64 = QUARTER * 4;

// ---------- 도우미(tests/review_s4_t1_r1.rs와 같은 꼴) ----------

fn start(cx: &mut TestAppContext, name: &str) {
    let dir = std::env::temp_dir().join(format!("ks-arr-r2-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| init(cx, dir.join("settings.json")));
}

fn note(start: u64, len: u32, pitch: u8) -> Note {
    Note::new(
        Tick::new(start),
        len,
        Pitch::new(pitch).unwrap(),
        Velocity::from_midi1(100).unwrap(),
    )
    .unwrap()
}

fn clip_with(start: u64, len: u64, notes: &[(u64, u32)]) -> Clip {
    let mut clip = Clip::new(Tick::new(start), len).unwrap();
    for &(s, l) in notes {
        clip.insert_note(note(s, l, 72)).unwrap();
    }
    clip
}

fn plain_track(name: &str) -> Track {
    Track::new(name, Channel::new(1).unwrap(), TrackColor::new(0).unwrap())
}

fn project(tracks: Vec<Track>) -> Project {
    let mut project = Project::new();
    for t in tracks {
        project.push_track(t).unwrap();
    }
    project
}

fn many_tracks(n: usize) -> Project {
    project((0..n).map(|i| plain_track(&format!("T{i}"))).collect())
}

fn open(cx: &mut TestAppContext, project: Project) -> (AnyWindowHandle, Entity<ProjectWindow>) {
    let (handle, view) = cx.open_now(|cx| open_project_window(project, cx)).unwrap();
    cx.update_window(handle, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    // Step 시험은 계이름 레이아웃의 `c`(도)로 친다(tests/arrangement_step.rs와 같다)
    cx.update(|cx| AppSettings::update(cx, |s| s.input.key_layout = KeyLayout::Solfege));
    cx.run_until_parked();
    render(cx, handle);
    assert_eq!(
        cx.read(|cx| view.read(cx).mode_state().view()),
        View::Arrangement,
        "창은 배치 뷰로 연다"
    );
    (handle, view)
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

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, action: Box<dyn gpui_kit::Action>) {
    cx.update_window(handle, |_, window, cx| window.dispatch_action(action, cx))
        .unwrap();
    cx.run_until_parked();
    render(cx, handle);
}

fn set_cursor(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    view: &Entity<ProjectWindow>,
    tick: u64,
) {
    cx.update(|cx| {
        view.read(cx).piano_roll().set_cursor(Cursor {
            tick: Tick::new(tick),
            pitch: Pitch::new(60).unwrap(),
        });
    });
    cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    render(cx, handle);
}

fn current_index(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Option<usize> {
    cx.read(|cx| {
        let this = view.read(cx);
        let id = this.current_track()?;
        this.document()
            .read(cx)
            .project()
            .tracks()
            .iter()
            .position(|t| t.id() == id)
    })
}

fn arr(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> ArrangementState {
    cx.read(|cx| view.read(cx).arrangement().clone())
}

fn arr_vp(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Viewport {
    arr(cx, view).viewport()
}

/// `Inner::cell_visible`의 행 규칙(mod.rs:248-251): 행의 위아래가 뷰포트 안.
fn row_visible(v: Viewport, row: usize) -> bool {
    let row = row as f32;
    row >= v.first_row && row + 1.0 <= v.first_row + v.rows_visible() + 0.01
}

/// 첫 트랙 첫 클립의 (시작, 길이).
fn first_clip_span(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> (u64, u64) {
    cx.read(|cx| {
        let p = view.read(cx).document().read(cx).project();
        let (_, c) = p.tracks()[0].clips().next().unwrap();
        (c.start().get(), c.length())
    })
}

fn ghost_span(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Option<(u64, u64, bool)> {
    cx.read(|cx| view.read(cx).step_ghost(cx))
        .map(|g| (g.start.get(), g.end, g.blocked))
}

// ---------- 시도 1. 현재 트랙을 옮겨 커서 행이 뷰포트 밖으로 갈 때 ----------

/// `track::MoveDown`(메뉴 트랙 > 트랙 아래로)은 현재 트랙을 지우고 한 칸 아래에 다시 넣는다(`move_current`,
/// `track_list.rs`). 트랙 id가 그대로라 `set_current_track`의 따라가기(window.rs:470-479)를 지나지 않고,
/// `document_changed`의 `keep_current_track`은 인덱스만 고친다. `admit_row`(리뷰 1 지적 2 대응)는
/// `ensure_visible`이 불릴 때만 돈다. 그래서 커서 행이 아래로 내려가도 뷰포트는 그대로다.
#[gpui_kit::test]
fn brk_moving_current_track_below_viewport_is_revealed(cx: &mut TestAppContext) {
    start(cx, "move-down-follow");
    let (handle, view) = open(cx, many_tracks(40));
    let v0 = arr_vp(cx, &view);
    let visible = v0.rows_visible().floor() as usize;
    assert!(visible + 3 < 40, "{v0:?}: 창이 트랙 40개보다 낮아야 한다");
    assert_eq!(current_index(cx, &view), Some(0));
    for _ in 0..visible + 2 {
        run(cx, handle, Box::new(track_action::MoveDown));
    }
    let row = current_index(cx, &view).unwrap();
    assert_eq!(row, visible + 2, "현재 트랙이 그만큼 내려갔다");
    let v1 = arr_vp(cx, &view);
    assert!(
        row_visible(v1, row),
        "{v1:?}: 옮긴 현재 트랙(행 {row})이 뷰포트 안이어야 한다(계획 끝의 정의 2)"
    );
}

/// 같은 길의 위쪽: 아래로 스크롤해 둔 뒤 현재 트랙을 위로 옮긴다.
#[gpui_kit::test]
fn brk_moving_current_track_above_viewport_is_revealed(cx: &mut TestAppContext) {
    start(cx, "move-up-follow");
    let (handle, view) = open(cx, many_tracks(40));
    press(cx, handle, "ctrl-j");
    assert_eq!(current_index(cx, &view), Some(39));
    let v0 = arr_vp(cx, &view);
    assert!(row_visible(v0, 39), "{v0:?}");
    let visible = v0.rows_visible().floor() as usize;
    for _ in 0..visible + 2 {
        run(cx, handle, Box::new(track_action::MoveUp));
    }
    let row = current_index(cx, &view).unwrap();
    assert_eq!(row, 39 - (visible + 2));
    let v1 = arr_vp(cx, &view);
    assert!(
        row_visible(v1, row),
        "{v1:?}: 옮긴 현재 트랙(행 {row})이 뷰포트 안이어야 한다"
    );
}

// ---------- 시도 2. admit_row 대응의 다른 길(위·아래에 새 트랙, 되돌리기) ----------

/// `admit_row`가 맞게 덮는 길: 마지막 행 아래에 연달아 새 트랙, 맨 위에서 위에 새 트랙, 되돌리기.
#[gpui_kit::test]
fn new_tracks_above_below_and_undo_keep_cursor_row_visible(cx: &mut TestAppContext) {
    start(cx, "new-above-below");
    let (handle, view) = open(cx, many_tracks(40));
    press(cx, handle, "ctrl-j");
    for n in 0..3 {
        run(cx, handle, Box::new(track_action::NewBelow));
        let row = current_index(cx, &view).unwrap();
        assert_eq!(row, 40 + n);
        let v = arr_vp(cx, &view);
        assert!(row_visible(v, row), "NewBelow {n}: {v:?} 행 {row}");
    }
    // 그리기 없이 연달아 둘(admit_row가 그리기 사이에 두 번 늘린다)
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_action(Box::new(track_action::NewBelow), cx);
        window.dispatch_action(Box::new(track_action::NewBelow), cx);
    })
    .unwrap();
    let row = current_index(cx, &view).unwrap();
    assert_eq!(row, 44);
    let v = arr_vp(cx, &view);
    assert!(row_visible(v, row), "그리기 전 연속 NewBelow: {v:?}");
    render(cx, handle);
    let v = arr_vp(cx, &view);
    assert!(row_visible(v, row), "그린 뒤: {v:?}");
    press(cx, handle, "ctrl-k");
    run(cx, handle, Box::new(track_action::NewAbove));
    assert_eq!(current_index(cx, &view), Some(0));
    assert!(row_visible(arr_vp(cx, &view), 0));
    press(cx, handle, "ctrl-j");
    run(cx, handle, Box::new(track_action::NewBelow));
    press(cx, handle, "cmd-z");
    let row = current_index(cx, &view).unwrap();
    let v = arr_vp(cx, &view);
    assert!(row_visible(v, row), "되돌린 뒤: {v:?} 행 {row}");
    let v = arr_vp(cx, &view);
    assert!(v.first_row >= 0.0 && v.first_row.is_finite());
}

// ---------- 시도 3. admit_row의 `row + 1` ----------

/// `ArrangementState::ensure_visible`·`center`는 `pub`이고 `Cell`의 필드도 `pub`이다. 리뷰 1 대응 전에는 행을
/// `row_f32`로 바꿀 뿐이라 어떤 `usize`도 받았는데, `admit_row`(mod.rs:257-261)가 `row + 1`을 더해 `usize::MAX`에서
/// debug 패닉이 된다. 창의 길(`arrangement_cell`)은 트랙 인덱스만 넘기므로 키 입력으로는 닿지 않는다.
#[gpui_kit::test]
fn brk_ensure_visible_with_row_usize_max_does_not_panic(cx: &mut TestAppContext) {
    start(cx, "admit-row-max");
    let (_handle, view) = open(cx, many_tracks(3));
    let state = arr(cx, &view);
    let cell = Cell {
        tick: Tick::ZERO,
        step_ticks: QUARTER,
        row: Some(usize::MAX),
    };
    state.ensure_visible(cell);
    state.center(cell);
    let v = state.viewport();
    assert!(v.first_row.is_finite() && v.first_row >= 0.0, "{v:?}");
}

// ---------- 시도 4. 클립 끝 이어 쓰기 고스트(리뷰 1 제안 5 대응) ----------

/// 클립 안에서 쓰면서 뒤 노트를 밀어 클립 끝을 넘기면 `splice`는 `ExtendClip`이 아니라
/// `ReplaceNotes { length }`로 클립을 늘린다(transform.rs `splice`: `pairs`가 있으면 `ReplaceNotes`). `step_ghost`
/// (step_input.rs:246-260)는 `ExtendClip`만 찾으므로 고스트가 없다. 그런데 확정하면 클립은 한 마디 늘어난다.
#[gpui_kit::test]
fn brk_step_ghost_shows_extension_when_push_moves_notes_past_clip_end(cx: &mut TestAppContext) {
    start(cx, "ghost-push-extend");
    let notes = [
        (0, QUARTER as u32),
        (QUARTER, QUARTER as u32),
        (2 * QUARTER, QUARTER as u32),
        (3 * QUARTER, QUARTER as u32),
    ];
    let mut lead = plain_track("Lead");
    lead.insert_clip(clip_with(0, BAR, &notes)).unwrap();
    let (handle, view) = open(cx, project(vec![lead]));
    set_cursor(cx, handle, &view, 3 * QUARTER);
    event(cx, handle, &view, ModeEvent::Enter(Mode::Step));
    let ghost = ghost_span(cx, &view);
    let scene_ghost = arr(cx, &view).scene().ghost;
    // 실제로 확정하면 클립이 한 마디 늘어난다(밀린 마지막 노트가 마디 2로 간다)
    press(cx, handle, "c enter");
    assert_eq!(
        first_clip_span(cx, &view),
        (0, 2 * BAR),
        "확정이 클립을 한 마디 늘린다"
    );
    assert_eq!(
        ghost,
        Some((BAR, 2 * BAR, false)),
        "늘어날 구간 [1마디, 2마디)가 고스트여야 한다(장면 고스트 {scene_ghost:?})"
    );
}

/// 대조: 뒤 노트가 없고 쓸 노트만 클립 끝을 넘으면 `ExtendClip`이라 고스트가 있고, 확정 결과와 같다.
#[gpui_kit::test]
fn step_ghost_inside_clip_overrun_without_push_matches_commit(cx: &mut TestAppContext) {
    start(cx, "ghost-overrun");
    let mut lead = plain_track("Lead");
    lead.insert_clip(clip_with(0, BAR, &[(0, 240)])).unwrap();
    let (handle, view) = open(cx, project(vec![lead]));
    set_cursor(cx, handle, &view, 3 * QUARTER + 480);
    event(cx, handle, &view, ModeEvent::Enter(Mode::Step));
    let ghost = ghost_span(cx, &view);
    assert_eq!(ghost, Some((BAR, 2 * BAR, false)));
    assert!(arr(cx, &view).scene().ghost.is_some());
    press(cx, handle, "c enter");
    assert_eq!(first_clip_span(cx, &view), (0, 2 * BAR));
}

/// 클립 끝 이어 쓰기가 다음 클립 시작에서 잘리는 경우: 고스트 끝 = 다음 클립 시작 = 확정 뒤 클립 끝.
#[gpui_kit::test]
fn step_ghost_extension_clipped_by_next_clip_matches_commit(cx: &mut TestAppContext) {
    start(cx, "ghost-extend-clipped");
    let mut lead = plain_track("Lead");
    lead.insert_clip(clip_with(0, BAR, &[(0, 240)])).unwrap();
    lead.insert_clip(clip_with(BAR + 2 * QUARTER, BAR, &[(0, 240)]))
        .unwrap();
    let (handle, view) = open(cx, project(vec![lead]));
    set_cursor(cx, handle, &view, BAR);
    event(cx, handle, &view, ModeEvent::Enter(Mode::Step));
    let ghost = ghost_span(cx, &view);
    assert_eq!(ghost, Some((BAR, BAR + 2 * QUARTER, false)));
    press(cx, handle, "c enter");
    assert_eq!(first_clip_span(cx, &view), (0, BAR + 2 * QUARTER));
}

// ---------- 시도 5. 막힌 고스트의 포화 덧셈(리뷰 1 지적 1 대응) ----------

/// 커서가 정확히 `u64::MAX`, 박자표 7/8. 그리고 u64 끝에 닿는 클립의 끝에서 이어 쓰기(넘침 → 막힘).
#[gpui_kit::test]
fn blocked_ghost_at_u64_max_with_odd_meter_stays_ordered(cx: &mut TestAppContext) {
    start(cx, "ghost-max");
    let mut p = project(vec![plain_track("Lead")]);
    *p.meter_map_mut() = MeterMap::new(TimeSignature::new(7, 8).unwrap());
    let (handle, view) = open(cx, p);
    set_cursor(cx, handle, &view, u64::MAX);
    event(cx, handle, &view, ModeEvent::Enter(Mode::Step));
    let (s, e, blocked) = ghost_span(cx, &view).expect("막힌 고스트");
    assert!(blocked);
    assert!(e >= s, "{s} {e}");
    assert_eq!(e, u64::MAX, "마디 끝이 넘치면 u64 끝에서 멈춘다");
    if let Some(g) = arr(cx, &view).scene().ghost {
        assert!(g.rect.w.is_finite() && g.rect.w >= 1.0, "{g:?}");
    }

    let mut lead = plain_track("Lead");
    let len = 2 * BAR;
    lead.insert_clip(clip_with(u64::MAX - len - 10, len, &[(0, 240)]))
        .unwrap();
    let (handle, view) = open(cx, project(vec![lead]));
    set_cursor(cx, handle, &view, u64::MAX - 10);
    event(cx, handle, &view, ModeEvent::Enter(Mode::Step));
    let (s, e, blocked) = ghost_span(cx, &view).expect("넘치면 막힘");
    assert!(blocked && e >= s, "{s} {e} {blocked}");
    let _ = arr(cx, &view).scene();
}

// ---------- 시도 6. 마디 중간 시작 클립의 첫 마디 가사(리뷰 1 제안 1 대응) ----------

fn lyric_clip(start: u64, len: u64, notes: &[(u64, &str)]) -> Clip {
    let mut c = Clip::new(Tick::new(start), len).unwrap();
    for &(s, l) in notes {
        c.insert_note(note(s, 240, 60).with_lyric(l)).unwrap();
    }
    c
}

/// 4/4에서 셋째 박(1920)에 시작하는 클립, 박자표가 마디 중간 2880에서 3/4로 바뀐다(SMF 짧은 마디). 「그 마디 끝」은
/// 박자표 맵의 다음 마디 시작 2880이다. 장면의 마디 선과 같은 자리에서 끊겨야 한다. 다음 마디 시작에 정확히 놓인
/// 노트는 빠지고 바로 앞 틱의 노트는 든다.
#[test]
fn first_bar_lyric_stops_at_mid_bar_meter_change_and_matches_bar_line() {
    let meter = MeterMap::from_changes(
        TimeSignature::new(4, 4).unwrap(),
        [(Tick::new(2880), TimeSignature::new(3, 4).unwrap())],
    );
    let c = lyric_clip(1920, 2 * BAR, &[(0, "가"), (959, "나"), (960, "다")]);
    assert_eq!(scene::first_bar_lyric(&c, &meter).as_deref(), Some("가 나"));
    // 변화점에서 시작하는 클립: 3/4 한 마디(2880) 전부
    let c = lyric_clip(2880, 2 * BAR, &[(0, "라"), (2879, "마"), (2880, "바")]);
    assert_eq!(scene::first_bar_lyric(&c, &meter).as_deref(), Some("라 마"));
    // 3/4 구간의 마디 중간(2880 + 960)에서 시작: 그 마디 끝 5760까지 1920틱
    let c = lyric_clip(3840, BAR, &[(0, "사"), (1919, "아"), (1920, "자")]);
    assert_eq!(scene::first_bar_lyric(&c, &meter).as_deref(), Some("사 아"));
    // 장면의 마디 선이 같은 자리(2880, 5760)
    let mut p = project(vec![plain_track("T")]);
    *p.meter_map_mut() = meter;
    let sel = ClipSelection::default();
    let mut out = Scene::default();
    scene::build(
        &SceneInput {
            project: &p,
            current_track: None,
            cursor: Tick::ZERO,
            step_ticks: QUARTER,
            selection: &sel,
            ghost: None,
            playhead: None,
            viewport: Viewport {
                first_tick: 0.0,
                px_per_tick: 0.1,
                width: 1000.0,
                first_row: 0.0,
                row_height: 28.0,
                height: 100.0,
            },
        },
        &mut out,
    );
    let bars: Vec<u64> = out
        .lines
        .iter()
        .filter(|l| l.kind == scene::LineKind::Bar)
        .map(|l| l.tick.get())
        .take(3)
        .collect();
    assert_eq!(bars, vec![0, 2880, 5760]);
}

/// u64 끝 근처에서 시작하는 클립: 다음 마디 시작이 넘치면(`bar_start` = `None`) 클립의 노트 전부를 첫 마디로 본다.
/// 패닉 없이 끝나는지만 본다.
#[test]
fn first_bar_lyric_near_u64_end_does_not_panic() {
    let meter = MeterMap::default();
    let c = lyric_clip(u64::MAX - 500, 400, &[(0, "끝"), (100, "말")]);
    let got = scene::first_bar_lyric(&c, &meter);
    assert!(got.is_some());
}

// ---------- 시도 7. 조합 중 트랙을 바꾸면 고스트가 어느 행에 그려지나 ----------

/// 조합(옥타브 대기) 중 `tab`. `next_step_write`는 조합의 트랙을 쓰고 장면은 고스트를 현재 트랙 행에
/// 그린다(scene.rs:111-129). 조합이 남은 채 현재 트랙만 바뀌면 고스트가 엉뚱한 행에 그려진다. 실행해 보니 Step의
/// `tab`은 조합을 먼저 확정하고(커서가 트랙 0의 새 클립 안으로 전진) 현재 트랙도 0 그대로라 둘이 갈리지 않는다.
#[gpui_kit::test]
fn composing_then_tab_does_not_split_write_track_and_ghost_row(cx: &mut TestAppContext) {
    start(cx, "compose-tab");
    let mut t1 = plain_track("T1");
    t1.insert_clip(clip_with(0, 4 * BAR, &[(0, 240)])).unwrap();
    let (handle, view) = open(cx, project(vec![plain_track("T0"), t1]));
    set_cursor(cx, handle, &view, 2 * BAR);
    event(cx, handle, &view, ModeEvent::Enter(Mode::Step));
    assert_eq!(ghost_span(cx, &view), Some((2 * BAR, 3 * BAR, false)));
    press(cx, handle, "c");
    let composing = cx.read(|cx| view.read(cx).step_status().composing);
    assert_eq!(composing.as_deref(), Some("c_"));
    press(cx, handle, "tab");
    let still = cx.read(|cx| view.read(cx).step_status().composing);
    let row = current_index(cx, &view);
    assert!(
        still.is_none() || row == Some(0),
        "조합 {still:?}이 트랙 0에 남은 채 현재 행이 {row:?}"
    );
    // 확정된 노트가 만든 새 클립 안이라 고스트는 없다
    assert_eq!(ghost_span(cx, &view), None);
}
