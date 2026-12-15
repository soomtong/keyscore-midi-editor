//! S4-T2c 배치 뷰 클립 키(REQ 5.10, 7.5). 키마다 헤드리스 창에서 문서·선택·커서·상태줄을 본다. 시험 목록은
//! `docs/reports/s4-t2c/plan.md`, 규칙은 결정 `2026-12-11-s4-t2-clip-operations.md` 4·5절.

mod support;
use support::OpenNow as _;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::window::ProjectWindow;
use keyscore_app::{init, open_project_window};
use keyscore_core::{
    Channel, Clip, ClipId, Note, Pitch, Project, Tick, Track, TrackColor, TrackId, Velocity,
};

const BAR: u64 = 3840;

// ---------- 도우미 ----------

fn start(cx: &mut TestAppContext, name: &str) {
    let dir = std::env::temp_dir().join(format!("ks-clipkeys-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| {
        init(cx, dir.join("settings.json"));
        // 사람의 클립보드를 덮지 않는다
        keyscore_app::clipboard::use_named_pasteboard(cx, &format!("ks-clipkeys-{name}"));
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

fn clip(start: u64, len: u64) -> Clip {
    let mut clip = Clip::new(Tick::new(start), len).unwrap();
    clip.insert_note(note(0, 240, 72)).unwrap();
    clip
}

/// 트랙마다 (채널, 클립들의 (시작, 길이)).
fn project(tracks: &[(u8, &[(u64, u64)])]) -> Project {
    let mut project = Project::new();
    for (i, (channel, clips)) in tracks.iter().enumerate() {
        let mut t = Track::new(
            format!("T{i}"),
            Channel::new(*channel).unwrap(),
            TrackColor::new(0).unwrap(),
        );
        for &(s, l) in *clips {
            t.insert_clip(clip(s, l)).unwrap();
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

/// 트랙마다 (시작, 길이) 목록.
fn layout(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Vec<Vec<(u64, u64)>> {
    doc(cx, view)
        .tracks()
        .iter()
        .map(|t| {
            t.clips()
                .map(|(_, c)| (c.start().get(), c.length()))
                .collect()
        })
        .collect()
}

fn clip_id(
    cx: &mut TestAppContext,
    view: &Entity<ProjectWindow>,
    t: usize,
    k: usize,
) -> (TrackId, ClipId) {
    let p = doc(cx, view);
    let track = &p.tracks()[t];
    (track.id(), track.clips().nth(k).unwrap().0)
}

/// 선택을 (트랙 번호, 시작) 목록으로.
fn selected(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Vec<(usize, u64)> {
    let p = doc(cx, view);
    let sel = cx.read(|cx| view.read(cx).clip_selection());
    let mut out: Vec<(usize, u64)> = sel
        .iter()
        .map(|(t, c)| {
            let i = p.track_index(t).unwrap();
            (i, p.tracks()[i].clip(c).unwrap().start().get())
        })
        .collect();
    out.sort_unstable();
    out
}

fn cursor_tick(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> u64 {
    cx.read(|cx| view.read(cx).piano_roll().cursor().tick.get())
}

fn current_index(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> usize {
    cx.read(|cx| {
        let this = view.read(cx);
        let id = this.current_track().unwrap();
        this.document().read(cx).project().track_index(id).unwrap()
    })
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

fn last_message(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> String {
    messages(cx, view).last().cloned().unwrap_or_default()
}

// ---------- 1. 밀기·트랙 옮기기·트림 ----------

#[gpui_kit::test]
fn alt_l_and_alt_h_nudge_cursor_clip_by_a_bar_and_cursor_follows(cx: &mut TestAppContext) {
    start(cx, "nudge");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR)])]));
    assert_eq!((current_index(cx, &view), cursor_tick(cx, &view)), (0, 0));
    press(cx, handle, "alt-l alt-l");
    assert_eq!(layout(cx, &view)[0], vec![(2 * BAR, BAR)]);
    assert_eq!(cursor_tick(cx, &view), 2 * BAR, "커서가 클립을 따라간다");
    press(cx, handle, "alt-h");
    assert_eq!(layout(cx, &view)[0], vec![(BAR, BAR)]);
    press(cx, handle, "alt-h alt-h");
    assert_eq!(layout(cx, &view)[0], vec![(0, BAR)], "0 앞은 거부");
    assert!(
        last_message(cx, &view).contains("곡 처음"),
        "{:?}",
        messages(cx, &view)
    );
}

#[gpui_kit::test]
fn alt_keys_move_every_selected_clip_and_reject_overlap_with_message(cx: &mut TestAppContext) {
    start(cx, "nudge-sel");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR), (BAR, BAR), (3 * BAR, BAR)])]));
    // 처음 두 클립을 고른다(0 → 2마디)
    press(cx, handle, "shift-l shift-l");
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, BAR)]);
    press(cx, handle, "alt-l");
    assert_eq!(
        layout(cx, &view)[0],
        vec![(BAR, BAR), (2 * BAR, BAR), (3 * BAR, BAR)]
    );
    assert_eq!(
        selected(cx, &view),
        vec![(0, BAR), (0, 2 * BAR)],
        "선택은 유지"
    );
    let before = layout(cx, &view);
    press(cx, handle, "alt-l");
    assert_eq!(
        layout(cx, &view),
        before,
        "선택 밖 클립과 겹치면 아무것도 옮기지 않는다"
    );
    assert!(
        last_message(cx, &view).contains("겹"),
        "{:?}",
        messages(cx, &view)
    );
}

#[gpui_kit::test]
fn alt_j_moves_clip_down_and_warns_on_channel_change(cx: &mut TestAppContext) {
    start(cx, "move-track");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR)]), (1, &[]), (2, &[])]));
    let (_, id) = clip_id(cx, &view, 0, 0);
    press(cx, handle, "alt-j");
    assert_eq!(layout(cx, &view), vec![vec![], vec![(0, BAR)], vec![]]);
    assert_eq!(current_index(cx, &view), 1, "현재 트랙이 따라간다");
    assert!(doc(cx, &view).tracks()[1].clip(id).is_some(), "id 그대로");
    let quiet = messages(cx, &view).len();
    press(cx, handle, "alt-j");
    assert_eq!(layout(cx, &view)[2], vec![(0, BAR)]);
    let said = messages(cx, &view);
    assert!(
        said.len() > quiet && said.last().unwrap().contains("채널 1 → 2"),
        "{said:?}"
    );
    press(cx, handle, "alt-j");
    assert_eq!(layout(cx, &view)[2], vec![(0, BAR)], "맨 아래 아래는 없다");
    press(cx, handle, "alt-k alt-k");
    assert_eq!(layout(cx, &view)[0], vec![(0, BAR)]);
    // 선택도 트랙을 따라간다
    press(cx, handle, "shift-l alt-j");
    assert_eq!(selected(cx, &view), vec![(1, 0)]);
}

#[gpui_kit::test]
fn alt_shift_trims_end_and_restores_hidden_notes(cx: &mut TestAppContext) {
    start(cx, "trim-end");
    let mut p = project(&[(1, &[])]);
    let mut c = Clip::new(Tick::ZERO, 2 * BAR).unwrap();
    c.insert_note(note(0, 240, 60)).unwrap();
    c.insert_note(note(BAR + 960, 240, 62)).unwrap();
    let id = p.track_mut(0).unwrap().insert_clip(c).unwrap();
    let (handle, view) = open(cx, p);
    press(cx, handle, "alt-shift-h");
    let after = doc(cx, &view);
    let c = after.tracks()[0].clip(id).unwrap();
    assert_eq!(
        (c.length(), c.notes().len(), c.hidden_after().len()),
        (BAR, 1, 1)
    );
    press(cx, handle, "alt-shift-h");
    assert!(
        last_message(cx, &view).contains("짧"),
        "{:?}",
        messages(cx, &view)
    );
    press(cx, handle, "alt-shift-l");
    let c = doc(cx, &view).tracks()[0].clip(id).unwrap().clone();
    assert_eq!(
        (c.length(), c.notes().len()),
        (2 * BAR, 2),
        "늘리면 돌아온다"
    );
    press(cx, handle, "alt-shift-l alt-shift-l");
    assert_eq!(
        layout(cx, &view)[0],
        vec![(0, 4 * BAR)],
        "네 번이면 네 마디"
    );
}

#[gpui_kit::test]
fn ctrl_alt_trims_start(cx: &mut TestAppContext) {
    start(cx, "trim-start");
    let (handle, view) = open(cx, project(&[(1, &[(BAR, 2 * BAR)])]));
    press(cx, handle, "l");
    assert_eq!(cursor_tick(cx, &view), BAR);
    press(cx, handle, "ctrl-alt-l");
    assert_eq!(layout(cx, &view)[0], vec![(2 * BAR, BAR)]);
    assert_eq!(
        cursor_tick(cx, &view),
        2 * BAR,
        "커서가 클립 밖이 되면 클립 시작으로"
    );
    press(cx, handle, "ctrl-alt-h ctrl-alt-h");
    assert_eq!(layout(cx, &view)[0], vec![(0, 3 * BAR)]);
}

// ---------- 2. 선택 ----------

#[gpui_kit::test]
fn shift_l_and_shift_j_extend_selection_as_rubber_band(cx: &mut TestAppContext) {
    start(cx, "rubber");
    let (handle, view) = open(
        cx,
        project(&[
            (1, &[(0, BAR), (2 * BAR, BAR)]),
            (1, &[(BAR, 2 * BAR)]),
            (1, &[(5 * BAR, BAR)]),
        ]),
    );
    press(cx, handle, "shift-l");
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    press(cx, handle, "shift-j");
    // 사각형 T0–T1 × [0, BAR): T1의 클립은 BAR에서 시작해 겹치지 않는다
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    // T1에서 커서는 BAR(T1 클립 시작) 위라 다음 경계는 클립 끝 3BAR → T0 두 클립과 T1 클립
    press(cx, handle, "shift-l");
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, 2 * BAR), (1, BAR)]);
    press(cx, handle, "shift-k");
    assert_eq!(
        selected(cx, &view),
        vec![(0, 0), (0, 2 * BAR)],
        "사각형이 줄면 선택도 준다"
    );
    // 수식키 없는 이동은 기준 칸을 지운다: 다음 Shift+이동은 새 기준에서
    press(cx, handle, "j j shift-l");
    assert_eq!(selected(cx, &view), vec![], "[3BAR, 5BAR)에는 클립이 없다");
    press(cx, handle, "shift-l");
    assert_eq!(selected(cx, &view), vec![(2, 5 * BAR)]);
}

// ---------- 3. 지우기·클립보드·복제·분할·합치기 ----------

#[gpui_kit::test]
fn delete_and_x_remove_selected_or_cursor_clip_without_pulling(cx: &mut TestAppContext) {
    start(cx, "delete");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR), (BAR, BAR), (2 * BAR, BAR)])]));
    press(cx, handle, "x");
    assert_eq!(
        layout(cx, &view)[0],
        vec![(BAR, BAR), (2 * BAR, BAR)],
        "뒤 클립을 당기지 않는다"
    );
    press(cx, handle, "l shift-l shift-l delete");
    assert_eq!(layout(cx, &view)[0], vec![]);
    assert_eq!(selected(cx, &view), vec![]);
    press(cx, handle, "x");
    assert!(
        last_message(cx, &view).contains("클립이 없"),
        "{:?}",
        messages(cx, &view)
    );
    press(cx, handle, "cmd-z");
    assert_eq!(layout(cx, &view)[0], vec![(BAR, BAR), (2 * BAR, BAR)]);
}

#[gpui_kit::test]
fn copy_paste_places_clips_at_cursor_and_ripples_overlaps(cx: &mut TestAppContext) {
    start(cx, "paste");
    let (handle, view) = open(
        cx,
        project(&[
            (1, &[(0, BAR), (3 * BAR, BAR)]),
            (1, &[(0, 2 * BAR)]),
            (1, &[]),
        ]),
    );
    // T0·T1의 마디 0 클립을 고르고 복사
    press(cx, handle, "shift-l shift-j cmd-c");
    assert_eq!(selected(cx, &view), vec![(0, 0), (1, 0)]);
    // T0의 3마디 클립 시작(커서 l l)에 붙이면: 커서 3BAR, T0 클립 한가운데 아님. T0 3마디 클립은 밀린다
    press(cx, handle, "escape k l cmd-v");
    assert_eq!(cursor_tick(cx, &view), 3 * BAR);
    assert_eq!(
        layout(cx, &view)[0],
        vec![(0, BAR), (3 * BAR, BAR), (4 * BAR, BAR)]
    );
    assert_eq!(layout(cx, &view)[1], vec![(0, 2 * BAR), (3 * BAR, 2 * BAR)]);
    assert_eq!(
        selected(cx, &view),
        vec![(0, 3 * BAR), (1, 3 * BAR)],
        "붙인 클립이 선택"
    );
    // 트랙이 모자라면 거부: T2에서 붙이면 두 번째 줄이 없다
    let before = layout(cx, &view);
    press(cx, handle, "escape j j cmd-v");
    assert_eq!(layout(cx, &view), before);
    assert!(
        last_message(cx, &view).contains("트랙"),
        "{:?}",
        messages(cx, &view)
    );
}

#[gpui_kit::test]
fn cut_then_paste_moves_clips(cx: &mut TestAppContext) {
    start(cx, "cut");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR)])]));
    press(cx, handle, "cmd-x");
    assert_eq!(layout(cx, &view)[0], vec![]);
    press(cx, handle, "ctrl-l ctrl-l cmd-v");
    assert_eq!(layout(cx, &view)[0], vec![(2 * BAR, BAR)]);
    let c = doc(cx, &view).tracks()[0].clips().next().unwrap().1.clone();
    assert_eq!(c.notes().len(), 1, "노트가 함께 간다");
}

#[gpui_kit::test]
fn paste_without_clip_clipboard_says_so(cx: &mut TestAppContext) {
    start(cx, "paste-empty");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR)])]));
    press(cx, handle, "cmd-v");
    assert_eq!(layout(cx, &view)[0], vec![(0, BAR)]);
    assert!(
        last_message(cx, &view).contains("클립 클립보드"),
        "{:?}",
        messages(cx, &view)
    );
}

#[gpui_kit::test]
fn cmd_d_and_r_duplicate_after_selection_and_select_copies(cx: &mut TestAppContext) {
    start(cx, "duplicate");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR), (BAR, 1000)])]));
    press(cx, handle, "shift-l shift-l");
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, BAR)]);
    // 폭 BAR + 1000 ≥ 한 마디 → 두 마디 뒤
    press(cx, handle, "cmd-d");
    assert_eq!(
        layout(cx, &view)[0],
        vec![(0, BAR), (BAR, 1000), (2 * BAR, BAR), (3 * BAR, 1000)]
    );
    assert_eq!(selected(cx, &view), vec![(0, 2 * BAR), (0, 3 * BAR)]);
    press(cx, handle, "r");
    assert_eq!(layout(cx, &view)[0].len(), 6);
    assert_eq!(selected(cx, &view), vec![(0, 4 * BAR), (0, 5 * BAR)]);
    // 연속 복제·반복은 undo 하나
    press(cx, handle, "cmd-z");
    assert_eq!(layout(cx, &view)[0], vec![(0, BAR), (BAR, 1000)]);
}

#[gpui_kit::test]
fn slash_splits_cursor_clip_and_cmd_j_joins_back(cx: &mut TestAppContext) {
    start(cx, "split-join");
    let (handle, view) = open(cx, project(&[(1, &[(0, 2 * BAR)])]));
    let original = doc(cx, &view).tracks()[0].clips().next().unwrap().1.clone();
    press(cx, handle, "ctrl-l /");
    assert_eq!(layout(cx, &view)[0], vec![(0, BAR), (BAR, BAR)]);
    press(cx, handle, "h cmd-j");
    assert_eq!(layout(cx, &view)[0], vec![(0, 2 * BAR)]);
    assert_eq!(
        doc(cx, &view).tracks()[0].clips().next().unwrap().1,
        &original
    );
    // 클립 시작에서의 분할은 거부
    press(cx, handle, "/");
    assert_eq!(layout(cx, &view)[0], vec![(0, 2 * BAR)]);
    assert!(
        last_message(cx, &view).contains("안쪽"),
        "{:?}",
        messages(cx, &view)
    );
    press(cx, handle, "cmd-j");
    assert!(
        last_message(cx, &view).contains("합칠"),
        "{:?}",
        messages(cx, &view)
    );
}

#[gpui_kit::test]
fn repeated_alt_l_is_one_undo(cx: &mut TestAppContext) {
    start(cx, "undo");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR)])]));
    press(cx, handle, "alt-l alt-l alt-l");
    assert_eq!(layout(cx, &view)[0], vec![(3 * BAR, BAR)]);
    press(cx, handle, "cmd-z");
    assert_eq!(layout(cx, &view)[0], vec![(0, BAR)]);
    // 다른 키가 묶음을 끊는다
    press(cx, handle, "cmd-shift-z alt-shift-l alt-l cmd-z");
    assert_eq!(layout(cx, &view)[0], vec![(3 * BAR, 2 * BAR)]);
}

#[gpui_kit::test]
fn note_and_clip_clipboards_are_separate(cx: &mut TestAppContext) {
    start(cx, "two-boards");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR)]), (1, &[(0, BAR)])]));
    // 배치 뷰에서 클립 복사 → 피아노롤에서 노트 복사 → 배치 뷰에서 붙이면 클립 클립보드(앞서 복사한 클립)
    press(cx, handle, "cmd-c enter cmd-a cmd-c v j cmd-v");
    assert_eq!(layout(cx, &view)[1], vec![(0, BAR), (BAR, BAR)]);
}
