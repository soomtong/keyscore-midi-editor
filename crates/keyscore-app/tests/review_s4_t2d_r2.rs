//! S4-T2d 적대적 리뷰 2회차의 깨뜨리기 시험. `brk_`는 리뷰 시점에 실패하는(결함을 재현하는) 시험, `rev_`는 시도했으나
//! 깨지지 않은 경계를 고정한다. 도우미는 `review_s4_t2d.rs`(1회차)를 본뜬다.

mod support;
use support::OpenNow as _;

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
    let dir = std::env::temp_dir().join(format!("ks-rev2-s4t2d-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| {
        init(cx, dir.join("settings.json"));
        clipboard::use_named_pasteboard(
            cx,
            &format!("ks-rev2-s4t2d-{}-{name}", std::process::id()),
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

// ---------- 수정 1·2(문서 변경 뒤 비주얼 다시 계산)가 연 길 ----------

/// 비주얼 중 텍스트 객체로 좁힌 선택(`v j i b` = D)이 뒤따르는 문서 변경(`M` 뮤트)에서 기준 칸 ↔ 커서 칸 범위
/// (A, B, C, D)로 덮인다. 그대로 `d` 하면 사용자가 고른 D 하나가 아니라 클립 넷이 지워진다. 수정 전에는 문서 변경이
/// 없어진 클립만 뺐으므로 수정 1·2가 새로 연 길이다(피아노롤 비주얼은 문서 변경에서 다시 계산하지 않는다).
#[gpui_kit::test]
fn brk_visual_object_selection_overwritten_by_document_change(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "obj-mute");
    set_tick(cx, handle, &view, 10);
    press(cx, handle, "v j");
    assert_eq!(
        selected(cx, &view),
        vec![(0, 0), (0, BAR), (0, 3 * BAR), (1, 0)]
    );
    press(cx, handle, "i b");
    assert_eq!(selected(cx, &view), vec![(1, 0)], "i b 는 커서 마디의 D");
    assert_eq!(visual(cx, &view), Some(VisualKind::Note));
    press(cx, handle, "shift-m");
    assert!(
        doc(cx, &view).tracks()[1].mute(),
        "뮤트는 문서 편집이다(문서 관찰자가 돈다)"
    );
    assert_eq!(
        selected(cx, &view),
        vec![(1, 0)],
        "뮤트(선택과 무관한 문서 변경)가 텍스트 객체 선택을 범위 선택으로 덮었다"
    );
    press(cx, handle, "d");
    assert_eq!(
        layout(cx, &view),
        vec![
            vec![(0, BAR), (BAR, BAR), (3 * BAR, BAR)],
            vec![],
            vec![(2 * BAR, BAR)],
        ],
        "d 는 고른 D 하나만 지워야 한다"
    );
}

/// 같은 길을 메뉴 `edit::Undo`(다른 트랙의 편집을 되돌림)로: `v l l a c` 로 고른 커서 클립 C 가 undo 뒤 범위
/// [B 안, C 시작] 의 B, C 로 덮인다.
#[gpui_kit::test]
fn brk_visual_around_clip_selection_overwritten_by_undo(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "obj-undo");
    // 되돌릴 편집 하나(T2 의 E 를 지움)
    press(cx, handle, "j j");
    set_tick(cx, handle, &view, 2 * BAR + 10);
    press(cx, handle, "d d");
    assert_eq!(layout(cx, &view)[2], vec![]);
    press(cx, handle, "k k");
    assert_eq!(row(cx, &view), 0);
    set_tick(cx, handle, &view, BAR + 10);
    press(cx, handle, "v l l");
    assert_eq!(tick(cx, &view), 3 * BAR, "C 의 시작");
    let ranged = selected(cx, &view);
    assert!(
        ranged.contains(&(0, BAR)),
        "범위 선택은 B 를 품는다: {ranged:?}"
    );
    press(cx, handle, "a c");
    let picked = selected(cx, &view);
    assert!(
        !picked.contains(&(0, BAR)),
        "a c 는 커서 클립만: {picked:?}"
    );
    run(cx, handle, keyscore_app::actions::edit::Undo);
    assert_eq!(layout(cx, &view), original(), "E 가 돌아왔다");
    assert_eq!(
        selected(cx, &view),
        picked,
        "다른 트랙의 undo 가 a c 로 고른 선택을 범위 선택으로 덮었다"
    );
}

/// 되돌릴 것이 없는 `u` 도 문서 알림을 낸다. 비주얼 선택(범위 그대로)과 비주얼 종류는 그대로다.
#[gpui_kit::test]
fn rev_empty_undo_keeps_visual_range(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "empty-undo");
    press(cx, handle, "v l");
    let before = selected(cx, &view);
    run(cx, handle, keyscore_app::actions::edit::Undo);
    assert_eq!(visual(cx, &view), Some(VisualKind::Note));
    assert_eq!(selected(cx, &view), before);
    assert_eq!(status_mode(cx, handle), "VISUAL");
}

/// 비주얼 중 `o`(아래에 새 트랙): 현재 트랙이 새 트랙으로 가고 선택은 기준(T0) ↔ 새 트랙 범위로 다시 계산된다.
/// 커서를 옮겼다 돌아와도 같다.
#[gpui_kit::test]
fn rev_visual_recomputed_after_new_track_below(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "o");
    set_tick(cx, handle, &view, 10);
    press(cx, handle, "shift-v");
    run(cx, handle, keyscore_app::actions::track::NewBelow);
    assert_eq!(doc(cx, &view).tracks().len(), 4);
    let after = selected(cx, &view);
    press(cx, handle, "k j");
    assert_eq!(selected(cx, &view), after);
    assert_eq!(visual(cx, &view), Some(VisualKind::Time));
}

// ---------- 수정 3(문서 변경에서 대기 끝내기) ----------

/// 대기 중 문서를 바꾸지 않는 메뉴 동작(`edit::Copy` = 클립 복사)은 수정 3의 조건(문서 변경)을 지나지 않는다.
/// 대기가 남아 다음 `l` 이 C 를 지운다. 리뷰 1 지적 3과 같은 꼴(메뉴로 다른 일을 끝낸 뒤 남은 대기)이다.
#[gpui_kit::test]
fn brk_pending_operator_survives_non_editing_menu_action(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "menu-copy");
    set_tick(cx, handle, &view, 3 * BAR);
    press(cx, handle, "d");
    assert!(pending(cx, &view));
    run(cx, handle, keyscore_app::actions::edit::Copy);
    assert!(
        last_message(cx, &view).contains("복사"),
        "{}",
        last_message(cx, &view)
    );
    let still = pending(cx, &view);
    press(cx, handle, "l");
    assert_eq!(
        layout(cx, &view),
        original(),
        "메뉴 복사 뒤에도 대기({still})가 남아 l 이 C 를 지웠다"
    );
}

/// 대상이 없어 거부된 메뉴 클립 편집(빈 자리의 `clip::Lengthen`)도 문서를 바꾸지 않아 대기가 남는다. 다음 `b` 가
/// 앞 클립 B 를 지운다.
#[gpui_kit::test]
fn brk_pending_operator_survives_refused_menu_clip_action(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "menu-refused");
    set_tick(cx, handle, &view, 2 * BAR + 10);
    press(cx, handle, "d");
    run(cx, handle, keyscore_app::actions::clip::Lengthen);
    assert_eq!(layout(cx, &view), original());
    assert!(
        last_message(cx, &view).contains("클립이 없다"),
        "{}",
        last_message(cx, &view)
    );
    let still = pending(cx, &view);
    press(cx, handle, "b");
    assert_eq!(
        layout(cx, &view),
        original(),
        "거부된 메뉴 편집 뒤 대기({still})가 남아 b 가 B 를 지웠다"
    );
}

/// 오퍼레이터 자체의 적용(`d l`)이 낸 문서 변경은 바로 뒤에 시작한 대기를 지우지 않는다: `d l d` 뒤 대기가 있고
/// `b` 가 A 를 지운다.
#[gpui_kit::test]
fn rev_back_to_back_operators_survive_own_document_change(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "dldb");
    set_tick(cx, handle, &view, BAR + 10);
    press(cx, handle, "d l d");
    assert_eq!(layout(cx, &view)[0], vec![(0, BAR), (3 * BAR, BAR)]);
    assert!(
        pending(cx, &view),
        "앞 오퍼레이터의 문서 변경이 새 대기를 끝내지 않는다"
    );
    press(cx, handle, "b");
    assert_eq!(layout(cx, &view)[0], vec![(3 * BAR, BAR)]);
    assert!(!pending(cx, &view));
}

/// `3 d` 대기 중 메뉴 undo: 대기와 카운트가 함께 끝나 다음 `l` 은 경계 하나만 간다.
#[gpui_kit::test]
fn rev_menu_undo_clears_pending_and_count(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "undo-count");
    set_tick(cx, handle, &view, 10);
    press(cx, handle, "x");
    assert_eq!(layout(cx, &view)[0], vec![(BAR, BAR), (3 * BAR, BAR)]);
    press(cx, handle, "3 d");
    assert!(pending(cx, &view));
    run(cx, handle, keyscore_app::actions::edit::Undo);
    assert_eq!(layout(cx, &view), original());
    assert!(!pending(cx, &view));
    press(cx, handle, "l");
    assert_eq!(layout(cx, &view), original());
    assert_eq!(tick(cx, &view), BAR);
}

// ---------- Step·`.` ----------

/// `c a c` 뒤 Step 입력(문서 변경)과 `Esc`: Normal 로 돌아와 비주얼·대기 없이 배치 뷰 경로다. 그 뒤 `.` 은
/// Normal 에서 `c a c` 를 되풀이한다.
#[gpui_kit::test]
fn rev_change_then_step_input_then_escape_and_dot(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "c-step");
    set_tick(cx, handle, &view, 10);
    press(cx, handle, "c a c");
    assert_eq!(mode(cx, &view), Mode::Step);
    let before = doc(cx, &view);
    press(cx, handle, "a");
    press(cx, handle, "escape");
    assert_eq!(mode(cx, &view), Mode::Normal);
    assert_ne!(doc(cx, &view), before, "Step 입력이 문서를 바꿨다");
    assert!(!pending(cx, &view));
    assert_eq!(visual(cx, &view), None);
    assert_eq!(path(cx, &view), vec!["Normal", "Arrangement"]);
    set_tick(cx, handle, &view, 3 * BAR + 10);
    press(cx, handle, ".");
    assert_eq!(mode(cx, &view), Mode::Step);
    assert!(
        !layout(cx, &view)[0].contains(&(3 * BAR, BAR)),
        "C 가 지워졌다: {:?}",
        layout(cx, &view)[0]
    );
}

/// `3 .`: 배치 뷰 `.` 은 카운트를 쓰지 않는다. 다음 `l` 에 카운트가 남지 않는다.
#[gpui_kit::test]
fn rev_counted_dot_does_not_leak_count(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "count-dot");
    set_tick(cx, handle, &view, 10);
    press(cx, handle, "d l");
    set_tick(cx, handle, &view, BAR + 10);
    press(cx, handle, "3 .");
    assert_eq!(layout(cx, &view)[0], vec![(3 * BAR, BAR)]);
    set_tick(cx, handle, &view, 0);
    press(cx, handle, "j l");
    assert_eq!(tick(cx, &view), 2 * BAR, "D 의 끝 경계 하나만");
}

/// 여러 트랙 `v j d` 는 undo 한 단위이고, `u` 가 비주얼을 되살리지 않는다.
#[gpui_kit::test]
fn rev_multi_track_visual_delete_is_one_undo(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "vjd-undo");
    set_tick(cx, handle, &view, 10);
    press(cx, handle, "v j d");
    assert_eq!(
        layout(cx, &view),
        vec![vec![], vec![], vec![(2 * BAR, BAR)]]
    );
    press(cx, handle, "u");
    assert_eq!(layout(cx, &view), original());
    assert_eq!(visual(cx, &view), None);
    assert_eq!(status_mode(cx, handle), "NORMAL");
}

/// `y` 는 `.` 이 기억하지 않는다: `d l` 뒤 `y w` 를 하고 `.` 하면 `d l` 이 돈다.
#[gpui_kit::test]
fn rev_dot_skips_yank(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "dot-yank");
    set_tick(cx, handle, &view, 10);
    press(cx, handle, "d l");
    set_tick(cx, handle, &view, BAR + 10);
    press(cx, handle, "y w");
    assert_eq!(layout(cx, &view)[0], vec![(BAR, BAR), (3 * BAR, BAR)]);
    press(cx, handle, ".");
    assert_eq!(layout(cx, &view)[0], vec![(3 * BAR, BAR)]);
}
