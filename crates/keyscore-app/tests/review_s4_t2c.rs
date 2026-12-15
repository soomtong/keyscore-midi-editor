//! S4-T2c 적대적 리뷰 1회차의 깨뜨리기 시험. `brk_`는 리뷰 시점에 실패하는(결함을 재현하는) 시험, `rev_`는 시도했으나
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
    let dir = std::env::temp_dir().join(format!("ks-rev-s4t2c-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| {
        init(cx, dir.join("settings.json"));
        // 사람의 클립보드를 덮지 않는다
        keyscore_app::clipboard::use_named_pasteboard(cx, &format!("ks-rev-s4t2c-{name}"));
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

fn in_arrangement(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> bool {
    cx.read(|cx| view.read(cx).mode_state().view() == keyscore_app::mode::View::Arrangement)
}

fn focus_in_input(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    cx.update_window(handle, |_, window, _| {
        window.context_stack().iter().any(|c| c.contains("Input"))
    })
    .unwrap()
}

// ---------- 1. 선택 넓히기의 기준 칸 ----------

/// 결정 5절 1 「수식키 없는 이동은 기준 칸을 지운다(피아노롤과 같다)」. `l h`로 나갔다가 같은 칸으로 돌아오면
/// 기준 칸이 살아 있어 다음 `Shift+l`이 옛 기준(0틱)에서 사각형을 만든다.
#[gpui_kit::test]
fn brk_plain_move_away_and_back_keeps_old_extend_anchor(cx: &mut TestAppContext) {
    start(cx, "anchor-lh");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR), (BAR, BAR), (2 * BAR, BAR)])]));
    press(cx, handle, "shift-l");
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    assert_eq!(cursor_tick(cx, &view), BAR);
    // 수식키 없는 이동으로 나갔다가 같은 칸으로
    press(cx, handle, "l h");
    assert_eq!(cursor_tick(cx, &view), BAR);
    press(cx, handle, "shift-l");
    assert_eq!(
        selected(cx, &view),
        vec![(0, BAR)],
        "새 기준 칸(BAR)에서 시작해야 한다: 사각형 [BAR, 2BAR)"
    );
}

/// 같은 결함의 다른 길: 트랙 위아래(`j k`)로 갔다 오기.
#[gpui_kit::test]
fn brk_plain_track_move_and_back_keeps_old_extend_anchor(cx: &mut TestAppContext) {
    start(cx, "anchor-jk");
    let (handle, view) = open(
        cx,
        project(&[(1, &[(0, BAR), (BAR, BAR), (2 * BAR, BAR)]), (1, &[])]),
    );
    press(cx, handle, "shift-l j k shift-l");
    assert_eq!(cursor_tick(cx, &view), 2 * BAR);
    assert_eq!(selected(cx, &view), vec![(0, BAR)]);
}

/// 뷰 전환은 FSM이 클립 선택을 비우지만 기준 칸은 남는다. 돌아와 같은 칸에서 `Shift+l`을 누르면 비워진 선택의
/// 옛 기준에서 다시 넓어진다.
#[gpui_kit::test]
fn brk_view_round_trip_clears_selection_but_keeps_extend_anchor(cx: &mut TestAppContext) {
    start(cx, "anchor-view");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR), (BAR, BAR), (2 * BAR, BAR)])]));
    press(cx, handle, "shift-l");
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    press(cx, handle, "v");
    assert!(!in_arrangement(cx, &view));
    press(cx, handle, "v");
    assert!(in_arrangement(cx, &view));
    assert_eq!(selected(cx, &view), vec![], "뷰 전환이 선택을 비웠다(전제)");
    assert_eq!(cursor_tick(cx, &view), BAR, "커서는 그대로(전제)");
    press(cx, handle, "shift-l");
    assert_eq!(selected(cx, &view), vec![(0, BAR)]);
}

/// 같은 틱의 `Shift+j`: 커서가 T0 두 클립의 경계(BAR)에 있을 때 반열린 구간이라 BAR에서 시작하는 클립만.
#[gpui_kit::test]
fn rev_shift_j_on_shared_boundary_takes_only_clip_starting_there(cx: &mut TestAppContext) {
    start(cx, "same-tick");
    let (handle, view) = open(
        cx,
        project(&[(1, &[(0, BAR), (BAR, BAR)]), (1, &[(0, BAR), (BAR, BAR)])]),
    );
    press(cx, handle, "l shift-j");
    assert_eq!(cursor_tick(cx, &view), BAR);
    assert_eq!(selected(cx, &view), vec![(0, BAR), (1, BAR)]);
}

/// 경계가 없는 `Shift+l`(마지막 클립 끝 뒤)은 이어 가던 선택을 그대로 둔다.
#[gpui_kit::test]
fn rev_shift_l_without_boundary_keeps_extended_selection(cx: &mut TestAppContext) {
    start(cx, "no-boundary");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR), (BAR, BAR)])]));
    press(cx, handle, "shift-l shift-l");
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, BAR)]);
    press(cx, handle, "shift-l shift-l");
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, BAR)]);
}

// ---------- 2. 대상·커서·트랙 따라가기 ----------

/// 선택이 다른 트랙에 있으면 선택이 대상이고 커서·현재 트랙은 그대로다.
#[gpui_kit::test]
fn rev_nudge_selection_on_other_track_leaves_cursor(cx: &mut TestAppContext) {
    start(cx, "other-track");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR)]), (1, &[(0, BAR)])]));
    press(cx, handle, "shift-l j alt-l");
    assert_eq!(layout(cx, &view), vec![vec![(BAR, BAR)], vec![(0, BAR)]]);
    assert_eq!((current_index(cx, &view), cursor_tick(cx, &view)), (1, BAR));
    assert_eq!(selected(cx, &view), vec![(0, BAR)]);
}

/// 두 트랙에 걸친 선택을 아래로: 선택이 새 트랙으로 다시 만들어지고, 커서 클립이 든 현재 트랙이 따라간다.
#[gpui_kit::test]
fn rev_move_two_track_selection_down_rebuilds_selection(cx: &mut TestAppContext) {
    start(cx, "two-track");
    let (handle, view) = open(
        cx,
        project(&[(1, &[(0, BAR)]), (1, &[(0, BAR)]), (1, &[]), (1, &[])]),
    );
    press(cx, handle, "shift-j");
    assert_eq!(selected(cx, &view), vec![(0, 0), (1, 0)]);
    assert_eq!(current_index(cx, &view), 1);
    press(cx, handle, "alt-j");
    assert_eq!(
        layout(cx, &view),
        vec![vec![], vec![(0, BAR)], vec![(0, BAR)], vec![]]
    );
    assert_eq!(selected(cx, &view), vec![(1, 0), (2, 0)]);
    assert_eq!(current_index(cx, &view), 2);
    // 연속 alt-j는 undo 하나
    press(cx, handle, "alt-j cmd-z");
    assert_eq!(
        layout(cx, &view),
        vec![vec![(0, BAR)], vec![(0, BAR)], vec![], vec![]]
    );
}

// ---------- 3. 클립보드·붙여넣기 ----------

/// 커서가 목적지 트랙 클립 한가운데이면 기준 자리가 그 끝으로 옮겨지고, 그 자리의 새 클립이 선택된다.
#[gpui_kit::test]
fn rev_paste_inside_clip_selects_clip_at_moved_base(cx: &mut TestAppContext) {
    start(cx, "paste-mid");
    let (handle, view) = open(cx, project(&[(1, &[(0, 2 * BAR)])]));
    press(cx, handle, "cmd-c ctrl-l cmd-v");
    assert_eq!(layout(cx, &view)[0], vec![(0, 2 * BAR), (2 * BAR, 2 * BAR)]);
    assert_eq!(selected(cx, &view), vec![(0, 2 * BAR)]);
}

/// 배치 뷰의 클립 복사가 피아노롤의 노트 클립보드를 바꾸지 않는다(반대 방향은 구현자 시험에 있다).
#[gpui_kit::test]
fn rev_clip_copy_leaves_note_clipboard(cx: &mut TestAppContext) {
    start(cx, "boards-rev");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR)])]));
    // 피아노롤에서 노트(0틱, 240) 복사 → 배치 뷰에서 클립 복사 → 피아노롤에서 붙이면 노트 하나가 더
    press(cx, handle, "enter cmd-a cmd-c v cmd-c enter");
    assert!(!in_arrangement(cx, &view));
    let before = doc(cx, &view).tracks()[0]
        .clips()
        .next()
        .unwrap()
        .1
        .notes()
        .len();
    press(cx, handle, "escape l l cmd-v");
    let p = doc(cx, &view);
    assert_eq!(p.tracks()[0].clips().count(), 1, "클립이 붙지 않는다");
    assert_eq!(
        p.tracks()[0].clips().next().unwrap().1.notes().len(),
        before + 1
    );
}

/// 입력란(팔레트 질의)에 포커스가 있으면 클립 키가 문서를 바꾸지 않는다.
#[gpui_kit::test]
fn rev_palette_input_focus_blocks_clip_keys(cx: &mut TestAppContext) {
    start(cx, "input-focus");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR)])]));
    press(cx, handle, "cmd-c cmd-shift-p");
    assert!(focus_in_input(cx, handle), "팔레트 입력란 포커스(전제)");
    let before = layout(cx, &view);
    press(cx, handle, "cmd-v cmd-d cmd-x");
    assert_eq!(layout(cx, &view), before);
}

// ---------- 4. undo 묶음 ----------

/// 배치 뷰는 `Cmd+D` 뒤 `r`을 한 undo로 묶고 피아노롤은 따로 둔다(같은 키 쌍, 다른 묶음 규칙). 현재 동작을 고정한다.
#[gpui_kit::test]
fn rev_cmd_d_then_r_coalesce_differs_between_views(cx: &mut TestAppContext) {
    start(cx, "dup-coalesce");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR)])]));
    // 피아노롤: 노트 하나(0, 240) → Cmd+D, r → undo 하나는 r만 되돌린다
    press(cx, handle, "enter cmd-a cmd-d r cmd-z");
    let notes = doc(cx, &view).tracks()[0]
        .clips()
        .next()
        .unwrap()
        .1
        .notes()
        .len();
    assert_eq!(notes, 2, "피아노롤: Cmd+D와 r은 다른 묶음");
    press(cx, handle, "cmd-z v escape");
    assert!(in_arrangement(cx, &view));
    // 배치 뷰: Cmd+D, r → undo 하나가 둘 다 되돌린다
    press(cx, handle, "cmd-d r cmd-z");
    assert_eq!(layout(cx, &view)[0], vec![(0, BAR)], "배치 뷰: 한 묶음");
}

// ---------- 5. 남은 「아직 없다」 문구 ----------

/// 배치 뷰에서 클립 키로 처리되지 않는 편집(`.` 등)은 여전히 「배치 뷰의 클립 편집(삭제·복사·붙여넣기·복제·
/// 분할·길이 등)은 아직 없다」라고 말한다. 이 Task 뒤에는 거짓 안내다.
#[gpui_kit::test]
fn brk_unrouted_edit_in_arrangement_says_clip_editing_is_missing(cx: &mut TestAppContext) {
    start(cx, "stale-msg");
    let (handle, view) = open(cx, project(&[(1, &[(0, BAR)])]));
    press(cx, handle, ".");
    let said = last_message(cx, &view);
    assert!(
        !said.contains("아직 없다") || !said.contains("삭제·복사·붙여넣기·복제·분할"),
        "{said}"
    );
}

// ---------- 6. 트랙 옮기기 경고 문구 ----------

/// 결정 5절 7 「여러 클립이면 다른 쌍마다」. 트랙 쌍은 다르지만 채널 쌍이 같으면(T0→T1, T2→T3 모두 1 → 2) 같은 문구가
/// 두 번 나왔다. 제안 5를 받아들여 같은 문구는 한 번만 낸다(구현자가 기대값을 고침).
#[gpui_kit::test]
fn rev_move_warning_repeats_same_channel_pair(cx: &mut TestAppContext) {
    start(cx, "warn-dup");
    let (handle, view) = open(
        cx,
        project(&[(1, &[(0, BAR)]), (2, &[]), (1, &[(0, BAR)]), (2, &[])]),
    );
    press(cx, handle, "shift-j shift-j alt-j");
    assert_eq!(
        layout(cx, &view),
        vec![vec![], vec![(0, BAR)], vec![], vec![(0, BAR)]]
    );
    assert_eq!(last_message(cx, &view), "클립 옮김: 채널 1 → 2");
}
