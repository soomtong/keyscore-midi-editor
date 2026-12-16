//! S4-T5a 적대적 리뷰 2(`docs/reports/s4-t5a/review-2.md`). 리뷰 1 지적 1의 고침(세그먼트 `on_click`이
//! `focus_document`를 부름)이 고치던 입력값·비활성 창·팝업·덮개·카운트에 새로 깨뜨린 것이 없는지 본다.
//! 새 창은 배치 뷰로 시작하므로 뷰를 바꾸는 누름은 「피아노롤」 버튼이다.

mod support;
use support::OpenNow as _;

use std::path::PathBuf;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Action, AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::actions::{edit, help, search};
use keyscore_app::mode::View;
use keyscore_app::window::ProjectWindow;
use keyscore_app::{init, open_project_window};
use keyscore_core::{Project, Tempo, Tick};

const PIANO_ROLL: &str = "view-segment-pianoroll";

fn start(cx: &mut TestAppContext, name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ks-review2-s4t5a-{}-{name}", std::process::id()));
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

fn right_click(cx: &mut TestAppContext, handle: AnyWindowHandle, id: &'static str) {
    cx.update_window(handle, |_, window, cx| window.right_click(id, cx))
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

fn dirty_tempo(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str) {
    click(cx, handle, "transport-tempo");
    press(cx, handle, "cmd-a backspace");
    type_text(cx, handle, text);
}

fn view_of(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> View {
    cx.read(|cx| view.read(cx).mode_state().view())
}

fn tempo_of(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Tempo {
    cx.read(|cx| {
        view.read(cx)
            .document()
            .read(cx)
            .project()
            .tempo_map()
            .tempo_at(Tick::ZERO)
    })
}

fn tempo_text(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> String {
    cx.read(|cx| view.read(cx).tempo_field_text(cx))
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

/// 템포 입력란에 친 값이 세그먼트를 누른 뒤 어떻게 되는가: (문서 템포, 보이는 글자, 입력란 포커스).
fn after_typed_tempo(
    cx: &mut TestAppContext,
    target: &'static str,
) -> (Tempo, String, bool, Entity<ProjectWindow>, AnyWindowHandle) {
    let (handle, view) = open_starter(cx);
    dirty_tempo(cx, handle, "200");
    click(cx, handle, target);
    (
        tempo_of(cx, &view),
        tempo_text(cx, &view),
        tempo_focused(cx, handle, &view),
        view,
        handle,
    )
}

// ---------- 고치던 입력값 ----------

/// 템포 입력란에 친 값은 세그먼트를 누를 때 다른 패널 버튼(`track-add`)을 누를 때와 같게 다뤄진다
/// (확정되지 않고 문서 값으로 돌아감). 리뷰 1 제안 4의 시험은 인스펙터 이름만 봤다.
#[gpui_kit::test]
fn segment_click_with_typed_tempo_matches_track_add(cx: &mut TestAppContext) {
    start(cx, "typed-tempo");
    let (seg_tempo, seg_text, seg_focus, seg_view, seg_handle) = after_typed_tempo(cx, PIANO_ROLL);
    let (add_tempo, add_text, add_focus, _, _) = after_typed_tempo(cx, "track-add");
    assert_eq!(
        (seg_tempo, seg_text.as_str(), seg_focus),
        (add_tempo, add_text.as_str(), add_focus),
        "세그먼트와 track-add의 템포 입력 처리가 다르다"
    );
    assert_eq!(seg_tempo, Tempo::from_bpm(120).unwrap());
    assert_ne!(seg_text, "200", "치던 템포 글자가 남았다");
    assert_eq!(view_of(cx, &seg_view), View::PianoRoll);
    press(cx, seg_handle, "v");
    assert_eq!(view_of(cx, &seg_view), View::Arrangement);
}

/// 템포 입력란의 숫자가 세그먼트 누름 뒤에 Vim 카운트로 새지 않는다. `3`이 카운트로 남으면 `v` 한 번이 세 번
/// 토글되거나(홀수면 같은 결과지만) 다른 키가 세 번 된다. 여기서는 `2`를 쳐 두 번 토글(제자리)을 가려낸다.
#[gpui_kit::test]
fn segment_click_does_not_leak_tempo_digits_as_count(cx: &mut TestAppContext) {
    start(cx, "count");
    let (handle, view) = open_starter(cx);
    dirty_tempo(cx, handle, "2");
    click(cx, handle, PIANO_ROLL);
    assert_eq!(view_of(cx, &view), View::PianoRoll);
    press(cx, handle, "v");
    assert_eq!(
        view_of(cx, &view),
        View::Arrangement,
        "템포 숫자가 카운트로 샜다"
    );
}

// ---------- 비활성 창 ----------

/// 다른 창이 활성일 때 뒤 창의 세그먼트를 누른다. 템포 입력란의 `Blur`는 창이 비활성이면 값을 되돌리지
/// 않는다(`fields.rs`의 macOS 관례). 세그먼트가 다른 패널 버튼(`track-add`)과 같게 다뤄지는지 본다.
/// 관찰(리뷰 2 지적 1, 비차단): 둘 다 포커스는 문서로 가고 치던 글자 `95`가 문서 값(120)과 다른 채 남는다.
/// 이 Task 전부터의 동작이라 여기서는 같음만 못박는다.
#[gpui_kit::test]
fn segment_click_in_inactive_window_matches_track_add(cx: &mut TestAppContext) {
    start(cx, "inactive");
    let mut results = Vec::new();
    for target in [PIANO_ROLL, "track-add"] {
        let (back, view) = open_starter(cx);
        dirty_tempo(cx, back, "95");
        let (front, _) = open_starter(cx);
        activate(cx, front);
        click(cx, back, target);
        results.push((
            target,
            tempo_of(cx, &view),
            tempo_text(cx, &view),
            tempo_focused(cx, back, &view),
        ));
    }
    let (_, seg_tempo, seg_text, seg_focus) = &results[0];
    let (_, add_tempo, add_text, add_focus) = &results[1];
    assert_eq!(
        (seg_tempo, seg_text, seg_focus),
        (add_tempo, add_text, add_focus),
        "비활성 창에서 세그먼트와 track-add가 다르다: {results:?}"
    );
    assert!(
        !*seg_focus,
        "비활성 창에서 누른 뒤에도 입력란이 포커스를 쥔다"
    );
}

// ---------- 팝업·덮개 ----------

/// 상태줄 모드 메뉴가 열린 채 세그먼트를 누르면 메뉴가 닫히고 뷰가 바뀌며 뒤의 키는 주 뷰로 간다.
#[gpui_kit::test]
fn segment_click_with_mode_menu_open(cx: &mut TestAppContext) {
    start(cx, "mode-menu");
    let (handle, view) = open_starter(cx);
    click(cx, handle, "status-mode");
    assert!(cx.read(|cx| view.read(cx).mode_menu_open()));
    click(cx, handle, PIANO_ROLL);
    assert!(
        !cx.read(|cx| view.read(cx).mode_menu_open()),
        "모드 메뉴가 열린 채다"
    );
    assert_eq!(view_of(cx, &view), View::PianoRoll);
    press(cx, handle, "v");
    assert_eq!(view_of(cx, &view), View::Arrangement);
}

/// 검색 막대가 열린 채 세그먼트를 누르면 막대는 닫힌다(포커스를 잃은 막대가 화면에 남지 않는다).
#[gpui_kit::test]
fn segment_click_closes_search_bar(cx: &mut TestAppContext) {
    start(cx, "search");
    let (handle, view) = open_starter(cx);
    run(cx, handle, search::Open);
    type_text(cx, handle, "C4");
    click(cx, handle, PIANO_ROLL);
    assert!(
        !cx.read(|cx| view.read(cx).search_bar_open()),
        "포커스를 잃은 검색 막대가 남았다"
    );
    assert_eq!(view_of(cx, &view), View::PianoRoll);
}

/// 키맵 오버레이(덮개)가 열려 있으면 세그먼트 누름은 덮개에 막혀 뷰를 바꾸지 않는다.
#[gpui_kit::test]
fn segment_click_under_keymap_overlay_does_not_switch_view(cx: &mut TestAppContext) {
    start(cx, "overlay");
    let (handle, view) = open_starter(cx);
    run(cx, handle, help::KeymapOverlay);
    assert!(cx.read(|cx| view.read(cx).overlay_page().is_some()));
    click(cx, handle, PIANO_ROLL);
    assert_eq!(
        view_of(cx, &view),
        View::Arrangement,
        "덮개 아래 세그먼트가 눌렸다"
    );
}

/// 퀀타이즈 시트(덮개)가 열려 있으면 세그먼트 누름은 시트에 막혀 뷰를 바꾸지 않는다.
#[gpui_kit::test]
fn segment_click_under_quantize_sheet_does_not_switch_view(cx: &mut TestAppContext) {
    start(cx, "sheet");
    let (handle, view) = open_starter(cx);
    run(cx, handle, edit::QuantizeSettings);
    assert!(
        cx.read(|cx| view.read(cx).quantize_sheet().is_some()),
        "시트가 열리지 않았다"
    );
    click(cx, handle, PIANO_ROLL);
    assert_eq!(
        view_of(cx, &view),
        View::Arrangement,
        "시트 아래 세그먼트가 눌렸다"
    );
}

// ---------- 오른쪽 누름 ----------

/// 템포를 고치는 중 세그먼트를 오른쪽 클릭하면 뷰는 그대로이고(클릭이 아님) 키는 주 뷰로 돌아온다(다른 겹
/// 바깥 버튼과 같은 `focus_document_on_press` 규약).
#[gpui_kit::test]
fn right_click_segment_while_tempo_focused_returns_keys(cx: &mut TestAppContext) {
    start(cx, "right");
    let (handle, view) = open_starter(cx);
    dirty_tempo(cx, handle, "95");
    right_click(cx, handle, PIANO_ROLL);
    assert_eq!(view_of(cx, &view), View::Arrangement);
    assert!(!tempo_focused(cx, handle, &view));
    press(cx, handle, "v");
    assert_eq!(view_of(cx, &view), View::PianoRoll);
    assert_eq!(tempo_of(cx, &view), Tempo::from_bpm(120).unwrap());
}
