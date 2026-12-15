//! S4-T2d 적대적 리뷰 3회차의 깨뜨리기 시험. `brk_`는 리뷰 시점에 실패하는(결함을 재현하는) 시험, `rev_`는 시도했으나
//! 깨지지 않은 경계를 고정한다. 도우미는 `review_s4_t2d_r2.rs`(2회차)를 본뜬다.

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
    let dir = std::env::temp_dir().join(format!("ks-rev3-s4t2d-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| {
        init(cx, dir.join("settings.json"));
        clipboard::use_named_pasteboard(
            cx,
            &format!("ks-rev3-s4t2d-{}-{name}", std::process::id()),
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

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, action: impl gpui_kit::Action) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_action(Box::new(action), cx);
    })
    .unwrap();
    cx.run_until_parked();
    render(cx, handle);
}

/// T0 의 B 를 지운 상태(되돌릴 편집 하나). 커서는 T0, 틱 `at`.
fn delete_b_then_at(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    view: &Entity<ProjectWindow>,
    at: u64,
) {
    set_tick(cx, handle, view, BAR + 10);
    press(cx, handle, "d d");
    assert_eq!(layout(cx, view)[0], vec![(0, BAR), (3 * BAR, BAR)]);
    set_tick(cx, handle, view, at);
}

// ---------- 2회차 지적 1 수정(텍스트 객체 선택 고정)이 풀리는 길 ----------

/// 고정 뒤 커서가 움직이면 고정이 풀린다: `v a c l` 뒤 undo(B 복원)는 기준 칸 ↔ 커서 칸 범위 [10, 1마디]로 다시
/// 계산해 A, B 를 고른다.
#[gpui_kit::test]
fn rev_pin_released_by_cursor_motion(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "pin-motion");
    delete_b_then_at(cx, handle, &view, 10);
    press(cx, handle, "v a c");
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    press(cx, handle, "l");
    assert_eq!(tick(cx, &view), BAR);
    press(cx, handle, "u");
    assert_eq!(layout(cx, &view), original());
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, BAR)]);
}

/// 고정은 비주얼을 끝내고 새로 시작한 비주얼로 새지 않는다(`v a c Esc v l` 뒤 undo 가 다시 계산한다).
#[gpui_kit::test]
fn rev_pin_not_leaked_into_new_visual(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "pin-new-visual");
    delete_b_then_at(cx, handle, &view, 10);
    press(cx, handle, "v a c escape");
    assert_eq!(visual(cx, &view), None);
    press(cx, handle, "v l");
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    press(cx, handle, "u");
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, BAR)]);
}

/// 비주얼 종류 바꾸기(`v a c` → `V`)는 고정을 풀고 트랙 전체를 고른다. undo 로 되살아난 B 도 든다.
#[gpui_kit::test]
fn rev_pin_released_by_kind_switch(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "pin-kind");
    delete_b_then_at(cx, handle, &view, 10);
    press(cx, handle, "v a c");
    press(cx, handle, "shift-v");
    assert_eq!(visual(cx, &view), Some(VisualKind::Time));
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, 3 * BAR)]);
    press(cx, handle, "u");
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, BAR), (0, 3 * BAR)]);
}

/// 트랙 바꾸기(`j k`)도 고정을 푼다. (T0, 1마디) 기준에서 `j a c`(D 고정) → `k` 는 빈 범위, undo 뒤 B 가 든다.
#[gpui_kit::test]
fn rev_pin_released_by_track_switch(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "pin-track");
    delete_b_then_at(cx, handle, &view, BAR);
    press(cx, handle, "v j a c");
    assert_eq!(selected(cx, &view), vec![(1, 0)]);
    press(cx, handle, "k");
    assert_eq!(selected(cx, &view), vec![]);
    press(cx, handle, "u");
    assert_eq!(selected(cx, &view), vec![(0, BAR)]);
    assert_eq!(visual(cx, &view), Some(VisualKind::Note));
}

/// 고정 중 기준 트랙이 undo 로 사라지면: 고정이 다시 계산을 건너뛰어 비주얼이 없는 기준 칸을 쥔 채 남는다.
/// 고정이 아니면 같은 undo 에서 비주얼이 끝난다(`recompute_arrangement_visual`의 「기준 트랙이 사라졌으면 끝낸다」).
/// 고정 상태에서는 다음 커서 이동(`l`)이 그제서야 비주얼을 끝내고 고정 선택을 말없이 비운다.
#[gpui_kit::test]
fn rev_pinned_visual_with_vanished_anchor_track(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "pin-anchor-gone");
    set_tick(cx, handle, &view, 10);
    press(cx, handle, "o");
    assert_eq!(doc(cx, &view).tracks().len(), 4);
    assert_eq!(row(cx, &view), 1, "o 는 새 트랙으로 간다");
    press(cx, handle, "v k");
    assert_eq!(row(cx, &view), 0);
    press(cx, handle, "a c");
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    run(cx, handle, keyscore_app::actions::edit::Undo);
    assert_eq!(doc(cx, &view).tracks().len(), 3, "기준 트랙이 사라졌다");
    // 관찰한 동작을 고정한다(지적 아님, 제안 1)
    assert_eq!(visual(cx, &view), Some(VisualKind::Note));
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    press(cx, handle, "l");
    assert_eq!(visual(cx, &view), None);
    assert_eq!(selected(cx, &view), vec![]);
    assert_eq!(layout(cx, &view), original());
}

/// 고정 선택의 클립이 undo 로 모양을 바꿔도(합치기 되돌리기: 합친 클립은 A 의 id 를 이어 쓴다) 선택은 같은 id 의 A 로
/// 남고 B 는 들지 않는다. `d` 는 A 만 지운다.
#[gpui_kit::test]
fn rev_pinned_clip_reshaped_by_undo_of_join(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "pin-join-undo");
    set_tick(cx, handle, &view, 10);
    press(cx, handle, "shift-j");
    assert_eq!(layout(cx, &view)[0], vec![(0, 2 * BAR), (3 * BAR, BAR)]);
    press(cx, handle, "v a c");
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    run(cx, handle, keyscore_app::actions::edit::Undo);
    assert_eq!(layout(cx, &view), original());
    assert_eq!(visual(cx, &view), Some(VisualKind::Note));
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    press(cx, handle, "d");
    assert_eq!(layout(cx, &view)[0], vec![(BAR, BAR), (3 * BAR, BAR)]);
    assert_eq!(visual(cx, &view), None);
}

// ---------- 2회차 지적 2 수정(클립 처리기 입구에서 대기 끝내기) ----------

/// 대기 중 거부된 메뉴 분할(빈 자리의 `edit::Split`, `clip_key` 길)도 대기를 끝낸다. 다음 `b` 는 이동만 한다.
#[gpui_kit::test]
fn rev_pending_cleared_by_refused_menu_split(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "split-refused");
    set_tick(cx, handle, &view, 2 * BAR + 10);
    press(cx, handle, "d");
    assert!(pending(cx, &view));
    run(cx, handle, keyscore_app::actions::edit::Split);
    assert!(!pending(cx, &view));
    press(cx, handle, "b");
    assert_eq!(layout(cx, &view), original());
    assert_eq!(tick(cx, &view), BAR);
}

/// 대기 중 메뉴 밀기(`clip::MoveLater`, `clip_targets` 길): 밀기는 되고 대기는 끝난다. 카운트(`3 d 2`)도 남지 않는다.
#[gpui_kit::test]
fn rev_pending_and_count_cleared_by_menu_nudge(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "nudge");
    set_tick(cx, handle, &view, 3 * BAR + 10);
    press(cx, handle, "3 d 2");
    assert!(pending(cx, &view));
    run(cx, handle, keyscore_app::actions::clip::MoveLater);
    assert!(!pending(cx, &view));
    assert_ne!(layout(cx, &view)[0][2], (3 * BAR, BAR), "C 가 밀렸다");
    set_tick(cx, handle, &view, 10);
    press(cx, handle, "l");
    assert_eq!(tick(cx, &view), BAR, "카운트가 남지 않아 경계 하나만");
}

/// `y y`(오퍼레이터 겹침, `clip_targets` 안의 대기 끝내기를 지남)와 `y y p`(대기 중 허용되는 `edit::Repeat`,
/// `clip_key` 길)가 그대로 돈다: 복사는 C, 반복은 C 바로 뒤에 사본.
#[gpui_kit::test]
fn rev_yank_sequences_still_work(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "yy");
    set_tick(cx, handle, &view, 3 * BAR + 10);
    press(cx, handle, "y y");
    assert!(!pending(cx, &view));
    assert_eq!(layout(cx, &view), original());
    press(cx, handle, "y y p");
    assert!(!pending(cx, &view));
    assert_eq!(
        layout(cx, &view)[0],
        vec![(0, BAR), (BAR, BAR), (3 * BAR, BAR), (4 * BAR, BAR)]
    );
}

/// `c c`(선택 대상, `clip_targets` 를 지남) 뒤 Step 진입과 `.` 의 되풀이가 그대로다.
#[gpui_kit::test]
fn rev_change_change_enters_step_and_repeats(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "cc");
    set_tick(cx, handle, &view, 10);
    press(cx, handle, "c c");
    assert_eq!(mode(cx, &view), Mode::Step);
    assert_eq!(layout(cx, &view)[0], vec![(BAR, BAR), (3 * BAR, BAR)]);
    press(cx, handle, "escape");
    set_tick(cx, handle, &view, BAR + 10);
    press(cx, handle, ".");
    assert_eq!(mode(cx, &view), Mode::Step);
    assert_eq!(layout(cx, &view)[0], vec![(3 * BAR, BAR)]);
}

// ---------- 덜 본 곳 ----------

/// `d e`(포함 모션, 커서 클립의 마지막 스텝 칸)는 붙어 있는 다음 클립 B 를 넣지 않는다.
#[gpui_kit::test]
fn rev_d_e_does_not_take_adjacent_next_clip(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "de");
    set_tick(cx, handle, &view, 10);
    press(cx, handle, "d e");
    assert_eq!(layout(cx, &view)[0], vec![(BAR, BAR), (3 * BAR, BAR)]);
}

/// `d 5 w`: 갈 수 있는 데까지(C 시작) 가고 [10, C 시작)을 지운다. C 는 남는다(결정 6절 1·2 「더 갈 수 없으면
/// 멈춘다」).
#[gpui_kit::test]
fn rev_counted_w_overshoot_stops_at_last_clip_start(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "d5w");
    set_tick(cx, handle, &view, 10);
    press(cx, handle, "d 5 w");
    assert_eq!(layout(cx, &view)[0], vec![(3 * BAR, BAR)]);
    assert_eq!(tick(cx, &view), 10);
}

/// 비주얼 중 `2 j`: 카운트가 트랙 이동에 쓰이고 선택은 (T0, 10) ↔ (T2, 10) 규칙대로다.
#[gpui_kit::test]
fn rev_counted_track_move_in_visual(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "v2j");
    set_tick(cx, handle, &view, 10);
    press(cx, handle, "v 2 j");
    assert_eq!(row(cx, &view), 2);
    assert_eq!(
        selected(cx, &view),
        vec![(0, 0), (0, BAR), (0, 3 * BAR), (1, 0)]
    );
}

/// 비주얼 중 `3 d`: 카운트는 선택 대상에 쓰이지 않고 다음 이동으로 새지 않는다.
#[gpui_kit::test]
fn rev_counted_d_in_visual_does_not_leak(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "v3d");
    set_tick(cx, handle, &view, 10);
    press(cx, handle, "v 3 d");
    assert_eq!(layout(cx, &view)[0], vec![(BAR, BAR), (3 * BAR, BAR)]);
    assert!(!pending(cx, &view));
    press(cx, handle, "l");
    assert_eq!(tick(cx, &view), BAR);
}
