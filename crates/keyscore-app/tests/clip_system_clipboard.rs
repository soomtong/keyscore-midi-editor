//! S4-T5b 클립의 시스템 클립보드와 창 간 붙여넣기(REQ 7.5 「클립보드 규칙」, KM-15). 규칙은
//! `docs/decisions/2026-12-16-s4-t5-new-project-and-clipboard.md` 4절, 시험 목록은 `docs/reports/s4-t5b/plan.md`.
//! 다른 앱이 올린 내용은 `clipboard::write_system`으로 흉내 낸다(우리가 기억한 `changeCount`와 달라진다).

mod support;
use support::OpenNow as _;

use std::time::Duration;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::clipboard::{self, ClipNotes, MIDI_TYPE, TEXT_TYPE};
use keyscore_app::keymap::{self, Preset};
use keyscore_app::window::ProjectWindow;
use keyscore_app::{init, open_project_window};
use keyscore_core::{Channel, Clip, Note, Pitch, Project, Tick, Track, TrackColor, Velocity};
use keyscore_midi::{SmfFile, SmfFormat, smf_export, smf_import};

const BAR: u64 = 3840;

// ---------- 도우미 ----------

fn board_name(name: &str) -> String {
    format!("ks-s4t5b-{}-{name}", std::process::id())
}

fn start(cx: &mut TestAppContext, name: &str) {
    let dir = std::env::temp_dir().join(format!("ks-s4t5b-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| {
        init(cx, dir.join("settings.json"));
        // 사람의 클립보드를 덮지 않는다
        clipboard::use_named_pasteboard(cx, &board_name(name));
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

/// 트랙마다 (채널, 클립들의 (시작, 길이, 클립 안 노트들의 (시작, 길이, 음높이))).
type Spec<'a> = (u8, &'a [(u64, u64, &'a [(u64, u32, u8)])]);

fn project(tracks: &[Spec]) -> Project {
    let mut project = Project::new();
    for (i, (channel, clips)) in tracks.iter().enumerate() {
        let mut t = Track::new(
            format!("T{i}"),
            Channel::new(*channel).unwrap(),
            TrackColor::new(0).unwrap(),
        );
        for &(s, l, notes) in *clips {
            let mut c = Clip::new(Tick::new(s), l).unwrap();
            for &(ns, nl, np) in notes {
                c.insert_note(note(ns, nl, np)).unwrap();
            }
            t.insert_clip(c).unwrap();
        }
        project.push_track(t).unwrap();
    }
    project
}

fn render(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .unwrap();
}

fn open(cx: &mut TestAppContext, project: Project) -> (AnyWindowHandle, Entity<ProjectWindow>) {
    let (handle, view) = cx.open_now(|cx| open_project_window(project, cx)).unwrap();
    cx.update_window(handle, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    render(cx, handle);
    (handle, view)
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    for key in keys.split_whitespace() {
        cx.simulate_keystrokes(handle, key);
        cx.run_until_parked();
        render(cx, handle);
    }
}

/// 키 시퀀스 대기 시간(1 s)을 넘긴다.
fn wait(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.executor().advance_clock(Duration::from_millis(1100));
    cx.run_until_parked();
    render(cx, handle);
}

fn doc(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Project {
    cx.read(|cx| view.read(cx).document().read(cx).project().clone())
}

fn undo_len(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> usize {
    cx.read(|cx| view.read(cx).document().read(cx).undo_len())
}

fn last_message(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> String {
    cx.read(|cx| {
        view.read(cx)
            .messages()
            .last()
            .map_or_else(String::new, ToString::to_string)
    })
}

/// 트랙 `t`의 노트를 절대 자리 (시작, 길이, 음높이)로.
fn notes_of(p: &Project, t: usize) -> Vec<(u64, u64, u8)> {
    let mut out: Vec<(u64, u64, u8)> = p.tracks()[t]
        .clips()
        .flat_map(|(_, c)| {
            c.notes()
                .iter()
                .map(|n| {
                    (
                        c.start().get() + n.start().get(),
                        u64::from(n.length()),
                        n.pitch().get(),
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect();
    out.sort_unstable();
    out
}

/// 트랙마다 (시작, 길이) 목록.
fn layout(p: &Project) -> Vec<Vec<(u64, u64)>> {
    p.tracks()
        .iter()
        .map(|t| {
            t.clips()
                .map(|(_, c)| (c.start().get(), c.length()))
                .collect()
        })
        .collect()
}

fn smf_bytes(p: &Project) -> Vec<u8> {
    smf_export(p, SmfFormat::Single).unwrap().0.write()
}

/// 다른 앱에 건넬 두 트랙: ch1 마디 0의 노트 60, ch2 마디 1의 노트 64.
fn two_track_source() -> Project {
    project(&[
        (1, &[(0, BAR, &[(0, 480, 60)])]),
        (2, &[(BAR, BAR, &[(0, 480, 64)])]),
    ])
}

// ---------- 1–3. 클립 복사가 시스템 클립보드에 쓴다 ----------

#[gpui_kit::test]
fn clip_copy_writes_smf_and_text_to_system_clipboard(cx: &mut TestAppContext) {
    start(cx, "write");
    let p = project(&[
        (1, &[(BAR, BAR, &[(0, 480, 72)])]),
        (1, &[]),
        (3, &[(2 * BAR, BAR, &[(960, 480, 76)])]),
    ]);
    let (handle, view) = open(cx, p);
    press(cx, handle, "cmd-a cmd-c");
    let system = cx.read(clipboard::read_system);
    let midi = system.midi.expect(MIDI_TYPE);
    let (imported, _) = smf_import(&SmfFile::read(&midi).unwrap()).unwrap();
    // 복사한 클립이 있는 트랙만, 가장 이른 시작(BAR)이 0
    let mut all: Vec<(u64, u8, u8)> = imported
        .tracks()
        .iter()
        .flat_map(|t| {
            let ch = t.channel().get();
            t.clips()
                .flat_map(move |(_, c)| {
                    c.notes()
                        .iter()
                        .map(move |n| (c.start().get() + n.start().get(), n.pitch().get(), ch))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        })
        .collect();
    all.sort_unstable();
    assert_eq!(all, vec![(0, 72, 1), (BAR + 960, 76, 3)]);
    let text = system.text.expect(TEXT_TYPE);
    assert!(text.contains("@track T0 ch1"), "{text}");
    assert!(text.contains("@track T2 ch3"), "{text}");
    assert!(!text.contains("T1"), "빈 트랙을 내보냈다: {text}");
    assert!(
        last_message(cx, &view).contains("클립 2개를 복사했다"),
        "{}",
        last_message(cx, &view)
    );
}

#[gpui_kit::test]
fn clip_copy_leaves_hidden_notes_out_of_system_clipboard(cx: &mut TestAppContext) {
    start(cx, "hidden");
    let p = project(&[(1, &[(0, 2 * BAR, &[(0, 240, 60), (BAR + 960, 240, 62)])])]);
    let (handle, _) = open(cx, p);
    // 끝을 한 마디 줄여 노트 62를 숨긴다
    press(cx, handle, "alt-shift-h cmd-c");
    let system = cx.read(clipboard::read_system);
    let (imported, _) = smf_import(&SmfFile::read(&system.midi.unwrap()).unwrap()).unwrap();
    let pitches: Vec<u8> = (0..imported.tracks().len())
        .flat_map(|t| notes_of(&imported, t))
        .map(|(_, _, p)| p)
        .collect();
    assert_eq!(pitches, vec![60]);
    let text = system.text.unwrap();
    let (parsed, _) =
        keyscore_text::project::text_to_project(&text, keyscore_text::Mode::Strict).unwrap();
    assert_eq!(notes_of(&parsed, 0).len(), 1, "{text}");
}

#[gpui_kit::test]
fn clip_cut_writes_system_clipboard(cx: &mut TestAppContext) {
    start(cx, "cut");
    let p = project(&[(1, &[(0, BAR, &[(0, 480, 60)])])]);
    let (handle, _) = open(cx, p);
    let before = cx.read(clipboard::read_system).change_count;
    press(cx, handle, "cmd-x");
    let after = cx.read(clipboard::read_system);
    assert_ne!(after.change_count, before);
    let (imported, _) = smf_import(&SmfFile::read(&after.midi.unwrap()).unwrap()).unwrap();
    assert_eq!(notes_of(&imported, 0), vec![(0, 480, 60)]);
    assert!(after.text.is_some());
}

#[gpui_kit::test]
fn vim_yank_writes_system_clipboard(cx: &mut TestAppContext) {
    start(cx, "yank");
    cx.update(|cx| keymap::set_preset(cx, Preset::Vim));
    let p = project(&[(1, &[(0, BAR, &[(0, 480, 60)]), (BAR, BAR, &[(0, 480, 67)])])]);
    let (handle, view) = open(cx, p);
    cx.update(|cx| {
        let pr = view.read(cx).piano_roll();
        let c = pr.cursor();
        pr.set_cursor(keyscore_app::pianoroll::Cursor {
            tick: Tick::new(BAR + 10),
            ..c
        });
    });
    render(cx, handle);
    let before = cx.read(clipboard::read_system).change_count;
    press(cx, handle, "y y");
    wait(cx, handle);
    let after = cx.read(clipboard::read_system);
    assert_ne!(after.change_count, before);
    let (imported, _) = smf_import(&SmfFile::read(&after.midi.unwrap()).unwrap()).unwrap();
    assert_eq!(notes_of(&imported, 0), vec![(0, 480, 67)]);
}

// ---------- 4–6. 우리가 쓴 그대로면 앱 안 클립보드 ----------

#[gpui_kit::test]
fn own_clip_copy_pastes_internal_structure_in_arrangement(cx: &mut TestAppContext) {
    start(cx, "own");
    let p = project(&[
        (1, &[(0, 2 * BAR, &[(0, 240, 60), (BAR + 960, 240, 62)])]),
        (1, &[]),
    ]);
    let (handle, view) = open(cx, p);
    // 숨긴 노트가 있는 클립을 복사해 트랙 1의 마디 4에 붙인다
    press(
        cx,
        handle,
        "alt-shift-h cmd-c j ctrl-l ctrl-l ctrl-l ctrl-l cmd-v",
    );
    let after = doc(cx, &view);
    assert_eq!(layout(&after)[1], vec![(4 * BAR, BAR)]);
    let pasted = after.tracks()[1].clips().next().unwrap().1.clone();
    assert_eq!(
        pasted.hidden_after().len(),
        1,
        "숨긴 노트는 구조 그대로 간다"
    );
}

#[gpui_kit::test]
fn clip_copy_then_piano_roll_paste_uses_note_clipboard(cx: &mut TestAppContext) {
    start(cx, "note-board");
    let p = project(&[
        (1, &[(0, BAR, &[(0, 480, 60)])]),
        (1, &[(0, BAR, &[(0, 480, 72)])]),
    ]);
    let (handle, _) = open(cx, p);
    // 피아노롤에서 노트 60을 복사하고, 배치 뷰로 돌아와 트랙 1의 클립을 복사한다
    press(cx, handle, "enter cmd-a cmd-c v j cmd-c");
    let notes = cx.read(clipboard::paste_contents).unwrap();
    assert_eq!(notes, ClipNotes::new(vec![note(0, 480, 60)]).unwrap());
    let clips = cx.read(clipboard::clip_paste_contents).unwrap();
    assert_eq!(clips.len(), 1);
    assert_eq!(clips[0].1.notes()[0].pitch().get(), 72);
}

#[gpui_kit::test]
fn clip_copy_without_note_copy_piano_roll_paste_says_empty(cx: &mut TestAppContext) {
    start(cx, "note-empty");
    let p = project(&[(1, &[(0, BAR, &[(0, 480, 60)])])]);
    let (handle, view) = open(cx, p);
    press(cx, handle, "cmd-c");
    assert!(cx.read(clipboard::paste_contents).is_err());
    let undo = undo_len(cx, &view);
    press(cx, handle, "enter cmd-v");
    assert_eq!(undo_len(cx, &view), undo, "클립 복사의 SMF를 노트로 붙였다");
    assert!(
        last_message(cx, &view).contains("노트"),
        "{}",
        last_message(cx, &view)
    );
}

// ---------- 7–13. 다른 앱이 올린 내용 ----------

#[gpui_kit::test]
fn external_smf_pastes_as_clips_from_current_track(cx: &mut TestAppContext) {
    start(cx, "ext-smf");
    let bytes = smf_bytes(&two_track_source());
    let (handle, view) = open(cx, project(&[(1, &[]), (1, &[]), (1, &[])]));
    cx.update(|cx| clipboard::write_system(cx, None, Some(&bytes)));
    let undo = undo_len(cx, &view);
    press(cx, handle, "j ctrl-l cmd-v");
    let after = doc(cx, &view);
    assert_eq!(layout(&after)[0], vec![]);
    assert_eq!(notes_of(&after, 1), vec![(BAR, 480, 60)]);
    assert_eq!(notes_of(&after, 2), vec![(2 * BAR, 480, 64)]);
    assert_eq!(undo_len(cx, &view), undo + 1, "붙여넣기는 undo 하나");
    press(cx, handle, "cmd-z");
    assert_eq!(layout(&doc(cx, &view)), vec![vec![], vec![], vec![]]);
}

#[gpui_kit::test]
fn external_text_with_tracks_pastes_as_clips(cx: &mut TestAppContext) {
    start(cx, "ext-text");
    let (text, _) = keyscore_text::project::project_to_text(&two_track_source()).unwrap();
    let (handle, view) = open(cx, project(&[(1, &[]), (1, &[])]));
    cx.update(|cx| clipboard::write_system(cx, Some(&text), None));
    press(cx, handle, "ctrl-l ctrl-l cmd-v");
    let after = doc(cx, &view);
    assert_eq!(notes_of(&after, 0), vec![(2 * BAR, 480, 60)]);
    assert_eq!(notes_of(&after, 1), vec![(3 * BAR, 480, 64)]);
}

#[gpui_kit::test]
fn external_headerless_mml_pastes_one_clip(cx: &mut TestAppContext) {
    start(cx, "ext-mml");
    let (handle, view) = open(cx, project(&[(1, &[]), (1, &[])]));
    cx.update(|cx| clipboard::write_system(cx, Some("o4 l4 c d e"), None));
    press(cx, handle, "ctrl-l cmd-v");
    let after = doc(cx, &view);
    assert_eq!(after.tracks()[0].clips().count(), 1);
    assert_eq!(
        notes_of(&after, 0),
        vec![(BAR, 960, 60), (BAR + 960, 960, 62), (BAR + 1920, 960, 64)]
    );
    assert_eq!(layout(&after)[1], vec![]);
}

#[gpui_kit::test]
fn external_paste_with_too_few_tracks_is_refused(cx: &mut TestAppContext) {
    start(cx, "ext-short");
    let bytes = smf_bytes(&two_track_source());
    let (handle, view) = open(cx, project(&[(1, &[]), (1, &[])]));
    cx.update(|cx| clipboard::write_system(cx, None, Some(&bytes)));
    let undo = undo_len(cx, &view);
    press(cx, handle, "j cmd-v");
    assert_eq!(undo_len(cx, &view), undo);
    assert_eq!(layout(&doc(cx, &view)), vec![vec![], vec![]]);
    assert!(
        last_message(cx, &view).contains("트랙"),
        "{}",
        last_message(cx, &view)
    );
}

#[gpui_kit::test]
fn external_paste_pushes_overlapping_clips(cx: &mut TestAppContext) {
    start(cx, "ext-push");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR, &[(0, 480, 72)])])]));
    cx.update(|cx| clipboard::write_system(cx, Some("o4 l4 c d e"), None));
    press(cx, handle, "cmd-v");
    let after = doc(cx, &view);
    let clips = layout(&after)[0].clone();
    assert_eq!(clips.len(), 2, "{clips:?}");
    let (new_start, new_len) = clips[0];
    assert_eq!(new_start, 0);
    assert!(
        clips[1].0 >= new_start + new_len,
        "밀리지 않았다: {clips:?}"
    );
    // 밀린 클립의 노트 72는 그대로 있다
    assert!(notes_of(&after, 0).iter().any(|&(_, _, p)| p == 72));
}

#[gpui_kit::test]
fn external_unreadable_text_reports_reason(cx: &mut TestAppContext) {
    start(cx, "ext-bad");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR, &[(0, 480, 72)])])]));
    let before = doc(cx, &view);
    cx.update(|cx| clipboard::write_system(cx, Some("hello?"), None));
    press(cx, handle, "cmd-v");
    assert_eq!(layout(&doc(cx, &view)), layout(&before));
    let message = last_message(cx, &view);
    assert!(message.starts_with("붙여넣기:"), "{message}");
    assert!(!message.contains("클립 클립보드가 비어"), "{message}");
}

#[gpui_kit::test]
fn external_empty_board_says_clip_clipboard_empty(cx: &mut TestAppContext) {
    start(cx, "ext-empty");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR, &[(0, 480, 72)])])]));
    // 앞서 클립을 복사했어도 다른 앱이 클립보드를 비우면 붙일 것이 없다
    press(cx, handle, "cmd-c");
    cx.update(|cx| clipboard::write_system(cx, None, None));
    press(cx, handle, "cmd-v");
    assert_eq!(layout(&doc(cx, &view))[0], vec![(0, BAR)]);
    assert!(
        last_message(cx, &view).contains("클립 클립보드"),
        "{}",
        last_message(cx, &view)
    );
}

// ---------- 14·16. 창 간, 시험 pasteboard ----------

#[gpui_kit::test]
fn clips_copied_in_one_window_paste_in_another(cx: &mut TestAppContext) {
    start(cx, "windows");
    let a = project(&[(1, &[(0, 2 * BAR, &[(0, 240, 60), (BAR + 960, 240, 62)])])]);
    let (ha, _) = open(cx, a);
    press(cx, ha, "alt-shift-h cmd-c");
    let (hb, vb) = open(cx, project(&[(5, &[]), (5, &[])]));
    press(cx, hb, "j ctrl-l cmd-v");
    let after = doc(cx, &vb);
    assert_eq!(layout(&after)[1], vec![(BAR, BAR)]);
    let pasted = after.tracks()[1].clips().next().unwrap().1.clone();
    assert_eq!(
        (pasted.notes().len(), pasted.hidden_after().len()),
        (1, 1),
        "창 B도 구조(숨긴 노트)를 받는다"
    );
}

#[gpui_kit::test]
fn named_pasteboard_starts_empty(cx: &mut TestAppContext) {
    start(cx, "stale");
    cx.update(|cx| clipboard::write_system(cx, Some("o4 c"), Some(&[0x4d, 0x54])));
    // 같은 이름을 다시 고르면(다음 시험 실행이 그렇다) 지난 내용이 없다
    cx.update(|cx| clipboard::use_named_pasteboard(cx, &board_name("stale")));
    let system = cx.read(clipboard::read_system);
    assert_eq!((system.text, system.midi), (None, None));
}
