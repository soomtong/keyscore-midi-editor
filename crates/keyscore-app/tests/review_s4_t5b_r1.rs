//! S4-T5b 적대적 리뷰 1회차의 깨뜨리기 시험(`docs/reports/s4-t5b/review-1.md`).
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
    format!("ks-rv-s4t5b-{}-{name}", std::process::id())
}

fn start(cx: &mut TestAppContext, name: &str) {
    let dir = std::env::temp_dir().join(format!("ks-rv-s4t5b-{}-{name}", std::process::id()));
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

/// 분할점을 가로지르는 노트(숨김 꼬리)가 있는 클립을 복사해도 다른 앱용 SMF·텍스트가 올라가야 한다.
#[gpui_kit::test]
fn split_clip_with_tail_note_copy_writes_system_clipboard(cx: &mut TestAppContext) {
    start(cx, "split-tail");
    let mut p = project(&[(1, &[(0, 2 * BAR, &[(0, 480, 60), (BAR - 480, 960, 62)])])]);
    let mut t = p.tracks()[0].clone();
    let id = t.clips().next().unwrap().0;
    t.split_clip(id, Tick::new(BAR)).unwrap();
    let mut q = Project::new();
    q.push_track(t).unwrap();
    p = q;
    let (handle, view) = open(cx, p);
    // 커서(틱 0)의 왼쪽 클립만 복사한다
    press(cx, handle, "cmd-c");
    let system = cx.read(clipboard::read_system);
    let message = last_message(cx, &view);
    assert!(
        system.midi.is_some() && system.text.is_some(),
        "꼬리 노트가 있는 클립의 SMF·텍스트를 만들지 못했다: midi={:?} text={:?} 상태줄={message}",
        system.midi.as_ref().map(Vec::len),
        system.text
    );
}

/// 끝을 줄여(비파괴 트림) 끝에 걸친 노트가 생긴 클립도 같다.
#[gpui_kit::test]
fn trimmed_clip_with_straddling_note_copy_writes_system_clipboard(cx: &mut TestAppContext) {
    start(cx, "trim-tail");
    let p = project(&[(1, &[(0, 2 * BAR, &[(0, 480, 60), (BAR - 480, 960, 62)])])]);
    let (handle, view) = open(cx, p);
    press(cx, handle, "alt-shift-h cmd-c");
    let system = cx.read(clipboard::read_system);
    let message = last_message(cx, &view);
    assert!(
        system.midi.is_some() && system.text.is_some(),
        "트림한 클립의 SMF·텍스트를 만들지 못했다: 상태줄={message}"
    );
}

/// 노트 없는 클립과 노트 있는 클립을 함께 복사해 다른 KeyScore 프로세스(= 바뀐 changeCount)가 붙여도
/// 노트가 같은 상대 자리에 온다.
#[gpui_kit::test]
fn empty_and_full_clips_round_trip_through_system_clipboard(cx: &mut TestAppContext) {
    start(cx, "empty-mix");
    let p = project(&[(1, &[(0, BAR, &[])]), (2, &[(BAR, BAR, &[(240, 480, 64)])])]);
    let (handle, view) = open(cx, p);
    press(cx, handle, "cmd-a cmd-c");
    let system = cx.read(clipboard::read_system);
    let message = last_message(cx, &view);
    assert!(system.midi.is_some(), "SMF 없음: {message}");
    // 다른 프로세스가 같은 내용을 올린 것으로 흉내 낸다
    cx.update(|cx| clipboard::write_system(cx, system.text.as_deref(), system.midi.as_deref()));
    let (hb, vb) = open(cx, project(&[(1, &[]), (1, &[]), (1, &[])]));
    press(cx, hb, "ctrl-l ctrl-l cmd-v");
    let after = doc(cx, &vb);
    let all: Vec<(u64, u64, u8)> = (0..3).flat_map(|t| notes_of(&after, t)).collect();
    assert_eq!(all, vec![(3 * BAR + 240, 480, 64)], "{:?}", layout(&after));
    for t in after.tracks() {
        for (_, c) in t.clips() {
            for n in c.notes() {
                assert!(n.end() <= c.length(), "노트가 클립 밖");
            }
        }
    }
}

/// 다른 앱 텍스트에 쉼표만 있는 트랙이 끼면 그 트랙도 (빈) 클립이 있으므로 행으로 센다(결정 4절 3 「클립이 있는
/// 트랙」의 글자 그대로). 노트 없는 클립이 붙고 겹침·노트 위치 불변식은 지켜진다.
#[gpui_kit::test]
fn external_text_with_rest_only_middle_track_keeps_row(cx: &mut TestAppContext) {
    start(cx, "ext-gap");
    let text = "@track A ch1\no4 l4 c\n@track B ch2\nr1\n@track C ch3\no4 l4 e\n";
    let (handle, view) = open(cx, project(&[(1, &[]), (1, &[]), (1, &[])]));
    cx.update(|cx| clipboard::write_system(cx, Some(text), None));
    press(cx, handle, "cmd-v");
    let after = doc(cx, &view);
    let message = last_message(cx, &view);
    assert_eq!(notes_of(&after, 0), vec![(0, 960, 60)], "{message}");
    assert_eq!(notes_of(&after, 1), vec![], "{message}");
    assert_eq!(after.tracks()[1].clips().count(), 1, "{message}");
    assert_eq!(notes_of(&after, 2), vec![(0, 960, 64)], "{message}");
}

/// 다른 KeyScore 프로세스로의 왕복: 첫 마디가 빈 2마디 클립. 기록용(리뷰 지적 2).
#[gpui_kit::test]
fn leading_empty_bar_round_trip_keeps_offset(cx: &mut TestAppContext) {
    start(cx, "lead-empty");
    let p = project(&[(1, &[(0, 2 * BAR, &[(BAR + 240, 480, 64)])])]);
    let (handle, _) = open(cx, p);
    press(cx, handle, "cmd-c");
    let system = cx.read(clipboard::read_system);
    cx.update(|cx| clipboard::write_system(cx, system.text.as_deref(), system.midi.as_deref()));
    let (hb, vb) = open(cx, project(&[(1, &[])]));
    press(cx, hb, "ctrl-l ctrl-l cmd-v");
    let after = doc(cx, &vb);
    assert_eq!(
        notes_of(&after, 0),
        vec![(3 * BAR + 240, 480, 64)],
        "{:?}",
        layout(&after)
    );
}

/// 다른 앱의 Type 1 SMF(지휘 트랙 + 다른 템포·박자표)는 지휘 트랙을 행으로 세지 않는다.
#[gpui_kit::test]
fn external_type1_smf_with_other_tempo_pastes_from_current_track(cx: &mut TestAppContext) {
    start(cx, "ext-type1");
    let mut src = project(&[
        (10, &[(0, BAR, &[(0, 240, 36)])]),
        (2, &[(BAR, BAR, &[(480, 480, 64)])]),
    ]);
    src.tempo_map_mut()
        .set(Tick::ZERO, keyscore_core::Tempo::from_bpm(90).unwrap());
    let bytes = smf_export(&src, SmfFormat::Parallel).unwrap().0.write();
    let (handle, view) = open(cx, project(&[(1, &[]), (1, &[]), (1, &[])]));
    cx.update(|cx| clipboard::write_system(cx, None, Some(&bytes)));
    press(cx, handle, "j ctrl-l cmd-v");
    let after = doc(cx, &view);
    let message = last_message(cx, &view);
    assert_eq!(layout(&after)[0], vec![], "{message}");
    assert_eq!(notes_of(&after, 1), vec![(BAR, 240, 36)], "{message}");
    assert_eq!(
        notes_of(&after, 2),
        vec![(2 * BAR + 480, 480, 64)],
        "{message}"
    );
}

/// 잘라내기 → undo 뒤 붙여넣기는 여전히 앱 안 클립보드(숨긴 노트까지)를 쓴다.
#[gpui_kit::test]
fn cut_undo_then_paste_uses_internal_clip_clipboard(cx: &mut TestAppContext) {
    start(cx, "cut-undo");
    let p = project(&[
        (1, &[(0, 2 * BAR, &[(0, 240, 60), (BAR + 960, 240, 62)])]),
        (1, &[]),
    ]);
    let (handle, view) = open(cx, p);
    press(cx, handle, "alt-shift-h cmd-x cmd-z j ctrl-l ctrl-l cmd-v");
    let after = doc(cx, &view);
    assert_eq!(layout(&after)[0], vec![(0, BAR)]);
    assert_eq!(layout(&after)[1], vec![(2 * BAR, BAR)]);
    let pasted = after.tracks()[1].clips().next().unwrap().1.clone();
    assert_eq!(pasted.hidden_after().len(), 1);
}

/// 노트 복사가 클립 복사 뒤에 오면 배치 뷰는 앞서 복사한 클립을 붙인다(결정 4절 2 그대로).
#[gpui_kit::test]
fn note_copy_after_clip_copy_arrangement_pastes_earlier_clip(cx: &mut TestAppContext) {
    start(cx, "clip-then-note");
    let p = project(&[
        (1, &[(0, BAR, &[(0, 480, 60)])]),
        (1, &[(0, BAR, &[(0, 480, 72)])]),
    ]);
    let (handle, view) = open(cx, p);
    // 트랙 0 클립 복사 → 피아노롤에서 트랙 0 노트 복사 → 배치 뷰 트랙 1 마디 2에 붙이기
    press(
        cx,
        handle,
        "cmd-c enter cmd-a cmd-c v j ctrl-l ctrl-l cmd-v",
    );
    let after = doc(cx, &view);
    let message = last_message(cx, &view);
    assert_eq!(
        notes_of(&after, 1),
        vec![(0, 480, 72), (2 * BAR, 480, 60)],
        "{message}"
    );
}

/// 곡 끝(u64) 근처 커서에 다른 앱 내용을 붙이면 문서는 그대로이고 이유를 알린다.
#[gpui_kit::test]
fn external_paste_near_u64_end_is_refused_without_change(cx: &mut TestAppContext) {
    start(cx, "u64");
    let (handle, view) = open(cx, project(&[(1, &[])]));
    cx.update(|cx| clipboard::write_system(cx, Some("o4 l4 c d e"), None));
    cx.update(|cx| {
        let pr = view.read(cx).piano_roll();
        let c = pr.cursor();
        pr.set_cursor(keyscore_app::pianoroll::Cursor {
            tick: Tick::new(u64::MAX - 100),
            ..c
        });
    });
    render(cx, handle);
    let undo = undo_len(cx, &view);
    press(cx, handle, "cmd-v");
    assert_eq!(undo_len(cx, &view), undo);
    assert_eq!(layout(&doc(cx, &view)), vec![vec![]]);
    let message = last_message(cx, &view);
    assert!(message.starts_with("붙여넣기:"), "{message}");
}
