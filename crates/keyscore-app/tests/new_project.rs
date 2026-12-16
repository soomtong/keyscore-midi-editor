//! S4-T5a 새 프로젝트 기본값(REQ 2 「새 프로젝트 기본값」)과 주 뷰 위 세그먼트 버튼(REQ 7.6 「피아노롤 ↔ 배치 뷰」).
//! 규칙은 `docs/decisions/2026-12-16-s4-t5-new-project-and-clipboard.md` 2–3절, 시험 목록은
//! `docs/reports/s4-t5a/plan.md`.

mod support;
use support::OpenNow as _;

use std::path::PathBuf;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Action, AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::actions::{file, mode, track, view as view_actions};
use keyscore_app::files;
use keyscore_app::mode::{Mode, View};
use keyscore_app::window::{ProjectWindow, open_project_windows};
use keyscore_app::{init, open_project_window};
use keyscore_core::{Key, Project, Tempo, Tick, TimeSignature, ksq};

const PIANO_ROLL: &str = "view-segment-pianoroll";
const ARRANGEMENT: &str = "view-segment-arrangement";

// ---------- 도우미 ----------

fn start(cx: &mut TestAppContext, name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ks-s4t5a-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| init(cx, dir.join("settings.json")));
    dir
}

fn render(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .unwrap();
}

fn activate(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    render(cx, handle);
}

fn windows(cx: &mut TestAppContext) -> Vec<Entity<ProjectWindow>> {
    let open = cx.update(|cx| cx.windows());
    cx.update(|cx| open_project_windows(cx))
        .into_iter()
        .filter(|w| open.contains(&cx.read(|cx| w.read(cx).window_handle())))
        .collect()
}

fn handle_of(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> AnyWindowHandle {
    cx.read(|cx| view.read(cx).window_handle())
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, action: impl Action) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_action(Box::new(action), cx);
    })
    .unwrap();
    cx.run_until_parked();
    render(cx, handle);
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    for key in keys.split_whitespace() {
        cx.simulate_keystrokes(handle, key);
        cx.run_until_parked();
        render(cx, handle);
    }
}

fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, id: &'static str) {
    cx.update_window(handle, |_, window, cx| window.click(id, cx))
        .unwrap();
    cx.run_until_parked();
    render(cx, handle);
}

fn doc(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Project {
    cx.read(|cx| view.read(cx).document().read(cx).project().clone())
}

fn view_of(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> View {
    cx.read(|cx| view.read(cx).mode_state().view())
}

fn mode_of(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Mode {
    cx.read(|cx| view.read(cx).mode_state().mode())
}

/// `File > New`로 새 창을 연다. 다른 창이 있으면 그 창에서 낸다.
fn new_window(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<ProjectWindow>) {
    let before = windows(cx);
    if let Some(first) = before.first() {
        let h = handle_of(cx, first);
        run(cx, h, file::New);
    } else {
        cx.update(|cx| cx.dispatch_action(&file::New));
        cx.run_until_parked();
    }
    let after = windows(cx);
    let view = after
        .into_iter()
        .find(|w| !before.contains(w))
        .expect("새 창이 없다");
    let handle = handle_of(cx, &view);
    activate(cx, handle);
    (handle, view)
}

/// 세그먼트 버튼의 선택 모양: (피아노롤, 배치 뷰).
fn segment(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> (bool, bool) {
    cx.read(|cx| view.read(cx).view_segment_selected())
}

// ---------- 새 프로젝트 기본값 ----------

#[gpui_kit::test]
fn new_action_opens_lead_and_drums_window(cx: &mut TestAppContext) {
    start(cx, "new");
    let (_, view) = new_window(cx);
    let p = doc(cx, &view);
    let tracks: Vec<(String, u8, usize)> = p
        .tracks()
        .iter()
        .map(|t| (t.name().to_owned(), t.channel().get(), t.clips().count()))
        .collect();
    assert_eq!(
        tracks,
        [("Lead".to_owned(), 1, 0), ("Drums".to_owned(), 10, 0)]
    );
    assert_eq!(
        p.tempo_map().changes().collect::<Vec<_>>(),
        [(Tick::ZERO, Tempo::DEFAULT)]
    );
    assert_eq!(
        p.meter_map().changes().collect::<Vec<_>>(),
        [(Tick::ZERO, TimeSignature::COMMON)]
    );
    assert_eq!(p.key(), Key::None);
    let current = cx.read(|cx| view.read(cx).current_track());
    assert_eq!(
        current,
        Some(p.tracks()[0].id()),
        "현재 트랙이 Lead가 아니다"
    );
}

#[gpui_kit::test]
fn new_window_is_pristine_and_closes_without_prompt(cx: &mut TestAppContext) {
    start(cx, "pristine");
    let (handle, view) = new_window(cx);
    assert!(cx.read(|cx| view.read(cx).document().read(cx).is_pristine()));
    // 닫힌 창은 다시 그리지 않는다(`run`을 쓰지 않는다).
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_action(Box::new(keyscore_app::actions::window::Close), cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(
        !cx.has_pending_prompt(),
        "손대지 않은 새 창이 저장을 묻는다"
    );
    assert_eq!(windows(cx).len(), 0);
}

#[gpui_kit::test]
fn open_replaces_new_starter_window(cx: &mut TestAppContext) {
    let dir = start(cx, "replace");
    let path = dir.join("tune.ksq");
    std::fs::write(&path, ksq::to_string(&Project::new())).unwrap();
    let (handle, _) = new_window(cx);
    run(cx, handle, file::Open);
    assert!(cx.did_prompt_for_paths(), "열기 대화상자가 없다");
    let answer = vec![path.clone()];
    cx.simulate_path_prompt_response(move |_| Some(answer));
    cx.run_until_parked();
    let all = windows(cx);
    assert_eq!(all.len(), 1, "손대지 않은 새 창이 남았다");
    let opened = cx.read(|cx| all[0].read(cx).document().read(cx).path().map(Into::into));
    assert_eq!(opened, Some(path.canonicalize().unwrap()));
}

#[gpui_kit::test]
fn add_track_in_new_project_gets_track_3_on_channel_2(cx: &mut TestAppContext) {
    start(cx, "add-track");
    let (handle, view) = new_window(cx);
    run(cx, handle, track::New);
    let p = doc(cx, &view);
    let last = p.tracks().last().unwrap();
    assert_eq!(p.tracks().len(), 3);
    assert_eq!(last.name(), "트랙 3");
    assert_eq!(last.channel().get(), 2);
}

#[gpui_kit::test]
fn new_window_is_not_a_recent_file(cx: &mut TestAppContext) {
    start(cx, "recent");
    let before = cx.update(|cx| files::recent_files(cx));
    let _ = new_window(cx);
    let _ = new_window(cx);
    assert_eq!(cx.update(|cx| files::recent_files(cx)), before);
}

/// 열기 실패 시트를 띄울 창이 없어 여는 빈 창도 기본값이다(결정 2절 3).
#[gpui_kit::test]
fn open_failure_without_window_opens_starter_window(cx: &mut TestAppContext) {
    let dir = start(cx, "fail-host");
    let path = dir.join("gone.ksq");
    assert_eq!(windows(cx).len(), 0);
    cx.update(|cx| cx.dispatch_action(&file::OpenRecent(path.display().to_string())));
    cx.run_until_parked();
    assert!(cx.has_pending_prompt(), "실패 시트가 없다");
    let all = windows(cx);
    assert_eq!(all.len(), 1);
    let names: Vec<String> = doc(cx, &all[0])
        .tracks()
        .iter()
        .map(|t| t.name().to_owned())
        .collect();
    assert_eq!(names, ["Lead", "Drums"]);
}

// ---------- 세그먼트 버튼 ----------

fn open_plain(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<ProjectWindow>) {
    let (handle, view) = cx
        .open_now(|cx| open_project_window(Project::starter(), cx))
        .unwrap();
    activate(cx, handle);
    (handle, view)
}

#[gpui_kit::test]
fn segment_marks_current_view(cx: &mut TestAppContext) {
    start(cx, "seg-mark");
    let (handle, view) = open_plain(cx);
    let expect = |v: View| (v == View::PianoRoll, v == View::Arrangement);
    let now = view_of(cx, &view);
    assert_eq!(segment(cx, &view), expect(now));
    run(cx, handle, view_actions::Toggle);
    let toggled = view_of(cx, &view);
    assert_ne!(toggled, now);
    assert_eq!(segment(cx, &view), expect(toggled));
}

#[gpui_kit::test]
fn segment_click_switches_view(cx: &mut TestAppContext) {
    start(cx, "seg-click");
    let (handle, view) = open_plain(cx);
    click(cx, handle, ARRANGEMENT);
    assert_eq!(view_of(cx, &view), View::Arrangement);
    assert_eq!(segment(cx, &view), (false, true));
    click(cx, handle, PIANO_ROLL);
    assert_eq!(view_of(cx, &view), View::PianoRoll);
    assert_eq!(segment(cx, &view), (true, false));
}

#[gpui_kit::test]
fn segment_click_on_current_view_keeps_view(cx: &mut TestAppContext) {
    start(cx, "seg-same");
    let (handle, view) = open_plain(cx);
    click(cx, handle, ARRANGEMENT);
    click(cx, handle, ARRANGEMENT);
    assert_eq!(view_of(cx, &view), View::Arrangement);
    click(cx, handle, PIANO_ROLL);
    click(cx, handle, PIANO_ROLL);
    assert_eq!(view_of(cx, &view), View::PianoRoll);
}

#[gpui_kit::test]
fn segment_click_keeps_keys_on_main_view(cx: &mut TestAppContext) {
    start(cx, "seg-keys");
    let (handle, view) = open_plain(cx);
    click(cx, handle, ARRANGEMENT);
    assert_eq!(view_of(cx, &view), View::Arrangement);
    // 버튼이 포커스를 가져가지 않았으면 `v`가 주 뷰의 보기 전환으로 간다.
    press(cx, handle, "v");
    assert_eq!(view_of(cx, &view), View::PianoRoll);
}

#[gpui_kit::test]
fn segment_click_outside_normal_matches_menu(cx: &mut TestAppContext) {
    start(cx, "seg-step");
    // 메뉴(`view::Toggle`)의 결과를 기준으로 잰다.
    let (h_menu, v_menu) = open_plain(cx);
    run(cx, h_menu, mode::Step);
    assert_eq!(mode_of(cx, &v_menu), Mode::Step);
    let before = view_of(cx, &v_menu);
    run(cx, h_menu, view_actions::Toggle);
    let menu_result = (mode_of(cx, &v_menu), view_of(cx, &v_menu));

    let (h_seg, v_seg) = open_plain(cx);
    run(cx, h_seg, mode::Step);
    assert_eq!(view_of(cx, &v_seg), before);
    let other = if before == View::PianoRoll {
        ARRANGEMENT
    } else {
        PIANO_ROLL
    };
    click(cx, h_seg, other);
    assert_eq!((mode_of(cx, &v_seg), view_of(cx, &v_seg)), menu_result);
}

/// 입력란에 치던 글은 세그먼트를 누를 때도 다른 패널 버튼(`track-add`)을 누를 때와 같게 다뤄진다(리뷰 1 제안 4).
#[gpui_kit::test]
fn segment_click_treats_typed_name_like_other_panel_buttons(cx: &mut TestAppContext) {
    start(cx, "seg-typed");
    let lead_name = |cx: &mut TestAppContext, view: &Entity<ProjectWindow>| {
        doc(cx, view).tracks()[0].name().to_owned()
    };
    let mut names = Vec::new();
    for target in [ARRANGEMENT, "track-add"] {
        let (handle, view) = open_plain(cx);
        click(cx, handle, "inspector-name");
        cx.simulate_input(handle, "x");
        cx.run_until_parked();
        render(cx, handle);
        click(cx, handle, target);
        names.push(lead_name(cx, &view));
        // 누른 뒤의 `v`는 주 뷰로 간다(입력란에 글자로 들어가지 않는다).
        let before = view_of(cx, &view);
        press(cx, handle, "v");
        assert_ne!(
            view_of(cx, &view),
            before,
            "{target}: `v`가 주 뷰로 가지 않았다"
        );
    }
    assert_eq!(
        names[0], names[1],
        "세그먼트와 다른 버튼의 입력 처리가 다르다"
    );
}
