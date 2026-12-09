//! S4-T1a 적대적 리뷰 1회차의 깨뜨리기 시험(`docs/reports/s4-t1a/review-1.md`). 도우미는
//! `tests/arrangement_ui.rs`와 같은 짜임이다.
#![allow(clippy::cast_precision_loss)]

use std::path::PathBuf;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::actions::{track as track_actions, view as view_actions};
use keyscore_app::arrangement::scene::{Scene, SceneInput, build};
use keyscore_app::arrangement::{ClipSelection, Viewport, first_bar_lyrics};
use keyscore_app::mode::View;
use keyscore_app::window::ProjectWindow;
use keyscore_app::{init, open_project_window};
use keyscore_core::{Channel, Clip, Note, Pitch, Project, Tick, Track, TrackColor, Velocity};

const QUARTER: u64 = 960;
const BAR: u64 = QUARTER * 4;

fn start(cx: &mut TestAppContext, name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ks-rv-s4t1a-{}-{name}", std::process::id()));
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

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, action: impl gpui_kit::Action) {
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

fn track(i: usize) -> Track {
    Track::new(
        format!("T{i}"),
        Channel::new(u8::try_from(i % 16 + 1).unwrap()).unwrap(),
        TrackColor::new(u8::try_from(i % 12).unwrap()).unwrap(),
    )
}

/// 트랙 `n`개, 첫 트랙에 [0, 2마디) 클립 하나.
fn project(n: usize) -> Project {
    let mut p = Project::new();
    for i in 0..n {
        let mut t = track(i);
        if i == 0 {
            t.insert_clip(Clip::new(Tick::ZERO, 2 * BAR).unwrap())
                .unwrap();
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
    (handle, view)
}

fn scene(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Scene {
    cx.read(|cx| view.read(cx).arrangement().scene())
}

fn cursor(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Option<(usize, u64)> {
    cx.read(|cx| view.read(cx).arrangement_cursor(cx))
        .map(|(r, t)| (r, t.get()))
}

// ---------- 시도 1. 피아노롤에서 멀리 옮긴 커서로 `v`: 배치 뷰가 커서를 보이는가 ----------

/// 피아노롤은 배치 뷰에서 바뀐 커서를 들어올 때 보이게 한다(`entered_piano_roll`). 반대 방향(피아노롤에서
/// 움직이고 `v`로 배치 뷰)은 따라가는 길이 없다.
#[gpui_kit::test]
fn brk_cursor_moved_in_piano_roll_is_visible_after_v(cx: &mut TestAppContext) {
    let (handle, view) = open(cx, "v-follow", project(3));
    press(cx, handle, "v");
    assert_eq!(
        cx.read(|cx| view.read(cx).mode_state().view()),
        View::PianoRoll
    );
    for _ in 0..40 {
        press(cx, handle, "ctrl-l");
    }
    press(cx, handle, "v");
    assert_eq!(
        cx.read(|cx| view.read(cx).mode_state().view()),
        View::Arrangement
    );
    assert_eq!(cursor(cx, &view), Some((0, 40 * BAR)));
    let s = scene(cx, &view);
    let vp = cx.read(|cx| view.read(cx).arrangement().viewport());
    assert!(
        s.cursor.is_some(),
        "배치 뷰로 돌아오면 커서 막대가 보여야 한다: {vp:?}"
    );
}

// ---------- 시도 2. 마지막 트랙 아래에 새 트랙: 커서 줄이 보이는가 ----------

/// `ensure_visible`의 줄 한계(`clamp_rows`)는 마지막으로 그린 트랙 수(`rows`)를 쓴다. 트랙이 늘어난 직후
/// 따라가기는 낡은 수로 잘리고, 다음 그리기의 `set_size`는 다시 따라가지 않는다.
#[gpui_kit::test]
fn brk_new_track_below_last_row_is_followed(cx: &mut TestAppContext) {
    let (handle, view) = open(cx, "new-track", project(60));
    press(cx, handle, "ctrl-j");
    assert_eq!(cursor(cx, &view).map(|c| c.0), Some(59));
    assert!(
        scene(cx, &view).cursor_row.is_some(),
        "맨 아래 트랙은 보인다"
    );
    run(cx, handle, track_actions::New);
    assert_eq!(
        cursor(cx, &view).map(|c| c.0),
        Some(60),
        "새 트랙이 현재 트랙"
    );
    let vp = cx.read(|cx| view.read(cx).arrangement().viewport());
    assert!(
        scene(cx, &view).cursor_row.is_some(),
        "새 현재 트랙 줄이 보여야 한다: {vp:?}"
    );
}

// ---------- 시도 3. 줄바꿈이 든 클립 이름·가사 ----------

/// 클립 이름과 가사는 파일(.ksq)·SMF에서 임의 문자열로 들어온다. `shape_line`은 줄바꿈을 받지 않는다(gpui-pre
/// `text_system.rs` `debug_assert!`).
#[gpui_kit::test]
fn brk_newline_in_clip_name_or_lyric_paints(cx: &mut TestAppContext) {
    let mut p = Project::new();
    let mut t = track(0);
    let mut c = Clip::new(Tick::ZERO, 2 * BAR).unwrap();
    c.set_name("Verse\nTwo");
    c.insert_note(note(0, "반\n짝")).unwrap();
    t.insert_clip(c).unwrap();
    p.push_track(t).unwrap();
    let (_handle, view) = open(cx, "newline", p);
    let labels = cx.read(|cx| view.read(cx).arrangement().painted_labels());
    assert_eq!(labels.len(), 2, "{labels:?}");
}

// ---------- 시도 4. 트랙이 없는 프로젝트 ----------

#[gpui_kit::test]
fn brk_no_tracks_keys_zoom_click_do_not_panic(cx: &mut TestAppContext) {
    let (handle, view) = open(cx, "empty", Project::new());
    assert_eq!(cursor(cx, &view), None);
    press(
        cx,
        handle,
        "h l j k ctrl-h ctrl-l ctrl-j ctrl-k cmd-a escape",
    );
    run(cx, handle, view_actions::ZoomIn);
    run(cx, handle, view_actions::CenterCursor);
    run(cx, handle, view_actions::ZoomReset);
    assert_eq!(cursor(cx, &view), None);
    assert!(cx.read(|cx| view.read(cx).clip_selection().is_empty()));
    assert!(!cx.read(|cx| view.read(cx).mode_state().has_selection()));
    let s = scene(cx, &view);
    assert!(s.rows.is_empty() && s.clips.is_empty() && s.cursor.is_none());
}

// ---------- 시도 5. 선택 + 트랙 하나 남기고 모두 undo ----------

/// `Cmd+A` 뒤 클립이 든 트랙을 지우면 선택이 비고 FSM도 `Selection`을 벗는다.
#[gpui_kit::test]
fn brk_select_all_then_delete_only_clip_track_clears_fsm(cx: &mut TestAppContext) {
    let (handle, view) = open(cx, "sel-del", project(2));
    press(cx, handle, "cmd-a");
    assert!(cx.read(|cx| view.read(cx).mode_state().has_selection()));
    run(cx, handle, track_actions::Delete);
    assert!(cx.read(|cx| view.read(cx).clip_selection().is_empty()));
    assert!(!cx.read(|cx| view.read(cx).mode_state().has_selection()));
    // undo로 트랙이 돌아와도 선택은 되살아나지 않는다(FSM과 실제 선택이 같다)
    press(cx, handle, "cmd-z");
    let has = cx.read(|cx| view.read(cx).mode_state().has_selection());
    let empty = cx.read(|cx| view.read(cx).clip_selection().is_empty());
    assert_eq!(has, !empty);
}

// ---------- 시도 6. 다바이트 가사 자르기(단위) ----------

#[test]
fn brk_first_bar_lyrics_multibyte_truncates_on_char_boundary() {
    let mut c = Clip::new(Tick::ZERO, BAR).unwrap();
    c.insert_note(note(0, &"가".repeat(70))).unwrap();
    c.insert_note(note(QUARTER, "끝")).unwrap();
    let text = first_bar_lyrics(&c, &keyscore_core::MeterMap::default());
    assert_eq!(text.chars().count(), 64);
    assert!(text.chars().all(|ch| ch == '가'));
}

// ---------- 시도 7. 아주 큰 틱의 뷰포트(단위) ----------

#[test]
fn brk_scene_at_huge_first_tick_terminates() {
    let p = project(2);
    let mut out = Scene::default();
    let vp = Viewport {
        first_tick: (u64::MAX - 10 * BAR) as f64,
        px_per_tick: 0.025,
        width: 1600.0,
        first_row: 0.0,
        row_height: 40.0,
        height: 400.0,
    };
    let selection = ClipSelection::default();
    build(
        &SceneInput {
            tracks: p.tracks(),
            meter: p.meter_map(),
            cursor: Some((0, Tick::new(u64::MAX - BAR))),
            selection: &selection,
            playhead: None,
            viewport: vp,
        },
        &mut out,
    );
    assert!(out.clips.is_empty());
    assert!(out.lines.len() < 1000);
}
