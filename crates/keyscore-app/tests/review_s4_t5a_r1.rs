//! S4-T5a 적대적 리뷰 1(`docs/reports/s4-t5a/review-1.md`). 세그먼트 버튼이 포커스를 주 뷰로 돌려 주는지,
//! 새 창이 손대지 않은 창으로 남는지(자동 저장본·끝내기)를 깨뜨려 본다.

mod support;
use support::OpenNow as _;

use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Action, AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::actions::{app, file, palette, search};
use keyscore_app::autosave::{self, AUTOSAVE_DELAY};
use keyscore_app::mode::View;
use keyscore_app::window::{ProjectWindow, open_project_windows};
use keyscore_app::{init, open_project_window};
use keyscore_core::Project;

const PIANO_ROLL: &str = "view-segment-pianoroll";
const ARRANGEMENT: &str = "view-segment-arrangement";

fn start(cx: &mut TestAppContext, name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ks-review1-s4t5a-{}-{name}", std::process::id()));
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

fn open_starter(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<ProjectWindow>) {
    let (handle, view) = cx
        .open_now(|cx| open_project_window(Project::starter(), cx))
        .unwrap();
    activate(cx, handle);
    (handle, view)
}

fn windows(cx: &mut TestAppContext) -> Vec<Entity<ProjectWindow>> {
    let open = cx.update(|cx| cx.windows());
    cx.update(|cx| open_project_windows(cx))
        .into_iter()
        .filter(|w| open.contains(&cx.read(|cx| w.read(cx).window_handle())))
        .collect()
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, action: impl Action) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_action(Box::new(action), cx);
    })
    .unwrap();
    cx.run_until_parked();
    render(cx, handle);
}

fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, id: &'static str) {
    cx.update_window(handle, |_, window, cx| window.click(id, cx))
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

fn type_text(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str) {
    cx.simulate_input(handle, text);
    cx.run_until_parked();
    render(cx, handle);
}

fn view_of(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> View {
    cx.read(|cx| view.read(cx).mode_state().view())
}

fn tempo_focused(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    view: &Entity<ProjectWindow>,
) -> bool {
    let view = view.clone();
    cx.update_window(handle, move |_, window, cx| {
        view.read(cx).transport_tempo_focused(window, cx)
    })
    .unwrap()
}

// ---------- 세그먼트 버튼과 포커스 ----------

/// 결정 3절 3: 「누른 뒤의 키는 주 뷰로 간다」. 템포 입력란에 포커스가 있을 때 세그먼트를 누르면 뷰는 바뀌고
/// 키는 주 뷰로 가야 한다. 다른 겹 바깥 버튼(인스펙터 등)은 클릭 처리기에서 `focus_document`를 부른다.
#[gpui_kit::test]
fn segment_click_while_tempo_field_focused_returns_keys_to_main_view(cx: &mut TestAppContext) {
    start(cx, "tempo-focus");
    let (handle, view) = open_starter(cx);
    click(cx, handle, "transport-tempo");
    assert!(
        tempo_focused(cx, handle, &view),
        "템포 입력란에 포커스가 없다"
    );
    click(cx, handle, ARRANGEMENT);
    assert_eq!(view_of(cx, &view), View::Arrangement);
    assert!(
        !tempo_focused(cx, handle, &view),
        "세그먼트를 누른 뒤에도 템포 입력란이 포커스를 쥐고 있다"
    );
    press(cx, handle, "v");
    assert_eq!(
        view_of(cx, &view),
        View::PianoRoll,
        "누른 뒤의 `v`가 주 뷰로 가지 않았다"
    );
}

/// 같은 경우를 인스펙터 이름 입력란에서. 치던 글이 문서(키)로 새지 않고, 누른 뒤의 키는 주 뷰로 간다.
#[gpui_kit::test]
fn segment_click_while_inspector_name_focused_returns_keys_to_main_view(cx: &mut TestAppContext) {
    start(cx, "name-focus");
    let (handle, view) = open_starter(cx);
    click(cx, handle, "inspector-name");
    type_text(cx, handle, "x");
    click(cx, handle, ARRANGEMENT);
    assert_eq!(view_of(cx, &view), View::Arrangement);
    press(cx, handle, "v");
    assert_eq!(
        view_of(cx, &view),
        View::PianoRoll,
        "누른 뒤의 `v`가 주 뷰로 가지 않았다(입력란에 글자로 들어갔다)"
    );
}

/// 팔레트가 열린 채 세그먼트를 누르면: 팔레트 밖 누름이므로 팔레트가 닫히고, 뒤의 키는 주 뷰로 간다.
#[gpui_kit::test]
fn segment_click_with_palette_open_closes_palette_and_keys_reach_main_view(
    cx: &mut TestAppContext,
) {
    start(cx, "palette");
    let (handle, view) = open_starter(cx);
    run(cx, handle, palette::Open);
    assert!(cx.read(|cx| view.read(cx).palette_open()));
    click(cx, handle, ARRANGEMENT);
    assert!(
        !cx.read(|cx| view.read(cx).palette_open()),
        "팔레트가 열린 채다"
    );
    assert_eq!(view_of(cx, &view), View::Arrangement);
    press(cx, handle, "v");
    assert_eq!(view_of(cx, &view), View::PianoRoll);
}

/// 검색 막대(입력란)가 열린 채 세그먼트를 누른 뒤의 키도 주 뷰로 간다.
#[gpui_kit::test]
fn segment_click_with_search_bar_open_returns_keys_to_main_view(cx: &mut TestAppContext) {
    start(cx, "search");
    let (handle, view) = open_starter(cx);
    run(cx, handle, search::Open);
    assert!(cx.read(|cx| view.read(cx).search_bar_open()));
    click(cx, handle, ARRANGEMENT);
    assert_eq!(view_of(cx, &view), View::Arrangement);
    press(cx, handle, "v");
    assert_eq!(
        view_of(cx, &view),
        View::PianoRoll,
        "누른 뒤의 `v`가 검색 입력란으로 갔다"
    );
}

/// 문서에 포커스가 있을 때 세그먼트를 눌러도 문서는 손대지 않은 채다(편집 이력·바뀜 없음).
#[gpui_kit::test]
fn segment_clicks_keep_new_window_pristine(cx: &mut TestAppContext) {
    start(cx, "seg-pristine");
    let (handle, view) = open_starter(cx);
    click(cx, handle, ARRANGEMENT);
    click(cx, handle, PIANO_ROLL);
    assert!(cx.read(|cx| view.read(cx).document().read(cx).is_pristine()));
}

// ---------- 손대지 않은 새 창 ----------

/// 새 창(기본 트랙 둘)은 자동 저장본을 만들지 않는다.
#[gpui_kit::test]
fn new_starter_window_writes_no_autosave(cx: &mut TestAppContext) {
    start(cx, "autosave");
    cx.update(|cx| cx.dispatch_action(&file::New));
    cx.run_until_parked();
    assert_eq!(windows(cx).len(), 1);
    cx.executor()
        .advance_clock(AUTOSAVE_DELAY + Duration::from_secs(5));
    cx.run_until_parked();
    let dir = cx.read(autosave::autosave_dir);
    let saved: Vec<PathBuf> = std::fs::read_dir(&dir).map_or_default(|it| {
        it.filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "ksq"))
            .collect()
    });
    assert!(saved.is_empty(), "손대지 않은 새 창의 저장본: {saved:?}");
}

/// 손대지 않은 새 창 둘이 있어도 끝내기가 저장을 묻지 않는다.
#[gpui_kit::test]
fn quit_with_new_starter_windows_does_not_prompt(cx: &mut TestAppContext) {
    start(cx, "quit");
    let (h1, _) = open_starter(cx);
    let _ = open_starter(cx);
    cx.update_window(h1, |_, window, cx| {
        window.dispatch_action(Box::new(app::Quit), cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(
        !cx.has_pending_prompt(),
        "손대지 않은 새 창이 저장을 묻는다"
    );
}
