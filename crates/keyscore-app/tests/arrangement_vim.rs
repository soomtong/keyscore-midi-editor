//! S4-T2d 배치 뷰 vim(REQ 5.8.1, 5.10): 이동 카운트, 오퍼레이터 + 모션·객체, 비주얼, `.`, `Shift` 키. 헤드리스
//! 창에서 vim 프리셋으로 키를 눌러 문서·선택·커서·모드·상태줄을 본다. 시험 목록은 `docs/reports/s4-t2d/plan.md`,
//! 규칙은 결정 `2026-12-11-s4-t2-clip-operations.md` 6절.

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
    let dir = std::env::temp_dir().join(format!("ks-arrvim-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| {
        init(cx, dir.join("settings.json"));
        clipboard::use_named_pasteboard(cx, &format!("ks-arrvim-{}-{name}", std::process::id()));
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

/// 클립 클립보드의 (트랙 간격, 시작, 길이).
fn clip_board(cx: &mut TestAppContext) -> Vec<(usize, u64, u64)> {
    cx.read(|cx| {
        clipboard::clip_contents(cx)
            .iter()
            .map(|(r, c)| (*r, c.start().get(), c.length()))
            .collect()
    })
}

// ---------- 5. 이동 카운트 ----------

#[gpui_kit::test]
fn count_moves_clip_boundaries_and_tracks(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "count");
    press(cx, handle, "3 l");
    assert_eq!(tick(cx, &view), 3 * BAR, "경계 셋: 1, 2, 3마디");
    press(cx, handle, "2 h");
    assert_eq!(tick(cx, &view), BAR);
    press(cx, handle, "2 j");
    assert_eq!(row(cx, &view), 2);
    press(cx, handle, "5 k");
    assert_eq!(row(cx, &view), 0, "맨 위에서 멈춘다");
    set_tick(cx, handle, &view, 0);
    press(cx, handle, "2 w");
    assert_eq!(tick(cx, &view), 3 * BAR, "w = 다음 클립 시작");
    press(cx, handle, "b");
    assert_eq!(tick(cx, &view), BAR);
    assert_eq!(layout(cx, &view), original());
}

// ---------- 6–8. 오퍼레이터 + 모션 ----------

#[gpui_kit::test]
fn d_l_deletes_cursor_clip_and_d_b_deletes_previous(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "d-motion");
    set_tick(cx, handle, &view, 1000);
    press(cx, handle, "d l");
    assert_eq!(layout(cx, &view)[0], vec![(BAR, BAR), (3 * BAR, BAR)]);
    assert_eq!(tick(cx, &view), 1000, "앞으로 간 모션은 커서가 그대로");
    assert!(!pending(cx, &view));
    // 빈 범위: 2마디(B 끝)에서 3마디(C 시작) 사이
    set_tick(cx, handle, &view, 3 * BAR);
    press(cx, handle, "d h");
    assert_eq!(layout(cx, &view)[0], vec![(BAR, BAR), (3 * BAR, BAR)]);
    assert!(
        last_message(cx, &view).contains("없다"),
        "{}",
        last_message(cx, &view)
    );
    press(cx, handle, "d b");
    assert_eq!(layout(cx, &view)[0], vec![(3 * BAR, BAR)]);
    assert_eq!(tick(cx, &view), BAR, "뒤로 간 모션은 목적지로");
    // 다른 트랙은 그대로
    assert_eq!(layout(cx, &view)[1..], original()[1..]);
}

#[gpui_kit::test]
fn count_multiplies_operator_and_motion(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "d-count");
    press(cx, handle, "d 2 l");
    assert_eq!(layout(cx, &view)[0], vec![(3 * BAR, BAR)]);
    press(cx, handle, "u");
    assert_eq!(layout(cx, &view), original(), "d 2 l 은 undo 하나");
    press(cx, handle, "2 d 2 l");
    assert_eq!(
        layout(cx, &view)[0],
        [] as [(u64, u64); 0],
        "경계 넷: A B C 모두"
    );
}

#[gpui_kit::test]
fn d_j_cancels_operator_without_moving(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "d-j");
    press(cx, handle, "d");
    assert!(pending(cx, &view));
    assert_eq!(status_mode(cx, handle), "NORMAL d");
    assert_eq!(path(cx, &view).last(), Some(&"Operator"));
    press(cx, handle, "j");
    assert!(!pending(cx, &view));
    assert_eq!(row(cx, &view), 0);
    assert_eq!(layout(cx, &view), original());
    assert!(
        last_message(cx, &view).contains("취소"),
        "{}",
        last_message(cx, &view)
    );
}

// ---------- 9–12. 겹침·객체·변경 ----------

#[gpui_kit::test]
fn dd_and_yy_act_on_cursor_clip_or_selection(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "dd-yy");
    set_tick(cx, handle, &view, BAR + 10);
    press(cx, handle, "y y");
    wait(cx, handle);
    assert_eq!(clip_board(cx), vec![(0, BAR, BAR)]);
    press(cx, handle, "d d");
    assert_eq!(layout(cx, &view)[0], vec![(0, BAR), (3 * BAR, BAR)]);
    press(cx, handle, "u");
    // 선택이 있으면 d는 바로
    set_tick(cx, handle, &view, 0);
    press(cx, handle, "v l");
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, BAR)]);
    press(cx, handle, "d");
    assert_eq!(layout(cx, &view)[0], vec![(3 * BAR, BAR)]);
    assert!(!pending(cx, &view));
}

#[gpui_kit::test]
fn d_a_c_deletes_clip_block_and_y_i_b_copies_bar_clips(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "objects");
    set_tick(cx, handle, &view, BAR + 100);
    press(cx, handle, "d a c");
    assert_eq!(layout(cx, &view)[0], vec![(0, BAR), (3 * BAR, BAR)]);
    press(cx, handle, "j");
    press(cx, handle, "y i b");
    assert_eq!(clip_board(cx), vec![(0, 0, 2 * BAR)]);
    assert_eq!(layout(cx, &view)[1], original()[1]);
}

#[gpui_kit::test]
fn d_i_n_cancels_with_message(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "d-i-n");
    press(cx, handle, "d i n");
    assert!(!pending(cx, &view));
    assert_eq!(layout(cx, &view), original());
    assert!(
        last_message(cx, &view).contains("i n"),
        "{}",
        last_message(cx, &view)
    );
    assert_eq!(mode(cx, &view), Mode::Normal);
}

#[gpui_kit::test]
fn c_w_deletes_and_enters_step(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "c-w");
    set_tick(cx, handle, &view, 1000);
    press(cx, handle, "c w");
    assert_eq!(layout(cx, &view)[0], vec![(BAR, BAR), (3 * BAR, BAR)]);
    assert_eq!(mode(cx, &view), Mode::Step);
    assert_eq!(tick(cx, &view), 1000);
}

// ---------- 13–14. 비주얼 ----------

#[gpui_kit::test]
fn v_extends_over_tracks_as_text_lines(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "v-char");
    press(cx, handle, "v");
    assert_eq!(visual(cx, &view), Some(VisualKind::Note));
    assert_eq!(status_mode(cx, handle), "VISUAL");
    assert_eq!(path(cx, &view).last(), Some(&"Visual"));
    assert_eq!(selected(cx, &view), vec![(0, 0)]);
    press(cx, handle, "l");
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, BAR)]);
    press(cx, handle, "j");
    assert_eq!(
        selected(cx, &view),
        vec![(0, 0), (0, BAR), (0, 3 * BAR), (1, 0)],
        "첫 줄은 기준부터 끝까지, 마지막 줄은 처음부터 커서까지"
    );
}

#[gpui_kit::test]
fn shift_v_selects_whole_tracks(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "v-line");
    press(cx, handle, "j shift-v");
    assert_eq!(visual(cx, &view), Some(VisualKind::Time));
    assert_eq!(status_mode(cx, handle), "V-LINE");
    assert_eq!(selected(cx, &view), vec![(1, 0)]);
    press(cx, handle, "j");
    assert_eq!(selected(cx, &view), vec![(1, 0), (2, 2 * BAR)]);
}

#[gpui_kit::test]
fn ctrl_v_selects_rectangle(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "v-block");
    press(cx, handle, "ctrl-v l j");
    assert_eq!(visual(cx, &view), Some(VisualKind::Block));
    assert_eq!(status_mode(cx, handle), "V-BLOCK");
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, BAR), (1, 0)]);
}

#[gpui_kit::test]
fn visual_then_d_deletes_and_ends_visual(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "v-d");
    press(cx, handle, "v l d");
    assert_eq!(layout(cx, &view)[0], vec![(3 * BAR, BAR)]);
    assert_eq!(visual(cx, &view), None);
    assert_eq!(selected(cx, &view), [] as [(usize, u64); 0]);
    assert_eq!(status_mode(cx, handle), "NORMAL");
    // y도 비주얼을 끝낸다
    press(cx, handle, "j shift-v y");
    wait(cx, handle);
    assert_eq!(clip_board(cx), vec![(0, 0, 2 * BAR)]);
    assert_eq!(visual(cx, &view), None);
}

#[gpui_kit::test]
fn escape_and_same_key_end_visual(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "v-end");
    press(cx, handle, "v v");
    assert_eq!(visual(cx, &view), None);
    assert_eq!(selected(cx, &view), [] as [(usize, u64); 0]);
    assert!(!cx.read(|cx| view.read(cx).mode_state().has_selection()));
    press(cx, handle, "v shift-v");
    assert_eq!(visual(cx, &view), Some(VisualKind::Time));
    press(cx, handle, "escape");
    assert_eq!(visual(cx, &view), None);
    assert_eq!(selected(cx, &view), [] as [(usize, u64); 0]);
    // 빈 자리에서 시작한 비주얼도 선택 중(Esc가 끝낸다)
    set_tick(cx, handle, &view, 2 * BAR + 10);
    press(cx, handle, "v");
    assert_eq!(selected(cx, &view), [] as [(usize, u64); 0]);
    assert!(cx.read(|cx| view.read(cx).mode_state().has_selection()));
    press(cx, handle, "escape");
    assert_eq!(visual(cx, &view), None);
    // 뷰를 바꾸면 끝난다
    press(cx, handle, "v g a");
    assert_eq!(visual(cx, &view), None);
}

// ---------- 15. 반복 ----------

#[gpui_kit::test]
fn dot_repeats_clip_operator_and_refuses_other_view(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "dot");
    set_tick(cx, handle, &view, 1000);
    press(cx, handle, "d l");
    assert_eq!(layout(cx, &view)[0], vec![(BAR, BAR), (3 * BAR, BAR)]);
    set_tick(cx, handle, &view, 3 * BAR + 10);
    press(cx, handle, ".");
    assert_eq!(layout(cx, &view)[0], vec![(BAR, BAR)]);
    press(cx, handle, "g a");
    assert_eq!(
        cx.read(|cx| view.read(cx).mode_state().view()),
        View::PianoRoll
    );
    press(cx, handle, ".");
    assert_eq!(layout(cx, &view)[0], vec![(BAR, BAR)]);
    assert!(
        last_message(cx, &view).contains("배치 뷰"),
        "{}",
        last_message(cx, &view)
    );
}

// ---------- 16. Shift 키 ----------

#[gpui_kit::test]
fn vim_shift_h_l_trim_clip_end_and_shift_j_joins(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "shift-keys");
    set_tick(cx, handle, &view, 3 * BAR);
    press(cx, handle, "shift-l");
    assert_eq!(layout(cx, &view)[0][2], (3 * BAR, 2 * BAR));
    press(cx, handle, "shift-h");
    assert_eq!(layout(cx, &view)[0][2], (3 * BAR, BAR));
    press(cx, handle, ">");
    assert_eq!(layout(cx, &view)[0][2], (3 * BAR, 2 * BAR));
    press(cx, handle, "<");
    assert_eq!(layout(cx, &view)[0][2], (3 * BAR, BAR));
    set_tick(cx, handle, &view, 0);
    press(cx, handle, "shift-j");
    assert_eq!(layout(cx, &view)[0], vec![(0, 2 * BAR), (3 * BAR, BAR)]);
}

// ---------- 17. 기본 프리셋 ----------

#[gpui_kit::test]
fn default_preset_arrangement_unchanged(cx: &mut TestAppContext) {
    let (handle, view) = setup_with(cx, "default", Preset::Default);
    press(cx, handle, "shift-l");
    assert_eq!(selected(cx, &view), vec![(0, 0)], "Shift+l 은 선택 넓히기");
    assert_eq!(visual(cx, &view), None);
    press(cx, handle, "escape v");
    assert_eq!(
        cx.read(|cx| view.read(cx).mode_state().view()),
        View::PianoRoll,
        "v 는 뷰 전환"
    );
}

// ---------- 비주얼 뒤 클립 키(결정 6절 6, 자체 점검) ----------

#[gpui_kit::test]
fn clip_keys_on_visual_selection_end_visual_and_keep_selection(cx: &mut TestAppContext) {
    let (handle, view) = setup(cx, "v-alt");
    press(cx, handle, "v l");
    assert_eq!(selected(cx, &view), vec![(0, 0), (0, BAR)]);
    press(cx, handle, "alt-l");
    assert_eq!(visual(cx, &view), None);
    assert_eq!(
        layout(cx, &view)[0],
        vec![(BAR, BAR), (2 * BAR, BAR), (3 * BAR, BAR)]
    );
    assert_eq!(
        selected(cx, &view),
        vec![(0, BAR), (0, 2 * BAR)],
        "선택은 옮긴 클립 그대로 남는다"
    );
    assert_eq!(status_mode(cx, handle), "NORMAL");
}
