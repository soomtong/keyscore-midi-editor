//! S4-T3 트랙 관리와 `Tab` 트랙 이동(SEQ-7, SEQ-8, 5.8, 5.8.1, 5.11). 규칙은
//! `docs/decisions/2026-12-11-s4-t3-track-management.md`, 시험 목록은 `docs/reports/s4-t3/plan.md`.

mod support;
use support::OpenNow as _;

use std::time::Duration;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Action, AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::actions::track;
use keyscore_app::app_state::AppSettings;
use keyscore_app::document::ProjectDocument;
use keyscore_app::keymap::{self, Preset};
use keyscore_app::mode::{Mode, ModeEvent, View};
use keyscore_app::pianoroll::Cursor;
use keyscore_app::window::ProjectWindow;
use keyscore_app::{init, open_project_window};
use keyscore_core::{
    Channel, Clip, Edit, Note, Pitch, Project, Tick, Track, TrackColor, TrackId, Velocity,
};

const BAR: u64 = 3840;
const C4: u8 = 60;

// ---------- 도우미 ----------

fn start(cx: &mut TestAppContext, name: &str) {
    let dir = std::env::temp_dir().join(format!("ks-s4t3-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| {
        init(cx, dir.join("settings.json"));
        // 사람의 클립보드를 덮지 않는다
        keyscore_app::clipboard::use_named_pasteboard(cx, &format!("ks-s4t3-{name}"));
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

fn channels(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Vec<u8> {
    doc(cx, view)
        .tracks()
        .iter()
        .map(|t| t.channel().get())
        .collect()
}

fn names(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Vec<String> {
    doc(cx, view)
        .tracks()
        .iter()
        .map(|t| t.name().to_owned())
        .collect()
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

fn messages(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Vec<String> {
    cx.read(|cx| {
        view.read(cx)
            .messages()
            .iter()
            .map(ToString::to_string)
            .collect()
    })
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

// ---------- 1. 새 트랙의 채널(결정 1절) ----------

#[test]
fn lowest_free_channel_skips_drum_channel() {
    use keyscore_app::tracks::lowest_free_channel;
    use keyscore_core::OutputPort;
    let mut p = Project::new();
    for c in 1..=9 {
        p.push_track(Track::new(
            format!("{c}"),
            Channel::new(c).unwrap(),
            TrackColor::new(0).unwrap(),
        ))
        .unwrap();
    }
    assert_eq!(
        lowest_free_channel(&p, &OutputPort::Virtual).map(Channel::get),
        Some(11),
        "1–9가 차면 10을 건너뛰고 11"
    );
    for c in 11..=16 {
        p.push_track(Track::new(
            format!("{c}"),
            Channel::new(c).unwrap(),
            TrackColor::new(0).unwrap(),
        ))
        .unwrap();
    }
    assert_eq!(
        lowest_free_channel(&p, &OutputPort::Virtual),
        None,
        "10이 비어 있어도 자동 배정은 고르지 않는다"
    );
}

#[gpui_kit::test]
fn new_tracks_skip_channel_ten(cx: &mut TestAppContext) {
    start(cx, "skip-ten");
    let (handle, view) = open(cx, Project::new(), Preset::Default, false);
    for _ in 0..10 {
        press(cx, handle, "cmd-t");
    }
    assert_eq!(channels(cx, &view), [1, 2, 3, 4, 5, 6, 7, 8, 9, 11]);
    assert_eq!(current_index(cx, &view), 9, "새 트랙이 현재 트랙");
}

#[gpui_kit::test]
fn new_track_after_fifteen_shares_channel_one_with_warning(cx: &mut TestAppContext) {
    start(cx, "sixteenth");
    let (handle, view) = open(cx, Project::new(), Preset::Default, false);
    for _ in 0..15 {
        run(cx, handle, track::New);
    }
    let mut expected: Vec<u8> = (1..=9).chain(11..=16).collect();
    assert_eq!(channels(cx, &view), expected);
    let before = messages(cx, &view).len();
    run(cx, handle, track::New);
    expected.push(1);
    assert_eq!(channels(cx, &view), expected);
    let after = messages(cx, &view);
    assert!(after.len() > before, "{after:?}");
    assert!(after.last().unwrap().contains("포트"), "{after:?}");
}

// ---------- 2. 마지막 편집 음높이(결정 3절 1–2) ----------

#[test]
fn last_edited_pitch_follows_note_edits() {
    let mut doc = ProjectDocument::new(project(&[
        (1, &[(0, BAR, &[(0, 240, 64)])]),
        (2, &[(0, BAR, &[])]),
    ]))
    .unwrap();
    let ids: Vec<TrackId> = doc.project().tracks().iter().map(Track::id).collect();
    let clip = |doc: &ProjectDocument, t: usize| {
        doc.project().tracks()[t]
            .clips()
            .next()
            .map(|(id, _)| id)
            .unwrap()
    };
    // 파일을 연 직후에는 없다
    assert_eq!(doc.last_edited_pitch(ids[0]), None);
    assert_eq!(doc.last_edited_pitch(ids[1]), None);

    // 넣기
    let c1 = clip(&doc, 1);
    doc.apply(vec![Edit::InsertNote {
        track: ids[1],
        clip: c1,
        note: note(0, 240, 67),
    }])
    .unwrap();
    assert_eq!(doc.last_edited_pitch(ids[1]).map(Pitch::get), Some(67));
    assert_eq!(
        doc.last_edited_pitch(ids[0]),
        None,
        "다른 트랙과 섞이지 않는다"
    );

    // 바꾸기(조옮김)
    let c0 = clip(&doc, 0);
    doc.apply(vec![Edit::ReplaceNote {
        track: ids[0],
        clip: c0,
        from: note(0, 240, 64),
        to: note(0, 240, 65),
    }])
    .unwrap();
    assert_eq!(doc.last_edited_pitch(ids[0]).map(Pitch::get), Some(65));

    // 한 편집 목록 안에서는 마지막 노트
    doc.apply(vec![
        Edit::InsertNote {
            track: ids[1],
            clip: c1,
            note: note(480, 240, 70),
        },
        Edit::InsertNote {
            track: ids[1],
            clip: c1,
            note: note(960, 240, 59),
        },
    ])
    .unwrap();
    assert_eq!(doc.last_edited_pitch(ids[1]).map(Pitch::get), Some(59));

    // 여러 노트 바꾸기: 목록의 마지막 노트
    doc.apply_coalesced(
        vec![Edit::ReplaceNotes {
            track: ids[1],
            clip: c1,
            length: BAR,
            pairs: vec![
                (note(0, 240, 67), note(0, 240, 68)),
                (note(480, 240, 70), note(480, 240, 71)),
            ],
        }],
        1,
    )
    .unwrap();
    assert_eq!(doc.last_edited_pitch(ids[1]).map(Pitch::get), Some(71));

    // 지우기는 세지 않는다
    doc.apply(vec![Edit::RemoveNote {
        track: ids[1],
        clip: c1,
        note: note(960, 240, 59),
    }])
    .unwrap();
    assert_eq!(doc.last_edited_pitch(ids[1]).map(Pitch::get), Some(71));

    // 실패한 편집은 바꾸지 않는다(같은 자리 같은 음 겹침이 아니라 없는 노트 바꾸기)
    let failed = doc.apply(vec![Edit::ReplaceNote {
        track: ids[0],
        clip: c0,
        from: note(3000, 10, 1),
        to: note(0, 240, 100),
    }]);
    assert!(failed.is_err());
    assert_eq!(doc.last_edited_pitch(ids[0]).map(Pitch::get), Some(65));

    // undo는 기억을 되돌리지 않는다
    doc.undo().unwrap();
    assert_eq!(doc.last_edited_pitch(ids[1]).map(Pitch::get), Some(71));
}

// ---------- 3. `Tab`의 시간·음높이(5.11, 결정 3절) ----------

fn two_tracks() -> Project {
    project(&[
        (1, &[(0, 2 * BAR, &[(BAR, 960, 72)])]),
        (2, &[(0, 2 * BAR, &[])]),
        (3, &[(0, 2 * BAR, &[])]),
    ])
}

#[gpui_kit::test]
fn tab_keeps_tick_and_moves_pitch_to_last_edited_or_c4(cx: &mut TestAppContext) {
    start(cx, "tab-pitch");
    let (handle, view) = open(cx, two_tracks(), Preset::Default, true);
    set_cursor(cx, &view, BAR, 72);
    press(cx, handle, "+");
    assert_eq!(notes(cx, &view, 0), vec![(BAR, 960, 73)], "조옮김(전제)");
    set_cursor(cx, &view, BAR + 480, 50);
    let undo = undo_len(cx, &view);

    press(cx, handle, "tab");
    assert_eq!(current_index(cx, &view), 1);
    assert_eq!(cursor(cx, &view), (BAR + 480, C4), "편집이 없는 트랙은 C4");

    press(cx, handle, "shift-tab");
    assert_eq!(current_index(cx, &view), 0);
    assert_eq!(
        cursor(cx, &view),
        (BAR + 480, 73),
        "마지막으로 편집한 음높이(조옮김한 뒤의 음)"
    );
    assert_eq!(undo_len(cx, &view), undo, "Tab은 문서를 바꾸지 않는다");
}

#[gpui_kit::test]
fn tab_scrolls_piano_roll_to_moved_pitch(cx: &mut TestAppContext) {
    start(cx, "tab-scroll");
    let (handle, view) = open(
        cx,
        project(&[
            (1, &[(0, BAR, &[(0, 960, 126)])]),
            (2, &[(0, BAR, &[(0, 960, 1)])]),
        ]),
        Preset::Default,
        true,
    );
    // 두 트랙의 양 끝 음을 조옮김해 둔다(뷰포트가 한 번에 담지 못하는 거리)
    set_cursor(cx, &view, 0, 126);
    press(cx, handle, "+");
    press(cx, handle, "tab");
    set_cursor(cx, &view, 0, 1);
    press(cx, handle, "+");
    assert_eq!(
        (notes(cx, &view, 0), notes(cx, &view, 1)),
        (vec![(0, 960, 127)], vec![(0, 960, 2)]),
        "조옮김(전제)"
    );
    cx.update(|cx| view.read(cx).piano_roll().ensure_cursor_visible());
    press(cx, handle, "shift-tab");
    assert_eq!(cursor(cx, &view).1, 127);
    assert!(row_visible(cx, &view, 127), "옮긴 음높이 행이 보인다");
    press(cx, handle, "tab");
    assert_eq!(cursor(cx, &view).1, 2);
    assert!(row_visible(cx, &view, 2), "옮긴 음높이 행이 보인다");
}

fn row_visible(cx: &mut TestAppContext, view: &Entity<ProjectWindow>, pitch: u8) -> bool {
    use keyscore_app::pianoroll::Viewport;
    let vp = cx.read(|cx| view.read(cx).piano_roll().viewport());
    let row = Viewport::row_of(Pitch::new(pitch).unwrap());
    row >= vp.first_row && row + 1.0 <= vp.first_row + vp.rows_visible()
}

#[gpui_kit::test]
fn tab_at_last_track_changes_nothing(cx: &mut TestAppContext) {
    start(cx, "tab-end");
    let (handle, view) = open(cx, two_tracks(), Preset::Default, true);
    press(cx, handle, "tab tab");
    assert_eq!(current_index(cx, &view), 2);
    set_cursor(cx, &view, 960, 40);
    press(cx, handle, "tab");
    assert_eq!(current_index(cx, &view), 2);
    assert_eq!(cursor(cx, &view), (960, 40), "끝에서는 음높이도 그대로");
    press(cx, handle, "shift-tab shift-tab");
    set_cursor(cx, &view, 960, 40);
    press(cx, handle, "shift-tab");
    assert_eq!(current_index(cx, &view), 0);
    assert_eq!(cursor(cx, &view), (960, 40));
}

#[gpui_kit::test]
fn other_track_changes_keep_cursor_pitch(cx: &mut TestAppContext) {
    start(cx, "other-changes");
    let (handle, view) = open(cx, two_tracks(), Preset::Default, true);
    set_cursor(cx, &view, 960, 40);
    press(cx, handle, "cmd-down");
    assert_eq!(current_index(cx, &view), 2);
    assert_eq!(
        cursor(cx, &view),
        (960, 40),
        "Cmd+↓은 음높이를 바꾸지 않는다"
    );
    click(cx, handle, "track-row-1");
    assert_eq!(current_index(cx, &view), 1);
    assert_eq!(cursor(cx, &view), (960, 40), "트랙 목록 클릭도 그대로");
}

#[gpui_kit::test]
fn vim_parens_are_tab_aliases(cx: &mut TestAppContext) {
    start(cx, "vim-parens");
    let (handle, view) = open(cx, two_tracks(), Preset::Vim, true);
    set_cursor(cx, &view, BAR, 72);
    // vim에서 조옮김은 `+`(= `Alt+k` 별칭)
    press(cx, handle, "+");
    assert_eq!(notes(cx, &view, 0), vec![(BAR, 960, 73)], "조옮김(전제)");
    set_cursor(cx, &view, 480, 50);
    press(cx, handle, ")");
    assert_eq!(
        (current_index(cx, &view), cursor(cx, &view)),
        (1, (480, C4))
    );
    press(cx, handle, "(");
    assert_eq!(
        (current_index(cx, &view), cursor(cx, &view)),
        (0, (480, 73))
    );
}

#[gpui_kit::test]
fn tab_in_arrangement_moves_pitch_too(cx: &mut TestAppContext) {
    start(cx, "tab-arrangement");
    let (handle, view) = open(cx, two_tracks(), Preset::Default, true);
    set_cursor(cx, &view, BAR, 72);
    press(cx, handle, "+");
    press(cx, handle, "tab");
    assert_eq!(cursor(cx, &view).1, C4);
    press(cx, handle, "v");
    assert_eq!(view_of(cx, &view), View::Arrangement);
    let tick = cursor(cx, &view).0;
    press(cx, handle, "shift-tab");
    assert_eq!(current_index(cx, &view), 0);
    assert_eq!(
        cursor(cx, &view),
        (tick, 73),
        "배치 뷰에서도 시간 그대로, 음높이 옮김"
    );
    press(cx, handle, "v");
    assert_eq!(view_of(cx, &view), View::PianoRoll);
    assert_eq!(cursor(cx, &view).1, 73);
}

// ---------- 4. 목적지에 클립이 없을 때(결정 4절) ----------

#[gpui_kit::test]
fn tab_to_track_without_clip_stays_in_view_and_step_creates_clip(cx: &mut TestAppContext) {
    start(cx, "tab-no-clip");
    let (handle, view) = open(
        cx,
        project(&[(1, &[(0, BAR, &[(0, 960, 72)])]), (2, &[])]),
        Preset::Default,
        true,
    );
    set_cursor(cx, &view, 960, 72);
    press(cx, handle, "tab");
    assert_eq!(current_index(cx, &view), 1);
    assert_eq!(view_of(cx, &view), View::PianoRoll, "뷰를 바꾸지 않는다");
    assert_eq!(cursor(cx, &view), (960, C4));
    // Step 입력을 시작하면 마디 단위 클립이 생긴다(5.10)
    press(cx, handle, "enter");
    assert_eq!(cx.read(|cx| view.read(cx).mode_state().mode()), Mode::Step);
    press(cx, handle, "a");
    wait(cx, handle);
    press(cx, handle, "escape");
    let p = doc(cx, &view);
    let clips: Vec<(u64, u64)> = p.tracks()[1]
        .clips()
        .map(|(_, c)| (c.start().get(), c.length()))
        .collect();
    assert_eq!(clips, vec![(0, BAR)]);
    assert_eq!(notes(cx, &view, 1).len(), 1);
    assert_eq!(notes(cx, &view, 1)[0].0, 960);
}

// ---------- 5. 선택이 있을 때(5.11 표, 결정 5절) ----------

#[gpui_kit::test]
fn copy_tab_paste_lands_at_same_tick_on_next_track(cx: &mut TestAppContext) {
    start(cx, "copy-tab-paste");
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
    press(cx, handle, "b");
    let selected = cx.read(|cx| view.read(cx).piano_roll().selection().len());
    assert_eq!(selected, 2, "현재 마디 선택(전제)");
    press(cx, handle, "cmd-c tab");
    assert_eq!(current_index(cx, &view), 1);
    assert_eq!(
        cx.read(|cx| view.read(cx).piano_roll().selection().len()),
        2,
        "Tab은 선택을 지우지 않는다"
    );
    press(cx, handle, "cmd-v");
    assert_eq!(
        notes(cx, &view, 1),
        vec![(BAR, 480, 72), (BAR + 480, 480, 74)],
        "같은 틱에 붙는다"
    );
}

// ---------- 6. 뮤트·솔로·순서·삭제(5.8, 7.6) ----------

#[gpui_kit::test]
fn mute_solo_move_delete_keys(cx: &mut TestAppContext) {
    start(cx, "mute-solo");
    let (handle, view) = open(cx, two_tracks(), Preset::Default, true);
    let undo = undo_len(cx, &view);
    press(cx, handle, "m");
    assert!(doc(cx, &view).tracks()[0].mute());
    press(cx, handle, "o");
    assert!(doc(cx, &view).tracks()[0].solo());
    press(cx, handle, "m o");
    assert!(!doc(cx, &view).tracks()[0].mute() && !doc(cx, &view).tracks()[0].solo());
    assert_eq!(undo_len(cx, &view), undo + 4, "토글마다 undo 한 단위");

    // 순서 바꾸기는 현재 트랙을 따라간다
    run(cx, handle, track::MoveDown);
    assert_eq!(names(cx, &view), ["T1", "T0", "T2"]);
    assert_eq!(current_index(cx, &view), 1);
    run(cx, handle, track::MoveUp);
    assert_eq!(names(cx, &view), ["T0", "T1", "T2"]);
    assert_eq!(undo_len(cx, &view), undo + 6, "순서 바꾸기도 한 단위");

    // 삭제는 한 단위이고 undo로 클립·노트까지 돌아온다
    run(cx, handle, track::Delete);
    assert_eq!(names(cx, &view), ["T1", "T2"]);
    assert_eq!(current_index(cx, &view), 0, "지운 자리의 트랙");
    press(cx, handle, "cmd-z");
    assert_eq!(names(cx, &view), ["T0", "T1", "T2"]);
    assert_eq!(notes(cx, &view, 0), vec![(BAR, 960, 72)]);
}

#[gpui_kit::test]
fn vim_o_and_shift_o_insert_below_and_above(cx: &mut TestAppContext) {
    start(cx, "vim-o");
    let (handle, view) = open(cx, two_tracks(), Preset::Vim, true);
    press(cx, handle, "tab");
    assert_eq!(current_index(cx, &view), 1);
    press(cx, handle, "o");
    assert_eq!(current_index(cx, &view), 2, "아래에 새 트랙");
    assert_eq!(names(cx, &view)[0..2], ["T0", "T1"]);
    assert_eq!(
        channels(cx, &view),
        [1, 2, 4, 3],
        "비어 있는 가장 낮은 채널"
    );
    press(cx, handle, "shift-o");
    assert_eq!(current_index(cx, &view), 2, "위에 새 트랙");
    assert_eq!(channels(cx, &view), [1, 2, 5, 4, 3]);
    // vim `M` `S`는 뮤트·솔로
    press(cx, handle, "shift-m shift-s");
    let p = doc(cx, &view);
    let t = &p.tracks()[2];
    assert!(t.mute() && t.solo());
}
