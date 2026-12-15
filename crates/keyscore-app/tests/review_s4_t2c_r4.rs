//! S4-T2c 적대적 리뷰 4회차(좁은 확인, 결정 2026-12-11-s4-t2c-review-limit.md A). 범위는 9e41a71의
//! `extend_selection` 기준 트랙 확인뿐이다. `brk_`는 리뷰 시점에 실패하는 시험, `rev_`는 시도했으나 깨지지 않은
//! 경계를 고정한다. 도우미는 `review_s4_t2c_r3.rs`를 본뜬다.

mod support;
use support::OpenNow as _;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Action, AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::actions::{edit, track};
use keyscore_app::window::ProjectWindow;
use keyscore_app::{init, open_project_window};
use keyscore_core::{Channel, Clip, Note, Pitch, Project, Tick, Track, TrackColor, Velocity};

const BAR: u64 = 3840;

// ---------- 도우미 ----------

fn start(cx: &mut TestAppContext, name: &str) {
    let dir = std::env::temp_dir().join(format!("ks-rev4-s4t2c-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| {
        init(cx, dir.join("settings.json"));
        // 사람의 클립보드를 덮지 않는다
        keyscore_app::clipboard::use_named_pasteboard(cx, &format!("ks-rev4-s4t2c-{name}"));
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

/// 기본 키가 없는 메뉴 명령(트랙 삭제·순서 바꾸기)과 redo는 포커스로 Action을 보낸다.
fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, action: impl Action) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_action(Box::new(action), cx);
    })
    .unwrap();
    cx.run_until_parked();
    render(cx, handle);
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

fn three_clips() -> Project {
    project(&[(1, &[(0, BAR), (BAR, BAR), (2 * BAR, BAR)])])
}

fn two_tracks() -> Project {
    project(&[
        (1, &[(0, BAR), (BAR, BAR), (2 * BAR, BAR)]),
        (1, &[(0, BAR), (BAR, BAR), (2 * BAR, BAR)]),
    ])
}

fn three_tracks() -> Project {
    project(&[
        (1, &[(0, BAR), (BAR, BAR), (2 * BAR, BAR)]),
        (1, &[(0, BAR), (BAR, BAR), (2 * BAR, BAR)]),
        (1, &[(0, BAR), (BAR, BAR), (2 * BAR, BAR)]),
    ])
}

// ---------- 1. 3회차 재현의 이웃: 기준 트랙이 사라졌다 돌아올 때 ----------

/// 3회차 재현과 같은 길에서 기준 트랙(T1)이 사라진 사이 넓히기 없이 redo로 돌아오면, 기준 칸은 끊긴 적이
/// 없으므로(결정 5절 1이 기준 칸을 지우는 것은 수식키 없는 이동·`Cmd+A`) 다음 넓히기는 (T1, 0)에서 이어진다.
/// 9e41a71의 확인은 지금 문서에서 트랙을 찾으므로 돌아온 트랙을 다시 기준으로 쓴다.
#[gpui_kit::test]
fn rev_anchor_track_back_by_undo_keeps_anchor(cx: &mut TestAppContext) {
    start(cx, "anchor-back");
    let (handle, view) = open(cx, two_tracks());
    // T1을 지우고 되돌려 redo 기록에 「T1 지우기」를 둔다
    press(cx, handle, "j");
    run(cx, handle, track::Delete);
    assert_eq!(doc(cx, &view).tracks().len(), 1, "T1 삭제(전제)");
    press(cx, handle, "cmd-z");
    assert_eq!(doc(cx, &view).tracks().len(), 2, "T1 복구(전제)");
    press(cx, handle, "j shift-k");
    assert_eq!((current_index(cx, &view), cursor_tick(cx, &view)), (0, 0));
    assert_eq!(selected(cx, &view), vec![(0, 0), (1, 0)], "기준 (T1, 0)");
    run(cx, handle, edit::Redo);
    assert_eq!(
        doc(cx, &view).tracks().len(),
        1,
        "redo가 기준 트랙을 없앤다(전제)"
    );
    assert_eq!(current_index(cx, &view), 0);
    press(cx, handle, "cmd-z");
    assert_eq!(
        doc(cx, &view).tracks().len(),
        2,
        "기준 트랙이 돌아온다(전제)"
    );
    press(cx, handle, "shift-l");
    assert_eq!(cursor_tick(cx, &view), BAR);
    assert_eq!(
        selected(cx, &view),
        vec![(0, 0), (1, 0)],
        "돌아온 기준 (T1, 0) ↔ (T0, BAR) 사각형"
    );
}

/// 기준 트랙이 redo로 사라진 동안 넓히면 지금 칸에서 다시 시작하고(9e41a71), 그 새 기준은 트랙이 돌아온 뒤에도
/// 유지된다. 옛 기준 (T1, 0)이 되살아나면 안 된다.
#[gpui_kit::test]
fn rev_extend_while_anchor_track_gone_then_back_keeps_new_anchor(cx: &mut TestAppContext) {
    start(cx, "anchor-gone-then-back");
    let (handle, view) = open(cx, two_tracks());
    press(cx, handle, "j");
    run(cx, handle, track::Delete);
    press(cx, handle, "cmd-z j shift-k");
    assert_eq!(
        selected(cx, &view),
        vec![(0, 0), (1, 0)],
        "기준 (T1, 0)(전제)"
    );
    run(cx, handle, edit::Redo);
    assert_eq!(doc(cx, &view).tracks().len(), 1);
    press(cx, handle, "shift-l");
    assert_eq!(cursor_tick(cx, &view), BAR);
    assert_eq!(selected(cx, &view), vec![(0, 0)], "(T0, 0)에서 다시 시작");
    press(cx, handle, "cmd-z");
    assert_eq!(doc(cx, &view).tracks().len(), 2);
    press(cx, handle, "shift-l");
    assert_eq!(cursor_tick(cx, &view), 2 * BAR);
    assert_eq!(
        selected(cx, &view),
        vec![(0, 0), (0, BAR)],
        "새 기준 (T0, 0) ↔ (T0, 2·BAR). 돌아온 T1은 사각형 밖"
    );
}

// ---------- 2. 트랙 삭제 키 ----------

/// 트랙 삭제는 현재 트랙만 지운다. 기준 칸이 다른 트랙(T1)에 있고 현재 트랙(T0)을 지우면 현재 트랙이 T1로 바뀌어
/// (`select_track_at` → `set_current_track`) 기준 칸이 끊긴다. 다음 넓히기는 지금 칸 (T1', 0)에서 시작한다.
#[gpui_kit::test]
fn rev_track_delete_of_current_restarts_extend(cx: &mut TestAppContext) {
    start(cx, "delete-current");
    let (handle, view) = open(cx, two_tracks());
    press(cx, handle, "j shift-k");
    assert_eq!(selected(cx, &view), vec![(0, 0), (1, 0)]);
    run(cx, handle, track::Delete);
    assert_eq!(doc(cx, &view).tracks().len(), 1);
    assert_eq!(current_index(cx, &view), 0);
    press(cx, handle, "shift-l");
    assert_eq!(cursor_tick(cx, &view), BAR);
    assert_eq!(selected(cx, &view), vec![(0, 0)], "(T1, 0)에서 다시 시작");
}

/// 기준 트랙이 곧 현재 트랙인 채 지워져도(기준 칸 = 현재 칸, 한 걸음 넓힌 뒤) 다음 넓히기는 새 현재 칸에서 시작한다.
#[gpui_kit::test]
fn rev_track_delete_of_anchor_track_restarts_extend(cx: &mut TestAppContext) {
    start(cx, "delete-anchor");
    let (handle, view) = open(cx, three_tracks());
    press(cx, handle, "j shift-l");
    assert_eq!(selected(cx, &view), vec![(1, 0)], "기준 (T1, 0)(전제)");
    run(cx, handle, track::Delete);
    assert_eq!(doc(cx, &view).tracks().len(), 2);
    assert_eq!(current_index(cx, &view), 1, "지운 자리의 트랙(T2)");
    press(cx, handle, "shift-l");
    assert_eq!(cursor_tick(cx, &view), 2 * BAR);
    assert_eq!(
        selected(cx, &view),
        vec![(1, BAR)],
        "(T2, BAR)에서 다시 시작"
    );
}

// ---------- 3. 트랙 순서 바꾸기 ----------

/// 트랙 순서 바꾸기는 id를 그대로 두므로 기준 트랙이 「사라지지」 않는다. 기준 (T0, 0), 커서 (T1, 0)에서 T1을
/// 아래로 옮기면 행이 T0, T2, T1이 된다. 다음 넓히기는 기준 칸과 커서 칸(행 0과 2)의 사각형이므로 가운데 T2의
/// 클립도 들어간다. 결정 5절 1의 「기준 칸과 커서 칸이 이루는 사각형」을 지금 행으로 읽은 결과와 같다.
#[gpui_kit::test]
fn rev_track_reorder_keeps_anchor_by_id(cx: &mut TestAppContext) {
    start(cx, "reorder");
    let (handle, view) = open(cx, three_tracks());
    press(cx, handle, "shift-j");
    assert_eq!(selected(cx, &view), vec![(0, 0), (1, 0)]);
    run(cx, handle, track::MoveDown);
    assert_eq!(current_index(cx, &view), 2, "T1이 맨 아래로(전제)");
    press(cx, handle, "shift-l");
    assert_eq!(cursor_tick(cx, &view), BAR);
    assert_eq!(selected(cx, &view), vec![(0, 0), (1, 0), (2, 0)]);
}

/// 기준 트랙 자체가 순서 바꾸기로 행을 옮겨도(현재 트랙 = 기준 트랙) 기준 칸은 id로 남는다.
#[gpui_kit::test]
fn rev_track_reorder_of_anchor_track_keeps_anchor(cx: &mut TestAppContext) {
    start(cx, "reorder-anchor");
    let (handle, view) = open(cx, three_tracks());
    press(cx, handle, "shift-l");
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    run(cx, handle, track::MoveDown);
    assert_eq!(current_index(cx, &view), 1, "T0이 행 1로(전제)");
    press(cx, handle, "shift-l");
    assert_eq!(cursor_tick(cx, &view), 2 * BAR);
    assert_eq!(
        selected(cx, &view),
        vec![(1, 0), (1, BAR)],
        "기준 (T0, 0)에서 이어서"
    );
}

// ---------- 4. 수정이 보통 넓히기를 깨뜨리지 않는가 ----------

/// 트랙 변경 없는 문서 편집(클립 밀기 undo 등)은 기준 트랙을 남기므로 확인을 지난다. 여러 축 넓히기가 그대로다.
#[gpui_kit::test]
fn rev_plain_extend_unchanged(cx: &mut TestAppContext) {
    start(cx, "plain");
    let (handle, view) = open(cx, three_tracks());
    press(cx, handle, "shift-l shift-j shift-l shift-j");
    assert_eq!(
        (current_index(cx, &view), cursor_tick(cx, &view)),
        (2, 2 * BAR)
    );
    assert_eq!(
        selected(cx, &view),
        vec![(0, 0), (0, BAR), (1, 0), (1, BAR), (2, 0), (2, BAR)]
    );
    press(cx, handle, "shift-k shift-h");
    assert_eq!(selected(cx, &view), vec![(0, 0), (1, 0)]);
}

/// 기준 트랙이 아닌 트랙을 undo가 없애면 기준은 그대로 이어진다(확인이 너무 넓게 끊지 않는다).
#[gpui_kit::test]
fn rev_undo_removing_other_track_keeps_anchor(cx: &mut TestAppContext) {
    start(cx, "undo-other");
    let (handle, view) = open(cx, three_clips());
    // 새 트랙 T1을 만들고 T0으로 돌아와 기준 (T0, 0)을 잡는다
    press(cx, handle, "cmd-t k shift-l");
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    press(cx, handle, "cmd-z");
    assert_eq!(doc(cx, &view).tracks().len(), 1);
    press(cx, handle, "shift-l");
    assert_eq!(cursor_tick(cx, &view), 2 * BAR);
    assert_eq!(
        selected(cx, &view),
        vec![(0, 0), (0, BAR)],
        "기준 (T0, 0)에서 이어서"
    );
}

// ---------- 5. 3회차 재현의 다른 걸음 ----------

/// 3회차 재현을 `Shift+j/k`(트랙 걸음)로 바꾼다. 기준 트랙이 사라진 뒤 `Shift+j`가 끝 트랙이라 제자리여도,
/// 넓히기는 지금 칸에서 다시 시작해 선택을 갱신한다.
#[gpui_kit::test]
fn rev_undo_removing_anchor_track_then_track_step(cx: &mut TestAppContext) {
    start(cx, "undo-anchor-track-step");
    let (handle, view) = open(cx, three_clips());
    press(cx, handle, "l cmd-t shift-k");
    assert_eq!(selected(cx, &view), vec![(0, BAR)]);
    press(cx, handle, "cmd-z");
    assert_eq!(doc(cx, &view).tracks().len(), 1);
    press(cx, handle, "shift-j");
    assert_eq!((current_index(cx, &view), cursor_tick(cx, &view)), (0, BAR));
    assert_eq!(selected(cx, &view), vec![(0, BAR)]);
    press(cx, handle, "shift-l shift-l");
    assert_eq!(cursor_tick(cx, &view), 3 * BAR);
    assert_eq!(
        selected(cx, &view),
        vec![(0, BAR), (0, 2 * BAR)],
        "새 기준 (T0, BAR)에서 이어서"
    );
}
