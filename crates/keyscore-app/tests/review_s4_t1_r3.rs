//! S4-T1 적대적 리뷰 3회차의 깨뜨리기 시험(`docs/reports/s4-t1/review-3.md` 3절).
//!
//! 리뷰 2 대응 코드가 만든 새 경계를 노린다: `keep_current_track`의 배치 뷰 따라가기(되돌리기·다시 실행, 행이
//! 안 바뀌는 편집, 피아노롤 뷰, 휠로 비켜 둔 뷰포트)와 `step_ghost`의 `ReplaceNotes` 확장 고스트(밀기, 덮어쓰기,
//! 숨김 꼬리, 다음 클립에 막힘·잘림, 마디 중간 시작 클립, u64 끝). 고스트는 확정 결과(실제 문서 변화)와 대조한다.
//! `brk_` 접두는 실행해서 실패한 시험이며 실패한 채로 둔다(실패 출력은 리뷰 문서).
#![allow(
    clippy::float_cmp,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

mod support;
use support::OpenNow as _;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::actions::args::KeyLayout;
use keyscore_app::actions::{edit as edit_action, mode as mode_action, track as track_action};
use keyscore_app::app_state::AppSettings;
use keyscore_app::arrangement::{ArrangementState, Viewport};
use keyscore_app::mode::{Mode, ModeEvent, View};
use keyscore_app::pianoroll::Cursor;
use keyscore_app::window::ProjectWindow;
use keyscore_app::{init, open_project_window};
use keyscore_core::{Channel, Clip, Note, Pitch, Project, Tick, Track, TrackColor, Velocity};

const QUARTER: u64 = 960;
const BAR: u64 = QUARTER * 4;

// ---------- 도우미(tests/review_s4_t1_r2.rs와 같은 꼴) ----------

fn start(cx: &mut TestAppContext, name: &str) {
    let dir = std::env::temp_dir().join(format!("ks-arr-r3-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| init(cx, dir.join("settings.json")));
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

fn clip_with(start: u64, len: u64, notes: &[(u64, u32)]) -> Clip {
    let mut clip = Clip::new(Tick::new(start), len).unwrap();
    for &(s, l) in notes {
        clip.insert_note(note(s, l, 72)).unwrap();
    }
    clip
}

fn plain_track(name: &str) -> Track {
    Track::new(name, Channel::new(1).unwrap(), TrackColor::new(0).unwrap())
}

fn project(tracks: Vec<Track>) -> Project {
    let mut project = Project::new();
    for t in tracks {
        project.push_track(t).unwrap();
    }
    project
}

fn many_tracks(n: usize) -> Project {
    project((0..n).map(|i| plain_track(&format!("T{i}"))).collect())
}

fn open(cx: &mut TestAppContext, project: Project) -> (AnyWindowHandle, Entity<ProjectWindow>) {
    let (handle, view) = cx.open_now(|cx| open_project_window(project, cx)).unwrap();
    cx.update_window(handle, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    cx.update(|cx| AppSettings::update(cx, |s| s.input.key_layout = KeyLayout::Solfege));
    cx.run_until_parked();
    render(cx, handle);
    assert_eq!(
        cx.read(|cx| view.read(cx).mode_state().view()),
        View::Arrangement,
        "창은 배치 뷰로 연다"
    );
    (handle, view)
}

fn render(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .unwrap();
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    for key in keys.split_whitespace() {
        cx.simulate_keystrokes(handle, key);
        cx.run_until_parked();
        render(cx, handle);
    }
}

fn event(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    view: &Entity<ProjectWindow>,
    e: ModeEvent,
) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |this, cx| this.apply_mode_event(e, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    render(cx, handle);
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, action: Box<dyn gpui_kit::Action>) {
    cx.update_window(handle, |_, window, cx| window.dispatch_action(action, cx))
        .unwrap();
    cx.run_until_parked();
    render(cx, handle);
}

fn set_cursor(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    view: &Entity<ProjectWindow>,
    tick: u64,
) {
    cx.update(|cx| {
        view.read(cx).piano_roll().set_cursor(Cursor {
            tick: Tick::new(tick),
            pitch: Pitch::new(60).unwrap(),
        });
    });
    cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    render(cx, handle);
}

fn current_index(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Option<usize> {
    cx.read(|cx| {
        let this = view.read(cx);
        let id = this.current_track()?;
        this.document()
            .read(cx)
            .project()
            .tracks()
            .iter()
            .position(|t| t.id() == id)
    })
}

fn arr(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> ArrangementState {
    cx.read(|cx| view.read(cx).arrangement().clone())
}

fn arr_vp(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Viewport {
    arr(cx, view).viewport()
}

fn row_visible(v: Viewport, row: usize) -> bool {
    let row = row as f32;
    row >= v.first_row && row + 1.0 <= v.first_row + v.rows_visible() + 0.01
}

fn view_kind(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> View {
    cx.read(|cx| view.read(cx).mode_state().view())
}

// ---------- 시도 1. 트랙 옮기기의 되돌리기·다시 실행 ----------

/// 리뷰 2 지적 1의 대응(`keep_current_track`)은 되돌리기·다시 실행에도 걸리는가. 되돌리기는 `set_current_track`을
/// 지나지 않고 문서 관찰자만 지난다.
#[gpui_kit::test]
fn undo_redo_of_track_moves_keeps_cursor_row_visible(cx: &mut TestAppContext) {
    start(cx, "undo-redo-move");
    let (handle, view) = open(cx, many_tracks(40));
    let visible = arr_vp(cx, &view).rows_visible().floor() as usize;
    let moves = visible + 2;
    for _ in 0..moves {
        run(cx, handle, Box::new(track_action::MoveDown));
    }
    assert_eq!(current_index(cx, &view), Some(moves));
    for i in 0..moves {
        run(cx, handle, Box::new(edit_action::Undo));
        let row = current_index(cx, &view).unwrap();
        assert_eq!(row, moves - i - 1);
        let v = arr_vp(cx, &view);
        assert!(row_visible(v, row), "되돌리기 {i}: {v:?} 행 {row}");
    }
    for i in 0..moves {
        run(cx, handle, Box::new(edit_action::Redo));
        let row = current_index(cx, &view).unwrap();
        assert_eq!(row, i + 1);
        let v = arr_vp(cx, &view);
        assert!(row_visible(v, row), "다시 실행 {i}: {v:?} 행 {row}");
    }
}

// ---------- 시도 2. 행이 안 바뀌는 편집은 비켜 둔 뷰포트를 지킨다 ----------

/// 휠로 커서 칸을 뷰포트 밖에 둔 뒤 현재 트랙 행을 바꾸지 않는 편집(뮤트·솔로, 그 되돌리기, 다른 트랙의 클립
/// 넣기)을 한다. `keep_current_track`의 새 따라가기는 (id, 행)이 같으면 걸리지 않아야 한다.
#[gpui_kit::test]
fn edits_that_keep_the_row_do_not_steal_a_scrolled_viewport(cx: &mut TestAppContext) {
    start(cx, "keep-scroll");
    let (handle, view) = open(cx, many_tracks(40));
    let state = arr(cx, &view);
    state.scroll_by(5000.0, 400.0);
    render(cx, handle);
    let v0 = arr_vp(cx, &view);
    assert!(v0.first_row > 1.0 && v0.first_tick > 0.0, "{v0:?}");
    assert!(!row_visible(v0, 0), "커서 행 0이 비켜 있다: {v0:?}");
    run(cx, handle, Box::new(track_action::ToggleMute));
    run(cx, handle, Box::new(track_action::ToggleSolo));
    run(cx, handle, Box::new(edit_action::Undo));
    run(cx, handle, Box::new(edit_action::Redo));
    let v1 = arr_vp(cx, &view);
    assert_eq!(v1, v0, "행이 그대로인 편집이 뷰포트를 옮겼다");
}

// ---------- 시도 3. 피아노롤 뷰에서 트랙을 옮길 때 ----------

/// 피아노롤 뷰에서 트랙을 옮기면 숨은 배치 뷰 뷰포트는 그대로이고(`in_arrangement` 가드), `v`로 돌아올 때 커서 행이
/// 안 보이면 가운데로 온다(계획 2절 「돌아올 때 가운데」).
#[gpui_kit::test]
fn moving_track_in_piano_roll_leaves_arrangement_until_return(cx: &mut TestAppContext) {
    start(cx, "move-in-pianoroll");
    let (handle, view) = open(cx, many_tracks(40));
    let v0 = arr_vp(cx, &view);
    let moves = v0.rows_visible().floor() as usize + 4;
    press(cx, handle, "v");
    assert_eq!(view_kind(cx, &view), View::PianoRoll);
    for _ in 0..moves {
        run(cx, handle, Box::new(track_action::MoveDown));
    }
    assert_eq!(current_index(cx, &view), Some(moves));
    assert_eq!(arr_vp(cx, &view), v0, "숨은 배치 뷰 뷰포트는 그대로");
    press(cx, handle, "v");
    assert_eq!(view_kind(cx, &view), View::Arrangement);
    let v1 = arr_vp(cx, &view);
    assert!(row_visible(v1, moves), "돌아온 뒤 커서 행 {moves}: {v1:?}");
}

// ---------- 시도 4. 휠로 비켜 둔 뒤 행만 바뀌는 되돌리기 ----------

/// 트랙 5를 지우고 마지막 트랙으로 간 뒤, 휠로 맨 위·왼쪽으로 비켜 둔다(커서 행은 안 보인다). 되돌리기가 트랙 5를
/// 되살리면 현재 트랙(id 그대로)의 행이 하나 내려간다. 새 따라가기는 이때 뷰포트를 커서 행으로 옮긴다. 되돌리기의
/// 눈에 보이는 결과(되살아난 행 5)는 그 뒤 뷰포트 밖이다. 동작을 기록하는 시험이다(3절 시도 4, 제안 1).
#[gpui_kit::test]
fn undo_shifting_row_after_scrolling_away_moves_viewport_to_cursor(cx: &mut TestAppContext) {
    start(cx, "undo-shift-scrolled");
    let (handle, view) = open(cx, many_tracks(40));
    for _ in 0..5 {
        run(cx, handle, Box::new(track_action::Next));
    }
    assert_eq!(current_index(cx, &view), Some(5));
    run(cx, handle, Box::new(track_action::Delete));
    press(cx, handle, "ctrl-j");
    assert_eq!(current_index(cx, &view), Some(38));
    let state = arr(cx, &view);
    state.scroll_by(-1.0e6, -1.0e6);
    render(cx, handle);
    let v0 = arr_vp(cx, &view);
    assert_eq!(v0.first_row, 0.0);
    assert!(!row_visible(v0, 38), "{v0:?}");
    run(cx, handle, Box::new(edit_action::Undo));
    assert_eq!(
        current_index(cx, &view),
        Some(39),
        "되살아난 트랙 5가 위에 든다"
    );
    let v1 = arr_vp(cx, &view);
    assert!(row_visible(v1, 39), "{v1:?}");
    assert!(
        !row_visible(v1, 5),
        "되살아난 행 5는 뷰포트 밖으로 밀려났다: {v1:?}"
    );
}

// ---------- 시도 5. 고스트 = 확정 결과(여러 갈래 훑기) ----------

/// 첫 트랙 클립들의 (시작, 끝).
fn spans(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Vec<(u64, u64)> {
    cx.read(|cx| {
        let p = view.read(cx).document().read(cx).project();
        p.tracks()[0]
            .clips()
            .map(|(_, c)| (c.start().get(), c.end()))
            .collect()
    })
}

fn revision(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> u64 {
    cx.read(|cx| view.read(cx).document().read(cx).revision())
}

/// 한 갈래: 고스트를 읽고 `c enter`로 확정한 뒤 클립 범위의 변화가 고스트와 같은지 본다.
/// - 고스트 없음: 클립 범위가 그대로(노트만 바뀜).
/// - 막힘: 문서가 그대로.
/// - 고스트 [s, e): 확정 뒤 클립 범위의 합 = 전 + (e − s), [s, e)는 확정 뒤 어느 클립 안, 전 클립은 확정 뒤 어느
///   클립 안.
fn ghost_matches_commit(
    cx: &mut TestAppContext,
    name: &str,
    lead: Track,
    at: u64,
    overwrite: bool,
) -> Option<(u64, u64, bool)> {
    start(cx, name);
    let (handle, view) = open(cx, project(vec![lead]));
    set_cursor(cx, handle, &view, at);
    if overwrite {
        run(cx, handle, Box::new(mode_action::StepOverwrite));
    } else {
        event(cx, handle, &view, ModeEvent::Enter(Mode::Step));
    }
    assert_eq!(cx.read(|cx| view.read(cx).mode_state().mode()), Mode::Step);
    let ghost = cx
        .read(|cx| view.read(cx).step_ghost(cx))
        .map(|g| (g.start.get(), g.end, g.blocked));
    let before = spans(cx, &view);
    let rev = revision(cx, &view);
    press(cx, handle, "c enter");
    let after = spans(cx, &view);
    let total = |s: &[(u64, u64)]| s.iter().map(|(a, b)| u128::from(b - a)).sum::<u128>();
    let inside = |s: &[(u64, u64)], a: u64, b: u64| s.iter().any(|&(x, y)| x <= a && b <= y);
    let ctx =
        format!("{name} at={at} ow={overwrite}: 고스트 {ghost:?}, 전 {before:?}, 뒤 {after:?}");
    match ghost {
        None => assert_eq!(after, before, "고스트가 없는데 클립 범위가 바뀌었다. {ctx}"),
        Some((_, _, true)) => assert_eq!(
            revision(cx, &view),
            rev,
            "막힌 고스트인데 문서가 바뀌었다. {ctx}"
        ),
        Some((s, e, false)) => {
            assert!(e > s, "{ctx}");
            assert_eq!(
                total(&after),
                total(&before) + u128::from(e - s),
                "늘어난 양이 고스트와 다르다. {ctx}"
            );
            assert!(inside(&after, s, e), "{ctx}");
            assert!(before.iter().all(|&(a, b)| inside(&after, a, b)), "{ctx}");
        }
    }
    ghost
}

fn four_quarters() -> [(u64, u32); 4] {
    [
        (0, QUARTER as u32),
        (QUARTER, QUARTER as u32),
        (2 * QUARTER, QUARTER as u32),
        (3 * QUARTER, QUARTER as u32),
    ]
}

/// 4분음표 넷으로 찬 한 마디 클립, 다음 클립 없음. 밀기·덮어쓰기 × 커서 자리 여럿.
#[gpui_kit::test]
fn ghost_matches_commit_full_bar_clip_insert_and_overwrite(cx: &mut TestAppContext) {
    for overwrite in [false, true] {
        for at in [
            0,
            QUARTER,
            3 * QUARTER,
            3 * QUARTER + 480,
            BAR - 1,
            BAR,
            BAR + QUARTER,
        ] {
            let mut lead = plain_track("Lead");
            lead.insert_clip(clip_with(0, BAR, &four_quarters()))
                .unwrap();
            let g =
                ghost_matches_commit(cx, &format!("full-{at}-{overwrite}"), lead, at, overwrite);
            // 훑기가 빈 갈래만 지나지 않았음을 확인한다: 밀기 확장(`ReplaceNotes`)과 덮어쓰기의 「안 늘어남」
            match (overwrite, at) {
                (false, QUARTER) => assert_eq!(g, Some((BAR, 2 * BAR, false))),
                (true, QUARTER) => assert_eq!(g, None),
                _ => {}
            }
        }
    }
}

/// 다음 클립이 바로 붙음(1마디), 반 박 뒤(1마디 + 480), 두 박 뒤(1마디 + 2박). 밀기는 막히거나 잘린다.
#[gpui_kit::test]
fn ghost_matches_commit_with_next_clip_blocking_or_clipping(cx: &mut TestAppContext) {
    for next in [BAR, BAR + 480, BAR + 2 * QUARTER] {
        for at in [QUARTER, 3 * QUARTER, BAR - 1] {
            for overwrite in [false, true] {
                let mut lead = plain_track("Lead");
                lead.insert_clip(clip_with(0, BAR, &four_quarters()))
                    .unwrap();
                lead.insert_clip(clip_with(next, BAR, &[(0, 240)])).unwrap();
                let g = ghost_matches_commit(
                    cx,
                    &format!("next-{next}-{at}-{overwrite}"),
                    lead,
                    at,
                    overwrite,
                );
                match (next, at, overwrite) {
                    (BAR, QUARTER, false) => assert_eq!(g.map(|g| g.2), Some(true)),
                    (n, QUARTER, false) if n == BAR + 2 * QUARTER => {
                        assert_eq!(g, Some((BAR, BAR + 2 * QUARTER, false)));
                    }
                    _ => {}
                }
            }
        }
    }
}

/// 숨김 꼬리: 두 마디 클립을 1마디에서 나누고 오른쪽을 지워, 3박에서 시작해 끝을 넘는 노트가 꼬리로 남은 한 마디
/// 클립. 꼬리를 밀면 `splice`는 시작만 클립 안이면 된다고 보고(`need`), 고스트도 같은 계획을 써야 한다.
#[gpui_kit::test]
fn ghost_matches_commit_when_pushing_a_hidden_tail(cx: &mut TestAppContext) {
    for at in [2 * QUARTER, 3 * QUARTER, 3 * QUARTER + 480, BAR - 1] {
        for overwrite in [false, true] {
            let mut lead = plain_track("Lead");
            let id = lead
                .insert_clip(clip_with(
                    0,
                    2 * BAR,
                    &[(0, QUARTER as u32), (3 * QUARTER, 2 * QUARTER as u32)],
                ))
                .unwrap();
            let right = lead.split_clip(id, Tick::new(BAR)).unwrap();
            lead.remove_clip(right).unwrap();
            assert!(
                lead.clip(id).unwrap().notes().iter().any(|n| n.end() > BAR),
                "꼬리가 남아야 한다"
            );
            let g =
                ghost_matches_commit(cx, &format!("tail-{at}-{overwrite}"), lead, at, overwrite);
            if (at, overwrite) == (2 * QUARTER, false) {
                assert_eq!(g, Some((BAR, 2 * BAR, false)), "꼬리 밀기 확장");
            }
        }
    }
}

/// 마디 중간(2박)에서 시작하는 클립(마디 단위 늘림이 클립 시작 기준인지 절대 마디 기준인지 갈리는 곳).
#[gpui_kit::test]
fn ghost_matches_commit_for_clip_starting_mid_bar(cx: &mut TestAppContext) {
    for at in [
        2 * QUARTER,
        2 * QUARTER + 3 * QUARTER,
        BAR + 2 * QUARTER - 1,
        BAR + 2 * QUARTER,
    ] {
        for overwrite in [false, true] {
            let mut lead = plain_track("Lead");
            lead.insert_clip(clip_with(2 * QUARTER, BAR, &four_quarters()))
                .unwrap();
            ghost_matches_commit(cx, &format!("mid-{at}-{overwrite}"), lead, at, overwrite);
        }
    }
}

/// u64 끝 근처 클립에서 밀기(넘침 → 막힘)와 쓸 노트만 넘기.
#[gpui_kit::test]
fn ghost_matches_commit_near_u64_end(cx: &mut TestAppContext) {
    let start_tick = u64::MAX - 2 * BAR;
    for at in [start_tick + QUARTER, start_tick + 2 * BAR - 1] {
        for overwrite in [false, true] {
            let mut lead = plain_track("Lead");
            lead.insert_clip(clip_with(start_tick, 2 * BAR, &four_quarters()))
                .unwrap();
            ghost_matches_commit(cx, &format!("max-{at}-{overwrite}"), lead, at, overwrite);
        }
    }
}

// ---------- 시도 6. 접근성 글과 고스트 ----------

/// 클립 안 밀기로 클립이 늘어날 때 고스트는 늘어날 구간을 그리지만(리뷰 2 지적 2 대응), 접근성 이름
/// (`arrangement_step`의 `clip`)은 「클립 … 안」뿐이다. 클립 끝에서는 「이어 쓴다」를 붙인다. 지금 동작을 기록한다
/// (3절 시도 6, 제안 2).
#[gpui_kit::test]
fn arrangement_step_text_does_not_mention_push_extension(cx: &mut TestAppContext) {
    start(cx, "text-push-extend");
    let mut lead = plain_track("Lead");
    lead.insert_clip(clip_with(0, BAR, &four_quarters()))
        .unwrap();
    let (handle, view) = open(cx, project(vec![lead]));
    set_cursor(cx, handle, &view, QUARTER);
    event(cx, handle, &view, ModeEvent::Enter(Mode::Step));
    let ghost = cx.read(|cx| view.read(cx).step_ghost(cx)).map(|g| g.end);
    assert_eq!(ghost, Some(2 * BAR));
    let text = cx
        .read(|cx| view.read(cx).arrangement_step(cx))
        .unwrap()
        .clip;
    assert!(text.ends_with('안'), "{text}");
}
