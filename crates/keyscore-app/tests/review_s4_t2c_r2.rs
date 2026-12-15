//! S4-T2c 적대적 리뷰 2회차의 깨뜨리기 시험. `brk_`는 리뷰 시점에 실패하는(결함을 재현하는) 시험, `rev_`는 시도했으나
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
    let dir = std::env::temp_dir().join(format!("ks-rev2-s4t2c-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| {
        init(cx, dir.join("settings.json"));
        // 사람의 클립보드를 덮지 않는다
        keyscore_app::clipboard::use_named_pasteboard(cx, &format!("ks-rev2-s4t2c-{name}"));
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

fn three_clips_and_empty_track() -> Project {
    project(&[(1, &[(0, BAR), (BAR, BAR), (2 * BAR, BAR)]), (1, &[])])
}

// ---------- 1. 기준 칸: 커서 이동을 거치지 않는 트랙 바꾸기 ----------

/// 리뷰 1 지적 1의 같은 결함이 남은 길. `tab`/`shift-tab`(`track::Next/Prev`)은 `select_track_at`만 불러
/// `cursor_moved_quietly(false)`를 지나지 않는다. 다른 트랙에 갔다가 같은 칸으로 돌아오면 옛 기준 칸(0틱)이 살아난다.
#[gpui_kit::test]
fn brk_tab_round_trip_keeps_old_extend_anchor(cx: &mut TestAppContext) {
    start(cx, "anchor-tab");
    let (handle, view) = open(cx, three_clips_and_empty_track());
    press(cx, handle, "shift-l");
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    press(cx, handle, "tab");
    assert_eq!(current_index(cx, &view), 1, "tab이 다음 트랙으로(전제)");
    press(cx, handle, "shift-tab");
    assert_eq!((current_index(cx, &view), cursor_tick(cx, &view)), (0, BAR));
    press(cx, handle, "shift-l");
    assert_eq!(
        selected(cx, &view),
        vec![(0, BAR)],
        "수식키 없는 트랙 이동 뒤라 새 기준 칸(T0, BAR)에서 시작해야 한다"
    );
}

/// 같은 결함의 다른 길: `ctrl-j`/`ctrl-k`(`cursor::LastTrack/FirstTrack`, 배치 뷰 기본 키).
#[gpui_kit::test]
fn brk_last_first_track_round_trip_keeps_old_extend_anchor(cx: &mut TestAppContext) {
    start(cx, "anchor-ctrl-jk");
    let (handle, view) = open(cx, three_clips_and_empty_track());
    press(cx, handle, "shift-l ctrl-j");
    assert_eq!(
        current_index(cx, &view),
        1,
        "ctrl-j가 마지막 트랙으로(전제)"
    );
    press(cx, handle, "ctrl-k");
    assert_eq!((current_index(cx, &view), cursor_tick(cx, &view)), (0, BAR));
    press(cx, handle, "shift-l");
    assert_eq!(selected(cx, &view), vec![(0, BAR)]);
}

// ---------- 2. 수정이 넓히기 자체를 깨지 않는가 ----------

/// `Shift+이동`의 한 걸음은 `cursor_moved_quietly(false)`를 지나 기준 칸이 지워지지만, 이동 전에 읽고 이동 뒤 다시
/// 둔다. 가로·세로를 섞어도 기준 칸은 첫 자리(T0, 0)다.
#[gpui_kit::test]
fn rev_shift_extend_mixed_axes_keeps_first_anchor(cx: &mut TestAppContext) {
    start(cx, "mixed-axes");
    let (handle, view) = open(
        cx,
        project(&[(1, &[(0, BAR), (BAR, BAR)]), (1, &[(0, BAR), (BAR, BAR)])]),
    );
    press(cx, handle, "shift-l shift-j");
    assert_eq!((current_index(cx, &view), cursor_tick(cx, &view)), (1, BAR));
    assert_eq!(selected(cx, &view), vec![(0, 0), (1, 0)]);
    press(cx, handle, "shift-l");
    assert_eq!(
        selected(cx, &view),
        vec![(0, 0), (0, BAR), (1, 0), (1, BAR)]
    );
    press(cx, handle, "shift-k shift-h");
    assert_eq!((current_index(cx, &view), cursor_tick(cx, &view)), (0, BAR));
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
}

/// 선택이 비는 `Shift+이동`(빈 트랙)은 FSM이 선택 없는 상태로 바뀌어 모드 전환 쪽 지우기(지적 2 수정)를 지나도
/// 기준 칸을 잃지 않는다: 빈 T1에서 시작해 T0으로 넓히면 기준(T1, 0)에서 사각형이 된다.
#[gpui_kit::test]
fn rev_empty_extend_then_extend_keeps_anchor(cx: &mut TestAppContext) {
    start(cx, "empty-first");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR), (BAR, BAR)]), (1, &[])]));
    press(cx, handle, "j shift-l");
    assert_eq!(selected(cx, &view), vec![], "빈 트랙이라 선택 없음(전제)");
    press(cx, handle, "shift-k");
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    press(cx, handle, "shift-l");
    // 커서는 (T0, 0)에서 다음 경계 BAR로. 사각형은 기준(T1, 0) ↔ (T0, BAR).
    assert_eq!(cursor_tick(cx, &view), BAR);
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    press(cx, handle, "shift-l");
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, BAR)]);
}

/// 피아노롤 노트 선택의 기준 칸은 `cursor_moved(true)`라 그대로다(수정이 피아노롤 `Shift+이동`을 건드리지 않는다).
#[gpui_kit::test]
fn rev_piano_roll_shift_extend_keeps_note_anchor(cx: &mut TestAppContext) {
    start(cx, "pianoroll-anchor");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR)])]));
    press(cx, handle, "v");
    assert!(!in_arrangement(cx, &view));
    let before = cx.read(|cx| view.read(cx).piano_roll().cursor());
    press(cx, handle, "shift-right shift-right");
    let anchor = cx.read(|cx| view.read(cx).piano_roll().anchor());
    assert_eq!(anchor, Some(before), "기준 칸은 첫 자리");
    press(cx, handle, "right");
    assert!(
        cx.read(|cx| view.read(cx).piano_roll().anchor().is_none()),
        "수식키 없는 이동은 피아노롤 기준 칸을 지운다"
    );
}
