//! S4-T5b 적대적 리뷰 2회차의 깨뜨리기 시험(`docs/reports/s4-t5b/review-2.md`).
//! 시험은 이름 붙은 pasteboard만 쓰고, 다른 앱은 `clipboard::write_system`으로 흉내 낸다.

mod support;
use support::OpenNow as _;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::clipboard;
use keyscore_app::window::ProjectWindow;
use keyscore_app::{init, open_project_window};
use keyscore_core::{Channel, Clip, Note, Pitch, Project, Tick, Track, TrackColor, Velocity};
use keyscore_midi::{SmfFormat, smf_export};

const BAR: u64 = 3840;

// ---------- 도우미 ----------

fn board_name(name: &str) -> String {
    format!("ks-rv2-s4t5b-{}-{name}", std::process::id())
}

fn start(cx: &mut TestAppContext, name: &str) {
    let dir = std::env::temp_dir().join(format!("ks-rv2-s4t5b-{}-{name}", std::process::id()));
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

/// 클립 하나의 (시작, 길이, 클립 안 노트들의 (시작, 길이, 음높이)).
type ClipSpec<'a> = (u64, u64, &'a [(u64, u32, u8)]);

/// 트랙마다 (채널, 클립들).
type Spec<'a> = (u8, &'a [ClipSpec<'a>]);

fn track(i: usize, channel: u8, clips: &[ClipSpec]) -> Track {
    let mut t = Track::new(
        format!("T{i}"),
        Channel::new(channel).unwrap(),
        TrackColor::new(0).unwrap(),
    );
    for &(s, l, notes) in clips {
        let mut c = Clip::new(Tick::new(s), l).unwrap();
        for &(ns, nl, np) in notes {
            c.insert_note(note(ns, nl, np)).unwrap();
        }
        t.insert_clip(c).unwrap();
    }
    t
}

fn project(tracks: &[Spec]) -> Project {
    let mut project = Project::new();
    for (i, (channel, clips)) in tracks.iter().enumerate() {
        project.push_track(track(i, *channel, clips)).unwrap();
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

fn doc(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Project {
    cx.read(|cx| view.read(cx).document().read(cx).project().clone())
}

fn last_message(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> String {
    cx.read(|cx| {
        view.read(cx)
            .messages()
            .last()
            .map_or_else(String::new, ToString::to_string)
    })
}

/// 트랙 `t`의 보이는 노트를 절대 자리 (시작, 길이, 음높이)로.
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

/// 모든 클립에서 노트는 클립 안이고 같은 트랙 클립은 겹치지 않는다.
fn assert_invariants(p: &Project) {
    for t in p.tracks() {
        let mut prev_end = 0;
        for (_, c) in t.clips() {
            assert!(c.start().get() >= prev_end, "클립 겹침: {:?}", layout(p));
            prev_end = c.end();
            for n in c.notes() {
                assert!(n.start().get() < c.length(), "노트 시작이 클립 밖");
            }
        }
    }
}

/// 왼쪽 클립에 끝에 걸친 꼬리(C4), 오른쪽 클립 첫머리에 같은 음(C4)이 있는 트랙. 자른 꼬리의 note-off와
/// 오른쪽 클립의 note-on이 같은 틱에 같은 음으로 만난다.
fn adjacent_same_pitch() -> Project {
    let mut t = track(0, 1, &[(0, 2 * BAR, &[(BAR - 240, 960, 60)])]);
    let id = t.clips().next().unwrap().0;
    t.split_clip(id, Tick::new(BAR)).unwrap();
    let right = t
        .clips()
        .find(|(_, c)| c.start().get() == BAR)
        .map(|(id, _)| id)
        .unwrap();
    t.insert_note(right, note(0, 480, 60)).unwrap();
    let mut p = Project::new();
    p.push_track(t).unwrap();
    p
}

fn round_trip_into_new_window(
    cx: &mut TestAppContext,
    text: Option<&str>,
    midi: Option<&[u8]>,
    target: Project,
    keys: &str,
) -> (Project, String) {
    cx.update(|cx| clipboard::write_system(cx, text, midi));
    let (hb, vb) = open(cx, target);
    press(cx, hb, keys);
    (doc(cx, &vb), last_message(cx, &vb))
}

// ---------- 시험 ----------

/// 텍스트만 남긴 다른 앱(글 편집기 왕복)도 SMF 왕복과 같은 원점(틱 0)을 지켜야 한다. 첫 마디가 빈 클립.
#[gpui_kit::test]
fn text_only_round_trip_leading_empty_bar_keeps_offset(cx: &mut TestAppContext) {
    start(cx, "text-lead");
    let (handle, view) = open(
        cx,
        project(&[(1, &[(0, 2 * BAR, &[(BAR + 240, 480, 64)])])]),
    );
    press(cx, handle, "cmd-c");
    let system = cx.read(clipboard::read_system);
    let message = last_message(cx, &view);
    let text = system.text.clone();
    assert!(text.is_some(), "텍스트 없음: {message}");
    let (after, message) = round_trip_into_new_window(
        cx,
        text.as_deref(),
        None,
        project(&[(1, &[])]),
        "ctrl-l ctrl-l cmd-v",
    );
    assert_invariants(&after);
    assert_eq!(
        notes_of(&after, 0),
        vec![(3 * BAR + 240, 480, 64)],
        "text={text:?} {message} {:?}",
        layout(&after)
    );
}

/// 두 트랙, 아래 트랙의 클립이 두 마디 늦게 시작. 텍스트만으로 왕복해도 행과 상대 자리가 같아야 한다.
#[gpui_kit::test]
fn text_only_round_trip_two_tracks_keeps_rows_and_offsets(cx: &mut TestAppContext) {
    start(cx, "text-2tr");
    let src = project(&[
        (1, &[(0, BAR, &[(0, 480, 60)])]),
        (2, &[(2 * BAR, BAR, &[(240, 480, 64)])]),
    ]);
    let (handle, view) = open(cx, src);
    press(cx, handle, "cmd-a cmd-c");
    let system = cx.read(clipboard::read_system);
    let message = last_message(cx, &view);
    let text = system.text.clone();
    assert!(text.is_some(), "텍스트 없음: {message}");
    let (after, message) = round_trip_into_new_window(
        cx,
        text.as_deref(),
        None,
        project(&[(1, &[]), (1, &[])]),
        "ctrl-l cmd-v",
    );
    assert_invariants(&after);
    assert_eq!(notes_of(&after, 0), vec![(BAR, 480, 60)], "{message}");
    assert_eq!(
        notes_of(&after, 1),
        vec![(3 * BAR + 240, 480, 64)],
        "text={text:?} {message}"
    );
}

/// 꼬리를 자른 C4의 끝과 다음 클립 C4의 시작이 같은 틱. SMF로 왕복해도 두 노트가 제 길이로 남아야 한다.
#[gpui_kit::test]
fn adjacent_same_pitch_cut_tail_smf_round_trip_keeps_both_notes(cx: &mut TestAppContext) {
    start(cx, "adj-smf");
    let (handle, view) = open(cx, adjacent_same_pitch());
    press(cx, handle, "cmd-a cmd-c");
    let system = cx.read(clipboard::read_system);
    let message = last_message(cx, &view);
    assert!(system.midi.is_some(), "SMF 없음: {message}");
    let (after, message) = round_trip_into_new_window(
        cx,
        None,
        system.midi.as_deref(),
        project(&[(1, &[])]),
        "ctrl-l ctrl-l cmd-v",
    );
    assert_invariants(&after);
    assert_eq!(
        notes_of(&after, 0),
        vec![(3 * BAR - 240, 240, 60), (3 * BAR, 480, 60)],
        "{message} {:?}",
        layout(&after)
    );
}

/// 같은 모양을 텍스트로 왕복.
#[gpui_kit::test]
fn adjacent_same_pitch_cut_tail_text_round_trip_keeps_both_notes(cx: &mut TestAppContext) {
    start(cx, "adj-text");
    let (handle, view) = open(cx, adjacent_same_pitch());
    press(cx, handle, "cmd-a cmd-c");
    let system = cx.read(clipboard::read_system);
    let message = last_message(cx, &view);
    let text = system.text.clone();
    assert!(text.is_some(), "텍스트 없음: {message}");
    let (after, message) = round_trip_into_new_window(
        cx,
        text.as_deref(),
        None,
        project(&[(1, &[])]),
        "ctrl-l ctrl-l cmd-v",
    );
    assert_invariants(&after);
    assert_eq!(
        notes_of(&after, 0),
        vec![(3 * BAR - 240, 240, 60), (3 * BAR, 480, 60)],
        "text={text:?} {message}"
    );
}

/// 앱 안 붙여넣기는 고침 뒤에도 「가장 이른 시작 → 커서」다. 시작 앞에 숨긴 노트(머리)와 끝 뒤 숨긴 노트가
/// 있는 클립(5마디째)을 마디 1에 붙이면 머리·꼬리째 마디 1로 온다.
#[gpui_kit::test]
fn internal_paste_with_hidden_head_and_tail_moves_earliest_to_cursor(cx: &mut TestAppContext) {
    start(cx, "int-hidden");
    // 5마디째 3마디 클립: 첫 마디·셋째 마디에 노트. 앞뒤를 한 마디씩 줄여 머리·꼬리를 숨긴다.
    let mut t = track(
        0,
        1,
        &[(
            5 * BAR,
            3 * BAR,
            &[(0, 480, 60), (BAR, 480, 62), (2 * BAR, 480, 64)],
        )],
    );
    let id = t.clips().next().unwrap().0;
    t.set_clip_bounds(id, Tick::new(6 * BAR), BAR).unwrap();
    let mut p = Project::new();
    p.push_track(t).unwrap();
    p.push_track(track(1, 1, &[])).unwrap();
    let source = p.tracks()[0].clips().next().unwrap().1.clone();
    assert!(!source.hidden_before().is_empty() && !source.hidden_after().is_empty());
    let (handle, view) = open(cx, p);
    // 6마디째 클립 위로 커서를 옮겨 복사 → 아래 트랙 마디 1에 붙이기
    cx.update(|cx| {
        let pr = view.read(cx).piano_roll();
        let c = pr.cursor();
        pr.set_cursor(keyscore_app::pianoroll::Cursor {
            tick: Tick::new(6 * BAR),
            ..c
        });
    });
    render(cx, handle);
    press(cx, handle, "cmd-c");
    cx.update(|cx| {
        let pr = view.read(cx).piano_roll();
        let c = pr.cursor();
        pr.set_cursor(keyscore_app::pianoroll::Cursor {
            tick: Tick::new(BAR),
            ..c
        });
    });
    render(cx, handle);
    press(cx, handle, "j cmd-v");
    let after = doc(cx, &view);
    let message = last_message(cx, &view);
    assert_invariants(&after);
    assert_eq!(layout(&after)[1], vec![(BAR, BAR)], "{message}");
    let pasted = after.tracks()[1].clips().next().unwrap().1.clone();
    assert_eq!(pasted.hidden_before(), source.hidden_before());
    assert_eq!(pasted.hidden_after(), source.hidden_after());
    assert_eq!(notes_of(&after, 1), vec![(BAR, 480, 62)]);
}

/// 다른 앱 SMF의 첫 노트가 아주 늦은 틱(10만 마디)이어도 원점 0 규칙대로 붙고 불변식을 지킨다.
#[gpui_kit::test]
fn external_smf_with_far_first_note_pastes_at_cursor_plus_offset(cx: &mut TestAppContext) {
    start(cx, "far");
    let far = 100_000 * BAR;
    let src = project(&[(1, &[(far, BAR, &[(240, 480, 60)])])]);
    let bytes = smf_export(&src, SmfFormat::Single).unwrap().0.write();
    let (after, message) =
        round_trip_into_new_window(cx, None, Some(&bytes), project(&[(1, &[])]), "ctrl-l cmd-v");
    assert_invariants(&after);
    assert_eq!(
        notes_of(&after, 0),
        vec![(BAR + far + 240, 480, 60)],
        "{message}"
    );
}

/// 같은 다른 앱 텍스트(`r1 c`)를 피아노롤과 배치 뷰에 붙인 자리. 피아노롤은 첫 노트를 커서에, 배치 뷰는
/// 틱 0을 커서에 둔다. 두 뷰의 원점이 다르다는 기록(제안).
#[gpui_kit::test]
fn external_text_origin_differs_between_piano_roll_and_arrangement(cx: &mut TestAppContext) {
    start(cx, "origin");
    let (handle, view) = open(cx, project(&[(1, &[]), (1, &[(0, 4 * BAR, &[])])]));
    cx.update(|cx| clipboard::write_system(cx, Some("o4 l4 r1 c"), None));
    // 배치 뷰 트랙 0 틱 0에 붙이기
    press(cx, handle, "cmd-v");
    let after = doc(cx, &view);
    assert_eq!(notes_of(&after, 0), vec![(BAR, 960, 60)]);
    // 피아노롤 트랙 1 틱 0에 붙이기
    press(cx, handle, "j enter cmd-v");
    let after = doc(cx, &view);
    let message = last_message(cx, &view);
    assert_eq!(notes_of(&after, 1), vec![(0, 960, 60)], "{message}");
}
