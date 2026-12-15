//! S4-T2c 적대적 리뷰 3회차의 깨뜨리기 시험. `brk_`는 리뷰 시점에 실패하는(결함을 재현하는) 시험, `rev_`는 시도했으나
//! 깨지지 않은 경계를 고정한다. 헤드리스 창 도우미는 `arrangement_clip_keys.rs`를 본뜬다.

mod support;
use support::OpenNow as _;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::window::ProjectWindow;
use keyscore_app::{init, open_project_window};
use keyscore_core::{Channel, Clip, Note, Pitch, Project, Tick, Track, TrackColor, Velocity};

const BAR: u64 = 3840;

// ---------- 도우미 ----------

fn start(cx: &mut TestAppContext, name: &str) {
    let dir = std::env::temp_dir().join(format!("ks-rev3-s4t2c-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| {
        init(cx, dir.join("settings.json"));
        // 사람의 클립보드를 덮지 않는다
        keyscore_app::clipboard::use_named_pasteboard(cx, &format!("ks-rev3-s4t2c-{name}"));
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

fn in_arrangement(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> bool {
    cx.read(|cx| view.read(cx).mode_state().view() == keyscore_app::mode::View::Arrangement)
}

fn three_clips() -> Project {
    project(&[(1, &[(0, BAR), (BAR, BAR), (2 * BAR, BAR)])])
}

fn three_clips_twice() -> Project {
    project(&[
        (1, &[(0, BAR), (BAR, BAR), (2 * BAR, BAR)]),
        (1, &[(0, BAR), (BAR, BAR), (2 * BAR, BAR)]),
    ])
}

// ---------- 1. a00f088: 선택 넓히기의 트랙 걸음이 기준 칸을 지키는가 ----------

/// `Shift+j/k`는 `move_track` → `select_track_at` → `set_current_track`으로 트랙을 바꿔 기준 칸을 지우지만, 넓히기가
/// 이동 전에 읽고 이동 뒤 다시 둔다. 내려갔다 올라와도 기준 칸은 (T0, 0)이다.
#[gpui_kit::test]
fn rev_shift_j_k_round_trip_keeps_anchor(cx: &mut TestAppContext) {
    start(cx, "shift-jk");
    let (handle, view) = open(cx, three_clips_twice());
    press(cx, handle, "shift-l shift-j");
    assert_eq!(selected(cx, &view), vec![(0, 0), (1, 0)]);
    press(cx, handle, "shift-k");
    assert_eq!((current_index(cx, &view), cursor_tick(cx, &view)), (0, BAR));
    press(cx, handle, "shift-l");
    assert_eq!(
        selected(cx, &view),
        vec![(0, 0), (0, BAR)],
        "기준 칸 (T0, 0)이 남아야 한다"
    );
}

/// 마지막 트랙에서 `Shift+j`는 트랙이 바뀌지 않는다(`set_current_track`이 기준 칸을 건드리지 않는 길). 그래도
/// 기준 칸은 유지되고 다음 `Shift+l`이 이어서 넓힌다.
#[gpui_kit::test]
fn rev_shift_j_on_last_track_keeps_anchor(cx: &mut TestAppContext) {
    start(cx, "shift-j-last");
    let (handle, view) = open(cx, three_clips());
    press(cx, handle, "shift-l shift-j");
    assert_eq!((current_index(cx, &view), cursor_tick(cx, &view)), (0, BAR));
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    press(cx, handle, "shift-l");
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, BAR)]);
}

/// `Alt+j`(클립 트랙 옮기기)는 현재 트랙을 따라가게 하며 이제 `set_current_track`이 기준 칸을 끊는다. 옮긴 클립은
/// 선택에 그대로 남는다(선택 자체는 지우지 않는다).
#[gpui_kit::test]
fn rev_alt_j_keeps_selection_after_anchor_drop(cx: &mut TestAppContext) {
    start(cx, "alt-j");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR), (BAR, BAR)]), (1, &[])]));
    press(cx, handle, "l shift-h");
    assert_eq!(cursor_tick(cx, &view), 0, "커서가 고른 클립 안(전제)");
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    press(cx, handle, "alt-j");
    assert_eq!(current_index(cx, &view), 1);
    assert_eq!(selected(cx, &view), vec![(1, 0)]);
    // 기준 칸이 끊겼으므로 다음 `Shift+l`은 (T1, 0)에서 새로 시작한다
    press(cx, handle, "shift-l");
    assert_eq!(selected(cx, &view), vec![(1, 0)]);
}

// ---------- 2. undo가 기준 칸의 트랙을 없앨 때 ----------

/// 기준 칸이 새 트랙(T1)에 있는 채 `cmd-z`가 그 트랙을 없앤다. 현재 트랙(T0)은 그대로라 `set_current_track`도
/// `keep_current_track`도 기준 칸을 끊지 않는다. 다음 `Shift+h`는 기준 칸을 그대로 쓰다가 트랙을 못 찾아
/// 선택을 갱신하지 않고 돌아간다: 커서는 0으로 갔는데 선택은 [BAR, 2·BAR) 클립에 남는다. 결정 5절 1
/// 「커서가 움직일 때마다 선택은 기준 칸과 커서 칸의 사각형」을 어긴다.
#[gpui_kit::test]
fn brk_undo_removing_anchor_track_freezes_next_extend(cx: &mut TestAppContext) {
    start(cx, "undo-anchor-track");
    let (handle, view) = open(cx, three_clips());
    press(cx, handle, "l cmd-t");
    assert_eq!(
        current_index(cx, &view),
        1,
        "cmd-t가 새 트랙을 현재로(전제)"
    );
    assert_eq!(cursor_tick(cx, &view), BAR);
    press(cx, handle, "shift-k");
    assert_eq!(current_index(cx, &view), 0);
    assert_eq!(
        selected(cx, &view),
        vec![(0, BAR)],
        "기준 (T1, BAR) ↔ (T0, BAR)"
    );
    press(cx, handle, "cmd-z");
    assert_eq!(doc(cx, &view).tracks().len(), 1, "undo가 T1을 없앤다(전제)");
    assert_eq!(current_index(cx, &view), 0);
    assert!(in_arrangement(cx, &view));
    press(cx, handle, "shift-h");
    assert_eq!(cursor_tick(cx, &view), 0, "커서는 앞 경계로 간다");
    assert_eq!(
        selected(cx, &view),
        vec![(0, 0)],
        "선택은 (T0, BAR) ↔ (T0, 0) 사각형이어야 한다. 사라진 기준 칸 때문에 옛 선택이 남으면 안 된다"
    );
}

/// 같은 결함의 이어짐: 얼어붙은 한 걸음 뒤 기준 칸이 지워져 다음 `Shift+이동`은 새 기준에서 시작한다. 두 번
/// 넓혔는데 첫 걸음의 클립이 선택에서 빠진다.
#[gpui_kit::test]
fn brk_undo_removing_anchor_track_drops_first_extend_step(cx: &mut TestAppContext) {
    start(cx, "undo-anchor-track-2");
    let (handle, view) = open(cx, three_clips());
    press(cx, handle, "cmd-t shift-k");
    assert_eq!((current_index(cx, &view), cursor_tick(cx, &view)), (0, 0));
    press(cx, handle, "cmd-z");
    assert_eq!(doc(cx, &view).tracks().len(), 1);
    press(cx, handle, "shift-l shift-l");
    assert_eq!(cursor_tick(cx, &view), 2 * BAR);
    assert_eq!(
        selected(cx, &view),
        vec![(0, 0), (0, BAR)],
        "(T0, 0)에서 두 번 넓혔으니 앞 두 클립"
    );
}
