//! S4-T3 적대적 리뷰 1회차(`docs/reports/s4-t3/review-1.md`). `brk_`는 결함 재현(지금 실패), `rev_`는 깨지지
//! 않은 경계 고정. 도우미는 `tests/track_management.rs`를 본떴다.

mod support;
use support::OpenNow as _;

use std::time::Duration;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Action, AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::actions::track;
use keyscore_app::app_state::AppSettings;
use keyscore_app::keymap::{self, Preset};
use keyscore_app::mode::{Mode, ModeEvent, View};
use keyscore_app::pianoroll::Cursor;
use keyscore_app::window::ProjectWindow;
use keyscore_app::{init, open_project_window};
use keyscore_core::{
    Channel, Clip, Note, Pitch, Project, Tick, Track, TrackColor, TrackId, Velocity,
};

const BAR: u64 = 3840;
const C4: u8 = 60;

// ---------- 도우미 ----------

fn start(cx: &mut TestAppContext, name: &str) {
    let dir = std::env::temp_dir().join(format!("ks-s4t3r1-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| {
        init(cx, dir.join("settings.json"));
        // 사람의 클립보드를 덮지 않는다
        keyscore_app::clipboard::use_named_pasteboard(cx, &format!("ks-s4t3r1-{name}"));
    });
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

/// 트랙마다 (채널, 클립들의 (시작, 길이, 노트들의 (클립 안 시작, 길이, 음높이))).
type ClipSpec<'a> = (u64, u64, &'a [(u64, u32, u8)]);

fn project(tracks: &[(u8, &[ClipSpec])]) -> Project {
    let mut project = Project::new();
    for (i, (channel, clips)) in tracks.iter().enumerate() {
        let mut t = Track::new(
            format!("T{i}"),
            Channel::new(*channel).unwrap(),
            TrackColor::new(0).unwrap(),
        );
        for &(s, l, notes) in *clips {
            let mut clip = Clip::new(Tick::new(s), l).unwrap();
            for &(ns, nl, np) in notes {
                clip.insert_note(note(ns, nl, np)).unwrap();
            }
            t.insert_clip(clip).unwrap();
        }
        project.push_track(t).unwrap();
    }
    project
}

fn render(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .unwrap();
}

/// 창을 열고 미리듣기를 끈다. `piano_roll`이면 피아노롤 뷰로 둔다.
fn open(
    cx: &mut TestAppContext,
    p: Project,
    preset: Preset,
    piano_roll: bool,
) -> (AnyWindowHandle, Entity<ProjectWindow>) {
    let (handle, view) = cx.open_now(|cx| open_project_window(p, cx)).unwrap();
    cx.update_window(handle, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        AppSettings::update(cx, |s| s.preview.on_move = false);
        keymap::set_preset(cx, preset);
    });
    cx.run_until_parked();
    render(cx, handle);
    if piano_roll != (view_of(cx, &view) == View::PianoRoll) {
        event(cx, handle, &view, ModeEvent::ToggleView);
    }
    (handle, view)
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

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    for key in keys.split_whitespace() {
        cx.simulate_keystrokes(handle, key);
        cx.run_until_parked();
        render(cx, handle);
    }
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, action: impl Action) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_action(Box::new(action), cx);
    })
    .unwrap();
    cx.run_until_parked();
    render(cx, handle);
}

fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, id: impl Into<gpui_kit::ElementId>) {
    let id = id.into();
    cx.update_window(handle, |_, window, cx| window.click(id, cx))
        .unwrap();
    cx.run_until_parked();
    render(cx, handle);
}

fn wait(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    render(cx, handle);
}

fn view_of(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> View {
    cx.read(|cx| view.read(cx).mode_state().view())
}

fn doc(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Project {
    cx.read(|cx| view.read(cx).document().read(cx).project().clone())
}

fn cursor(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> (u64, u8) {
    let c = cx.read(|cx| view.read(cx).piano_roll().cursor());
    (c.tick.get(), c.pitch.get())
}

fn set_cursor(cx: &mut TestAppContext, view: &Entity<ProjectWindow>, tick: u64, pitch: u8) {
    cx.update(|cx| {
        view.read(cx).piano_roll().set_cursor(Cursor {
            tick: Tick::new(tick),
            pitch: Pitch::new(pitch).unwrap(),
        });
    });
}

fn current_index(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> usize {
    cx.read(|cx| {
        let this = view.read(cx);
        let id = this.current_track().unwrap();
        this.document().read(cx).project().track_index(id).unwrap()
    })
}

fn undo_len(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> usize {
    cx.read(|cx| view.read(cx).document().read(cx).undo_len())
}

/// 트랙 `index`의 모든 노트(절대 시작, 길이, 음높이), 정렬.
fn notes(
    cx: &mut TestAppContext,
    view: &Entity<ProjectWindow>,
    index: usize,
) -> Vec<(u64, u32, u8)> {
    let p = doc(cx, view);
    let mut out: Vec<_> = p.tracks()[index]
        .clips()
        .flat_map(|(_, c)| {
            let base = c.start().get();
            c.notes()
                .iter()
                .map(move |n| (base + n.start().get(), n.length(), n.pitch().get()))
                .collect::<Vec<_>>()
        })
        .collect();
    out.sort_unstable();
    out
}

fn track_id(cx: &mut TestAppContext, view: &Entity<ProjectWindow>, index: usize) -> TrackId {
    doc(cx, view).tracks()[index].id()
}

fn last_pitch(cx: &mut TestAppContext, view: &Entity<ProjectWindow>, index: usize) -> Option<u8> {
    let id = track_id(cx, view, index);
    cx.read(|cx| {
        view.read(cx)
            .document()
            .read(cx)
            .last_edited_pitch(id)
            .map(Pitch::get)
    })
}

fn mode(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Mode {
    cx.read(|cx| view.read(cx).mode_state().mode())
}

// ---------- 결함 재현 ----------

/// 빈 트랙(클립 없음)에 Step으로 넣은 첫 노트는 `InsertClip`로 들어가 「마지막 편집 음높이」로 세지 않는다.
/// 5.11 「입력을 시작하면 클립이 생긴다」 흐름 바로 뒤의 `Tab` 왕복이 C4로 떨어진다.
#[gpui_kit::test]
fn brk_step_first_note_on_empty_track_is_remembered(cx: &mut TestAppContext) {
    start(cx, "brk-step-empty");
    let (handle, view) = open(
        cx,
        project(&[(1, &[(0, BAR, &[(0, 960, 72)])]), (2, &[])]),
        Preset::Default,
        true,
    );
    set_cursor(cx, &view, 960, 72);
    press(cx, handle, "tab");
    assert_eq!(
        (current_index(cx, &view), cursor(cx, &view)),
        (1, (960, C4))
    );
    press(cx, handle, "enter");
    assert_eq!(mode(cx, &view), Mode::Step);
    // 음 키 `d`(커서 C4 기준 E)
    press(cx, handle, "d");
    wait(cx, handle);
    press(cx, handle, "escape");
    let written = notes(cx, &view, 1);
    assert_eq!(written.len(), 1, "Step이 노트 하나를 썼다(전제)");
    let pitch = written[0].2;
    assert_ne!(pitch, C4, "C4가 아닌 음이어야 시험이 뜻이 있다(전제)");
    assert_eq!(
        last_pitch(cx, &view, 1),
        Some(pitch),
        "Step으로 넣은 노트는 편집한 음높이다"
    );
    press(cx, handle, "shift-tab tab");
    assert_eq!(current_index(cx, &view), 1);
    assert_eq!(cursor(cx, &view).1, pitch, "Tab 왕복 뒤 마지막으로 넣은 음");
}

/// 5.11 표의 흐름 `Cmd+C` → `Tab` → `Cmd+V`에서 목적지에 클립이 없으면 붙여넣기가 `InsertClip`라 세지 않는다.
/// 같은 붙여넣기가 기존 클립 안이면 센다(`rev_paste_into_existing_clip_is_remembered`). 길에 따라 다르다.
#[gpui_kit::test]
fn brk_paste_outside_clip_is_remembered(cx: &mut TestAppContext) {
    start(cx, "brk-paste-outside");
    let (handle, view) = open(
        cx,
        project(&[
            (1, &[(0, 2 * BAR, &[(BAR, 480, 72), (BAR + 480, 480, 74)])]),
            (2, &[]),
        ]),
        Preset::Default,
        true,
    );
    set_cursor(cx, &view, BAR, 72);
    press(cx, handle, "b cmd-c tab cmd-v");
    assert_eq!(
        notes(cx, &view, 1),
        vec![(BAR, 480, 72), (BAR + 480, 480, 74)],
        "새 클립에 붙었다(전제)"
    );
    assert_eq!(
        last_pitch(cx, &view, 1),
        Some(74),
        "붙여 넣은 노트도 편집한 음높이다"
    );
}

// ---------- 경계 고정 ----------

#[gpui_kit::test]
fn rev_paste_into_existing_clip_is_remembered(cx: &mut TestAppContext) {
    start(cx, "rev-paste-inside");
    let (handle, view) = open(
        cx,
        project(&[
            (1, &[(0, 2 * BAR, &[(BAR, 480, 72), (BAR + 480, 480, 74)])]),
            (2, &[(0, 2 * BAR, &[])]),
        ]),
        Preset::Default,
        true,
    );
    set_cursor(cx, &view, BAR, 72);
    press(cx, handle, "b cmd-c tab cmd-v");
    assert_eq!(notes(cx, &view, 1).len(), 2, "붙었다(전제)");
    assert_eq!(last_pitch(cx, &view, 1), Some(74));
}

#[gpui_kit::test]
fn rev_tab_with_no_tracks_changes_nothing(cx: &mut TestAppContext) {
    start(cx, "rev-no-tracks");
    let (handle, view) = open(cx, Project::new(), Preset::Default, true);
    set_cursor(cx, &view, 960, 40);
    let undo = undo_len(cx, &view);
    press(cx, handle, "tab shift-tab");
    run(cx, handle, track::Next);
    run(cx, handle, track::Prev);
    assert_eq!(cursor(cx, &view), (960, 40));
    assert_eq!(undo_len(cx, &view), undo);
}

/// Step 모드의 `Tab`은 확정·전진이라 트랙을 바꾸지 않는다(5.11 표).
#[gpui_kit::test]
fn rev_tab_in_step_mode_keeps_track(cx: &mut TestAppContext) {
    start(cx, "rev-step-tab");
    let (handle, view) = open(
        cx,
        project(&[(1, &[(0, BAR, &[])]), (2, &[(0, BAR, &[])])]),
        Preset::Default,
        true,
    );
    set_cursor(cx, &view, 0, 50);
    press(cx, handle, "enter");
    assert_eq!(mode(cx, &view), Mode::Step);
    press(cx, handle, "tab");
    assert_eq!(
        current_index(cx, &view),
        0,
        "Step의 Tab은 트랙을 바꾸지 않는다"
    );
    assert_eq!(cursor(cx, &view).1, 50, "음높이도 그대로");
}

/// 트랙을 지우고 undo하면 같은 `TrackId`로 돌아와 기억도 살아 있다.
#[gpui_kit::test]
fn rev_delete_track_then_undo_keeps_last_pitch(cx: &mut TestAppContext) {
    start(cx, "rev-delete-undo");
    let (handle, view) = open(
        cx,
        project(&[
            (1, &[(0, 2 * BAR, &[(BAR, 960, 72)])]),
            (2, &[(0, 2 * BAR, &[])]),
        ]),
        Preset::Default,
        true,
    );
    set_cursor(cx, &view, BAR, 72);
    press(cx, handle, "+");
    run(cx, handle, track::Delete);
    press(cx, handle, "cmd-z");
    assert_eq!(doc(cx, &view).tracks().len(), 2, "돌아왔다(전제)");
    assert_eq!(last_pitch(cx, &view, 0), Some(73));
    click(cx, handle, "track-row-1");
    set_cursor(cx, &view, 480, 40);
    press(cx, handle, "shift-tab");
    assert_eq!(
        (current_index(cx, &view), cursor(cx, &view)),
        (0, (480, 73))
    );
}

/// 트랙 순서를 바꿔도 기억은 트랙을 따라간다(자리가 아니라 id).
#[gpui_kit::test]
fn rev_move_track_keeps_pitch_with_track(cx: &mut TestAppContext) {
    start(cx, "rev-move");
    let (handle, view) = open(
        cx,
        project(&[
            (1, &[(0, 2 * BAR, &[(BAR, 960, 72)])]),
            (2, &[(0, 2 * BAR, &[])]),
        ]),
        Preset::Default,
        true,
    );
    set_cursor(cx, &view, BAR, 72);
    press(cx, handle, "+");
    run(cx, handle, track::MoveDown);
    assert_eq!(current_index(cx, &view), 1, "현재 트랙이 따라갔다(전제)");
    press(cx, handle, "shift-tab");
    assert_eq!(cursor(cx, &view).1, C4, "자리 0에 온 트랙은 편집 없음");
    press(cx, handle, "tab");
    assert_eq!(cursor(cx, &view).1, 73);
}

/// 다른 포트의 트랙은 기본 가상 포트의 빈 채널 계산에 들지 않고, 손으로 고른 10번은 그대로 둔다.
#[test]
fn rev_lowest_free_channel_counts_only_same_port_and_keeps_manual_ten() {
    use keyscore_app::tracks::lowest_free_channel;
    use keyscore_core::OutputPort;
    let mut p = Project::new();
    let mut other = Track::new("ext", Channel::new(1).unwrap(), TrackColor::new(0).unwrap());
    other.set_port(OutputPort::Named("Ext".into()));
    p.push_track(other).unwrap();
    p.push_track(Track::new(
        "drums",
        Channel::new(10).unwrap(),
        TrackColor::new(0).unwrap(),
    ))
    .unwrap();
    assert_eq!(
        lowest_free_channel(&p, &OutputPort::Virtual).map(Channel::get),
        Some(1),
        "다른 포트의 1번은 비어 있는 것으로 본다"
    );
    assert_eq!(
        lowest_free_channel(&p, &OutputPort::Named("Ext".into())).map(Channel::get),
        Some(2)
    );
}

/// vim 비주얼 모드에서 `)`도 문서를 바꾸지 않고 트랙을 옮긴다.
#[gpui_kit::test]
fn rev_vim_paren_in_visual_mode_moves_track_without_edit(cx: &mut TestAppContext) {
    start(cx, "rev-vim-visual");
    let (handle, view) = open(
        cx,
        project(&[
            (1, &[(0, 2 * BAR, &[(BAR, 960, 72)])]),
            (2, &[(0, 2 * BAR, &[])]),
        ]),
        Preset::Vim,
        true,
    );
    set_cursor(cx, &view, BAR, 72);
    let undo = undo_len(cx, &view);
    press(cx, handle, "v )");
    assert_eq!(current_index(cx, &view), 1);
    assert_eq!(cursor(cx, &view), (BAR, C4));
    assert_eq!(undo_len(cx, &view), undo);
    assert_eq!(notes(cx, &view, 0), vec![(BAR, 960, 72)]);
}
