//! S4-T2d 적대적 리뷰 1회차의 깨뜨리기 시험. `brk_`는 리뷰 시점에 실패하는(결함을 재현하는) 시험, `rev_`는 시도했으나
//! 깨지지 않은 경계를 고정한다. 헤드리스 창 도우미는 `arrangement_vim.rs`를 본뜬다.

mod support;
use support::OpenNow as _;

use std::time::Duration;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::keymap::{self, Preset};
use keyscore_app::mode::{Mode, View};
use keyscore_app::pianoroll::Cursor;
use keyscore_app::pianoroll::vim::VisualKind;
use keyscore_app::window::ProjectWindow;
use keyscore_app::{clipboard, init, open_project_window};
use keyscore_core::{Channel, Clip, Note, Pitch, Project, Tick, Track, TrackColor, Velocity};

const BAR: u64 = 3840;

// ---------- 도우미 ----------

fn start(cx: &mut TestAppContext, name: &str, preset: Preset) {
    let dir = std::env::temp_dir().join(format!("ks-rev1-s4t2d-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| {
        init(cx, dir.join("settings.json"));
        clipboard::use_named_pasteboard(
            cx,
            &format!("ks-rev1-s4t2d-{}-{name}", std::process::id()),
        );
        if preset == Preset::Vim {
            keymap::set_preset(cx, Preset::Vim);
        }
    });
}

fn clip(start: u64, len: u64) -> Clip {
    let mut clip = Clip::new(Tick::new(start), len).unwrap();
    clip.insert_note(
        Note::new(
            Tick::ZERO,
            240,
            Pitch::new(72).unwrap(),
            Velocity::from_midi1(100).unwrap(),
        )
        .unwrap(),
    )
    .unwrap();
    clip
}

/// T0: A [0, 1마디) B [1, 2마디) C [3, 4마디). T1: D [0, 2마디). T2: E [2, 3마디).
fn fixture() -> Project {
    let mut project = Project::new();
    let tracks: [&[(u64, u64)]; 3] = [
        &[(0, BAR), (BAR, BAR), (3 * BAR, BAR)],
        &[(0, 2 * BAR)],
        &[(2 * BAR, BAR)],
    ];
    for (i, clips) in tracks.iter().enumerate() {
        let mut t = Track::new(
            format!("T{i}"),
            Channel::new(1).unwrap(),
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

fn setup_with(
    cx: &mut TestAppContext,
    name: &str,
    preset: Preset,
) -> (AnyWindowHandle, Entity<ProjectWindow>) {
    start(cx, name, preset);
    let (handle, view) = cx
        .open_now(|cx| open_project_window(fixture(), cx))
        .unwrap();
    cx.update_window(handle, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    render(cx, handle);
    assert_eq!(
        cx.read(|cx| view.read(cx).mode_state().view()),
        View::Arrangement
    );
    (handle, view)
}

fn setup(cx: &mut TestAppContext, name: &str) -> (AnyWindowHandle, Entity<ProjectWindow>) {
    setup_with(cx, name, Preset::Vim)
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    cx.run_until_parked();
    render(cx, handle);
}

/// 시퀀스 대기 시간(1 s)을 넘긴다.
fn wait(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.executor().advance_clock(Duration::from_millis(1100));
    cx.run_until_parked();
    render(cx, handle);
}

fn set_tick(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    view: &Entity<ProjectWindow>,
    tick: u64,
) {
    cx.update(|cx| {
        let pr = view.read(cx).piano_roll();
        let c = pr.cursor();
        pr.set_cursor(Cursor {
            tick: Tick::new(tick),
            ..c
        });
    });
    render(cx, handle);
}

fn tick(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> u64 {
    cx.read(|cx| view.read(cx).piano_roll().cursor().tick.get())
}

fn row(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> usize {
    cx.read(|cx| {
        let this = view.read(cx);
        let id = this.current_track().unwrap();
        this.document().read(cx).project().track_index(id).unwrap()
    })
}

fn doc(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Project {
    cx.read(|cx| view.read(cx).document().read(cx).project().clone())
}

/// 트랙마다 (시작, 길이).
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

fn original() -> Vec<Vec<(u64, u64)>> {
    vec![
        vec![(0, BAR), (BAR, BAR), (3 * BAR, BAR)],
        vec![(0, 2 * BAR)],
        vec![(2 * BAR, BAR)],
    ]
}

/// 선택을 (트랙 번호, 시작)으로.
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

fn visual(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Option<VisualKind> {
    cx.read(|cx| view.read(cx).arrangement_visual())
}

fn pending(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> bool {
    cx.read(|cx| view.read(cx).pending_operator().is_some())
}

fn mode(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Mode {
    cx.read(|cx| view.read(cx).mode_state().mode())
}

fn path(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Vec<&'static str> {
    cx.read(|cx| view.read(cx).context_path().to_vec())
}

fn status_mode(cx: &mut TestAppContext, handle: AnyWindowHandle) -> String {
    cx.update_window(handle, |_, window, _| {
        window
            .find("status-mode")
            .label()
            .unwrap_or_default()
            .to_owned()
    })
    .unwrap()
}

fn last_message(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> String {
    cx.read(|cx| {
        view.read(cx)
            .messages()
            .last()
            .map_or_else(String::new, ToString::to_string)
    })
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, action: impl gpui_kit::Action) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_action(Box::new(action), cx);
    })
    .unwrap();
    cx.run_until_parked();
    render(cx, handle);
}

fn view_of(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> View {
    cx.read(|cx| view.read(cx).mode_state().view())
}

/// 트랙마다 클립마다 노트 수.
fn note_counts(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Vec<Vec<usize>> {
    doc(cx, view)
        .tracks()
        .iter()
        .map(|t| t.clips().map(|(_, c)| c.notes().len()).collect())
        .collect()
}

// ---------- 비주얼 중 문서 변경 ----------

/// 비주얼 중 현재(= 기준) 트랙을 지운 뒤 `d`가 옆 트랙에서 올라온 D(고르지 않은 클립)를 지우지 않는다(확인).
#[gpui_kit::test]
fn rev_visual_anchor_track_delete_then_d_keeps_unselected_clip(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "del-anchor");
    press(cx, handle, "v");
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    run(cx, handle, keyscore_app::actions::track::Delete);
    // T0이 사라지고 T1(D [0, 2마디))이 0행, 커서는 그 위
    assert_eq!(layout(cx, &view)[0], vec![(0, 2 * BAR)]);
    assert_eq!(row(cx, &view), 0);
    press(cx, handle, "d");
    assert_eq!(layout(cx, &view)[0], vec![(0, 2 * BAR)]);
}

/// 비주얼 중 트랙 순서를 바꾸면(`track::MoveUp`) 행이 바뀌는데 선택은 다시 계산되지 않는다. 같은 칸에서 커서를
/// 한 번 옮겼다 돌아오면 선택이 달라진다(비주얼 선택 = 기준 칸 ↔ 커서 칸 규칙이 깨진다).
#[gpui_kit::test]
fn brk_visual_selection_stale_after_track_reorder(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "reorder");
    press(cx, handle, "v j");
    assert_eq!(
        selected(cx, &view),
        vec![(0, 0), (0, BAR), (0, 3 * BAR), (1, 0)]
    );
    run(cx, handle, keyscore_app::actions::track::MoveUp);
    // T1이 0행, T0이 1행. 커서 (0행, 0) ↔ 기준 (1행, 0): 0행은 0부터 끝(D), 1행은 처음부터 0까지(A)
    assert_eq!(row(cx, &view), 0);
    let after_reorder = selected(cx, &view);
    press(cx, handle, "l h");
    let after_round_trip = selected(cx, &view);
    assert_eq!(after_round_trip, vec![(0, 0), (1, 0)], "규칙대로의 선택");
    assert_eq!(
        after_reorder, after_round_trip,
        "트랙 순서 바꾸기 직후의 비주얼 선택이 같은 칸의 규칙과 다르다"
    );
}

/// 비주얼 중 undo로 범위 안에 클립이 되살아나도 선택에 들지 않는다. 그대로 `d` 하면 되살아난 B는 남는다.
#[gpui_kit::test]
fn brk_visual_selection_stale_after_undo(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "undo");
    set_tick(cx, handle, &view, BAR + 10);
    press(cx, handle, "d d");
    assert_eq!(layout(cx, &view)[0], vec![(0, BAR), (3 * BAR, BAR)]);
    set_tick(cx, handle, &view, 0);
    press(cx, handle, "v l");
    assert_eq!(tick(cx, &view), BAR);
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    press(cx, handle, "u");
    assert_eq!(layout(cx, &view), original());
    assert_eq!(visual(cx, &view), Some(VisualKind::Note));
    // 규칙: [0, 1마디] 끝 틱 포함 → A, B
    assert_eq!(
        selected(cx, &view),
        vec![(0, 0), (0, BAR)],
        "undo 뒤 비주얼 선택이 기준 칸 ↔ 커서 칸 규칙과 다르다"
    );
}

/// 비주얼 중 현재 트랙이 아닌 트랙 사이로 커서가 `)`(트랙 바꾸기)로 가도 다시 계산된다(확인).
#[gpui_kit::test]
fn rev_visual_follows_track_switch_without_cursor_motion(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "paren");
    press(cx, handle, "shift-v )");
    assert_eq!(row(cx, &view), 1);
    assert_eq!(
        selected(cx, &view),
        vec![(0, 0), (0, BAR), (0, 3 * BAR), (1, 0)]
    );
    press(cx, handle, "(");
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, BAR), (0, 3 * BAR)]);
}

// ---------- 오퍼레이터 대기와 키 밖의 길 ----------

/// 대기 중 메뉴(키가 아닌 길)로 클립 편집(`clip::Lengthen`)을 하면 대기가 남고, 다음 `l`이 그 클립을 지운다. 피아노롤도
/// 같은 길이 있다(리뷰 중 임시 비교 시험으로 확인, `note::Lengthen` 뒤 대기가 남음).
#[gpui_kit::test]
fn brk_pending_operator_survives_menu_clip_action(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "menu");
    set_tick(cx, handle, &view, 3 * BAR);
    press(cx, handle, "d");
    assert!(pending(cx, &view));
    run(cx, handle, keyscore_app::actions::clip::Lengthen);
    assert_eq!(
        layout(cx, &view)[0][2],
        (3 * BAR, 2 * BAR),
        "메뉴 편집은 됐다"
    );
    let still = pending(cx, &view);
    press(cx, handle, "l");
    assert_eq!(
        layout(cx, &view)[0].len(),
        3,
        "메뉴 편집 뒤에도 대기({still})가 남아 l 이 C 를 지웠다"
    );
}

/// 대기 중 `i`(객체 접두)를 누른 채 메뉴로 뷰를 바꾸면, 붙든 배치 뷰 `Operator` 경로의 `i`가 피아노롤에서 Step으로
/// 재생되지 않아야 한다.
#[gpui_kit::test]
fn rev_held_arrangement_prefix_flushed_on_view_change(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "held-op");
    press(cx, handle, "d i");
    assert!(pending(cx, &view));
    run(cx, handle, keyscore_app::actions::view::Toggle);
    assert_eq!(view_of(cx, &view), View::PianoRoll);
    assert!(!pending(cx, &view));
    press(cx, handle, "l");
    wait(cx, handle);
    assert_eq!(mode(cx, &view), Mode::Normal);
    assert_eq!(layout(cx, &view), original());
    assert_eq!(path(cx, &view), vec!["Normal", "PianoRoll"]);
}

/// 배치 뷰 비주얼의 `i` 접두를 붙든 채 메뉴로 뷰를 바꿔도 같다.
#[gpui_kit::test]
fn rev_held_arrangement_visual_prefix_flushed_on_view_change(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "held-vis");
    press(cx, handle, "v i");
    assert_eq!(visual(cx, &view), Some(VisualKind::Note));
    run(cx, handle, keyscore_app::actions::view::Toggle);
    assert_eq!(visual(cx, &view), None);
    press(cx, handle, "l");
    wait(cx, handle);
    assert_eq!(mode(cx, &view), Mode::Normal);
    assert_eq!(view_of(cx, &view), View::PianoRoll);
    assert_eq!(layout(cx, &view), original());
}

/// 대기 중 Tab 없이 `)`로 트랙을 바꾸면 대기가 끝난다(트랙에 걸린 대기).
#[gpui_kit::test]
fn rev_pending_cleared_by_track_switch(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "paren-pending");
    press(cx, handle, "d )");
    assert!(!pending(cx, &view));
    press(cx, handle, "l");
    assert_eq!(layout(cx, &view), original());
}

// ---------- `.` ----------

/// 피아노롤의 노트 오퍼레이터를 배치 뷰의 `.`이 되풀이하지 않는다(반대 방향은 구현자 시험이 본다).
#[gpui_kit::test]
fn rev_dot_in_arrangement_refuses_piano_roll_operator(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "dot-pr");
    press(cx, handle, "g a");
    assert_eq!(view_of(cx, &view), View::PianoRoll);
    press(cx, handle, "d a c");
    assert_eq!(
        note_counts(cx, &view)[0],
        vec![0, 1, 1],
        "피아노롤 a c 는 노트만"
    );
    assert_eq!(layout(cx, &view), original());
    press(cx, handle, "g a .");
    assert_eq!(view_of(cx, &view), View::Arrangement);
    assert_eq!(layout(cx, &view), original());
    assert_eq!(note_counts(cx, &view)[0], vec![0, 1, 1]);
    assert!(
        last_message(cx, &view).contains("피아노롤"),
        "{}",
        last_message(cx, &view)
    );
}

/// Step 모드(배치 뷰 `c` 뒤)에서 메뉴로 `.`을 부르면 Normal의 클립 오퍼레이터가 Step 중에 돈다(조합 확정 없이 클립을
/// 지운다). 피아노롤 Step에서도 메뉴 `.`이 노트 오퍼레이터를 되풀이한다(리뷰 중 임시 비교 시험으로 확인).
#[gpui_kit::test]
fn brk_menu_repeat_last_runs_clip_operator_in_step_mode(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "dot-step");
    set_tick(cx, handle, &view, 1000);
    press(cx, handle, "c a c");
    assert_eq!(mode(cx, &view), Mode::Step);
    assert_eq!(layout(cx, &view)[0], vec![(BAR, BAR), (3 * BAR, BAR)]);
    set_tick(cx, handle, &view, BAR + 10);
    run(cx, handle, keyscore_app::actions::edit::RepeatLast);
    assert_eq!(
        layout(cx, &view)[0],
        vec![(BAR, BAR), (3 * BAR, BAR)],
        "Step 모드에서 메뉴 . 이 클립 B 를 지웠다(오퍼레이터는 Normal 의 것)"
    );
}

// ---------- 카운트·모션 경계 ----------

/// 마지막 클립에서 `d w`: 다음 클립이 없어 아무것도 지우지 않는다(vim은 줄 끝까지 지운다). 동작을 고정한다.
#[gpui_kit::test]
fn rev_d_w_on_last_clip_does_nothing(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "dw-last");
    set_tick(cx, handle, &view, 3 * BAR + 10);
    press(cx, handle, "d w");
    assert_eq!(layout(cx, &view), original());
    assert!(!pending(cx, &view));
}

/// 카운트가 트랙 수를 넘는 `9 j`는 맨 아래에서 멈추고, 그 뒤 `l`에 카운트가 남지 않는다.
#[gpui_kit::test]
fn rev_large_track_count_clamps_and_does_not_leak(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "count-clamp");
    press(cx, handle, "9 9 j");
    assert_eq!(row(cx, &view), 2);
    press(cx, handle, "l");
    assert_eq!(tick(cx, &view), 2 * BAR, "E 의 시작 경계 하나만");
    press(cx, handle, "3 escape l");
    assert_eq!(tick(cx, &view), 3 * BAR, "Esc 뒤 카운트가 남지 않는다");
}

/// 비주얼 중 `d`의 대상이 비었으면(빈 자리) 지우지 않고 비주얼을 남긴다.
#[gpui_kit::test]
fn rev_visual_empty_selection_d_in_gap(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "v-gap");
    set_tick(cx, handle, &view, 2 * BAR + 10);
    press(cx, handle, "v d");
    assert_eq!(layout(cx, &view), original());
    assert!(!pending(cx, &view));
}

// ---------- 기본 프리셋·피아노롤 퇴행 ----------

/// 기본 프리셋의 배치 뷰: `l` 경계 이동, 맨 아래에서 `down`, `d`·`y` 무동작.
#[gpui_kit::test]
fn rev_default_preset_keys_unchanged(cx: &mut TestAppContext) {
    let (handle, view) = setup_with(cx, "default", Preset::Default);
    press(cx, handle, "l l");
    assert_eq!(tick(cx, &view), 2 * BAR);
    press(cx, handle, "down down down");
    assert_eq!(row(cx, &view), 2);
    press(cx, handle, "d l");
    assert_eq!(layout(cx, &view), original());
    assert!(!pending(cx, &view));
    assert_eq!(status_mode(cx, handle), "NORMAL");
}

/// 피아노롤 vim: `w`는 여전히 노트, `shift-l`은 노트 길이, `v`는 노트 비주얼(배치 뷰 비주얼 아님).
#[gpui_kit::test]
fn rev_piano_roll_vim_unchanged(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "pr");
    press(cx, handle, "g a");
    assert_eq!(view_of(cx, &view), View::PianoRoll);
    press(cx, handle, "v");
    assert_eq!(visual(cx, &view), None, "배치 뷰 비주얼이 켜지지 않는다");
    assert_eq!(
        cx.read(|cx| view.read(cx).piano_roll().visual()),
        Some(VisualKind::Note)
    );
    assert_eq!(path(cx, &view).last(), Some(&"Visual"));
    assert_eq!(path(cx, &view)[1], "PianoRoll");
    press(cx, handle, "escape d");
    assert_eq!(path(cx, &view), vec!["Normal", "PianoRoll", "Operator"]);
    press(cx, handle, "escape");
    assert_eq!(layout(cx, &view), original());
}
