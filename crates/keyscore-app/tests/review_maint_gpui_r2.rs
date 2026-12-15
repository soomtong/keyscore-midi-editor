//! 정비 gpui-kit 1.0(공식 GPUI 0.3) 적대적 리뷰 2회차(`docs/reports/maint/gpui-kit-1.0/review-2.md`).
//! 실패하는 시험은 리뷰 지적 사항이고, 통과하는 시험은 회귀 방지로 남긴다.

mod support;
use support::OpenNow as _;

use std::path::{Path, PathBuf};

use futures::FutureExt as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::autosave;
use keyscore_app::files;
use keyscore_app::settings_window;
use keyscore_app::window::{ProjectWindow, open_project_windows};
use keyscore_app::{init, open_project_window};
use keyscore_core::{Project, ksq};

fn start(cx: &mut TestAppContext, name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("ks-review-maint-r2-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    cx.update(|cx| init(cx, dir.join("settings.json")));
    dir
}

fn sample() -> Project {
    ksq::from_str(
        r#"{"tracks": [{"name": "Lead", "channel": 1,
            "clips": [{"start": 0, "length": 3840, "notes": [[0, 480, 60, 51492]]}]}]}"#,
    )
    .unwrap()
    .0
}

fn write_sample(path: &Path) {
    std::fs::write(path, ksq::to_string(&sample())).unwrap();
}

fn windows(cx: &mut TestAppContext) -> Vec<Entity<ProjectWindow>> {
    let open = cx.update(|cx| cx.windows());
    cx.update(|cx| open_project_windows(cx))
        .into_iter()
        .filter(|w| open.contains(&cx.read(|cx| w.read(cx).window_handle())))
        .collect()
}

fn doc_path(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Option<PathBuf> {
    cx.read(|cx| {
        view.read(cx)
            .document()
            .read(cx)
            .path()
            .map(Path::to_path_buf)
    })
}

fn plant_dead(auto: &Path, key: &str, path: &Path) {
    std::fs::create_dir_all(auto).unwrap();
    std::fs::write(auto.join(format!("{key}.ksq")), ksq::to_string(&sample())).unwrap();
    let meta = serde_json::json!({
        "path": path.display().to_string(),
        "read_only": null,
        "session": format!("dead-{key}"),
        "pid": 999_999,
    });
    std::fs::write(auto.join(format!("{key}.json")), meta.to_string()).unwrap();
}

fn claimable(content: &Path) -> bool {
    std::fs::File::open(content).is_ok_and(|f| f.try_lock().is_ok())
}

/// 복구 시트에 [복구]로 답하고, 복구가 저장본을 잠근(= 경로를 예약하고 창을 요청한) 직후까지만 실행기를 돌린다.
/// 창은 아직 열리지 않았다.
fn answer_recover_until_claimed(cx: &mut TestAppContext, content: &Path) {
    let (host, _) = cx
        .open_now(|cx| open_project_window(Project::new(), cx))
        .unwrap();
    cx.update_window(host, |_, window, _| window.activate_window())
        .unwrap();
    cx.update(autosave::offer_recovery);
    cx.run_until_parked();
    assert!(cx.has_pending_prompt(), "복구 시트가 없다");
    cx.simulate_prompt_answer("복구");
    let mut ticks = 0;
    while claimable(content) {
        assert!(cx.executor().tick(), "복구가 저장본을 잠그지 않았다");
        ticks += 1;
        assert!(ticks < 1000);
    }
}

/// 리뷰 1 지적 2(여는 중 옮긴 파일)의 복구 판. 복구는 저장본을 잠그고 경로를 예약한 뒤 다음 틱에 창을 연다.
/// 그 사이 원래 파일을 옮기고 새 이름으로 열면, 파일 열기 쪽은 읽은 때의 정체를 문서에 넘기도록 고쳤지만 복구는
/// 창에 붙이는 때(`mark_recovered`)에 정체를 잡으므로 옮긴 파일을 알아보지 못한다.
#[gpui_kit::test]
fn review_recover_여는_중_옮긴_원래_파일을_새_이름으로_열면_복구_창을_받는다(
    cx: &mut TestAppContext,
) {
    let dir = start(cx, "recover-moved");
    let path = dir.join("song.ksq");
    write_sample(&path);
    let auto = cx.read(autosave::autosave_dir);
    plant_dead(&auto, "song", &path);
    answer_recover_until_claimed(cx, &auto.join("song.ksq"));
    let moved = dir.join("moved.ksq");
    std::fs::rename(&path, &moved).unwrap();
    let request = cx.update(|cx| files::open_path(&moved, cx));
    cx.run_until_parked();
    let (_, view) = request.now_or_never().unwrap().unwrap();
    let recovered: Vec<_> = windows(cx)
        .into_iter()
        .filter(|w| cx.read(|cx| w.read(cx).document().read(cx).is_recovered()))
        .collect();
    assert_eq!(recovered.len(), 1, "복구 창이 없다");
    assert_eq!(
        doc_path(cx, &recovered[0]).as_deref(),
        Some(path.as_path()),
        "복구 창이 원래 경로를 받지 못했다"
    );
    assert_eq!(
        view,
        recovered[0],
        "옮긴 원래 파일이 복구 창과 따로 새 창에 열렸다(창 {}개)",
        windows(cx).len()
    );
}

/// 여는 중 파일을 옮기고 옛 경로에 다른 파일을 쓴 뒤 옮긴 이름으로 연다. 예약의 정체(읽은 때)로 기다렸다가,
/// 첫 창이 열리면 그 창의 경로에 다른 파일이 있으므로 기억한 정체를 쓰지 않는다(`is_document_file`). 옮긴 파일은
/// 새 창에 열리지만, 두 창의 저장 경로가 달라 같은 파일을 번갈아 덮어쓰지 않는다. 이를 고정해 둔다.
#[gpui_kit::test]
fn review_open_path_여는_중_옮기고_옛_경로에_새_파일이_오면_두_창의_저장_경로가_다르다(
    cx: &mut TestAppContext,
) {
    let dir = start(cx, "moved-replaced");
    let path = dir.join("song.ksq");
    write_sample(&path);
    let first = cx.update(|cx| files::open_path(&path, cx));
    let moved = dir.join("moved.ksq");
    std::fs::rename(&path, &moved).unwrap();
    std::fs::write(&path, ksq::to_string(&Project::new())).unwrap();
    let second = cx.update(|cx| files::open_path(&moved, cx));
    cx.run_until_parked();
    let (_, a) = first.now_or_never().unwrap().unwrap();
    let (_, b) = second.now_or_never().unwrap().unwrap();
    if a != b {
        let pa = doc_path(cx, &a).unwrap();
        let pb = doc_path(cx, &b).unwrap();
        assert!(!same_inode(&pa, &pb), "{pa:?} {pb:?}");
    }
}

fn render(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .unwrap();
}

fn shown(cx: &mut TestAppContext, handle: AnyWindowHandle, id: &'static str) -> Option<String> {
    cx.update_window(handle, |_, window, _| {
        window
            .try_find(id)
            .and_then(|e| e.value().map(str::to_owned))
    })
    .unwrap()
}

fn mouse(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    id: &'static str,
    button: gpui_kit::MouseButton,
) {
    let at = cx
        .update_window(handle, |_, window, _| window.find(id).bounds().center())
        .unwrap();
    let mut vcx = gpui_kit::VisualTestContext::from_window(handle, cx);
    vcx.simulate_mouse_down(at, button, gpui_kit::Modifiers::none());
    vcx.simulate_mouse_up(at, button, gpui_kit::Modifiers::none());
    cx.run_until_parked();
    render(cx, handle);
}

/// 입력란을 고치는 중 그 입력란 안을 오른쪽·가운데 버튼으로 눌러도 입력이 이어진다(`mark_field_press`).
/// 1회차는 인스펙터 이름만 봤다. 트랜스포트 템포·박자 입력란을 본다.
#[gpui_kit::test]
fn review_focus_템포_박자_입력란_안의_오른쪽_가운데_누름은_입력을_끊지_않는다(
    cx: &mut TestAppContext,
) {
    let mut fails = Vec::new();
    for (field, text) in [("transport-tempo", "9"), ("transport-meter", "3")] {
        for button in [gpui_kit::MouseButton::Right, gpui_kit::MouseButton::Middle] {
            start(cx, &format!("focus-{field}-{button:?}"));
            let (handle, _) = cx.open_now(|cx| open_project_window(sample(), cx)).unwrap();
            cx.update_window(handle, |_, window, _| window.activate_window())
                .unwrap();
            cx.run_until_parked();
            render(cx, handle);
            cx.update_window(handle, |_, window, cx| window.click(field, cx))
                .unwrap();
            cx.run_until_parked();
            render(cx, handle);
            cx.simulate_keystrokes(handle, "cmd-a backspace");
            cx.simulate_input(handle, text);
            cx.run_until_parked();
            render(cx, handle);
            mouse(cx, handle, field, button);
            cx.simulate_input(handle, text);
            cx.run_until_parked();
            render(cx, handle);
            let got = shown(cx, handle, field);
            let want = format!("{text}{text}");
            if got.as_deref() != Some(want.as_str()) {
                fails.push(format!("{field} {button:?}: {got:?}"));
            }
        }
    }
    assert!(fails.is_empty(), "{fails:?}");
}

/// 설정 창이 열리기 전에 `open_then` 콜백 안에서 다시 `open_then`을 부르면(창이 막 생긴 때) 둘째 콜백도 같은 창으로
/// 바로 한 번 불리고 창은 하나다.
#[gpui_kit::test]
fn review_settings_open_then_콜백_안에서_다시_부르면_같은_창으로_한_번(
    cx: &mut TestAppContext,
) {
    start(cx, "settings-nested");
    let before = cx.update(|cx| cx.windows().len());
    let calls = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let outer = calls.clone();
    cx.update(|cx| {
        settings_window::open_then(cx, None, move |h1, _, cx| {
            outer.borrow_mut().push(("outer", h1));
            let inner = outer.clone();
            settings_window::open_then(cx, None, move |h2, _, _| {
                inner.borrow_mut().push(("inner", h2));
            });
        });
    });
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| cx.windows().len()), before + 1);
    let calls = calls.borrow();
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert_eq!(calls[0].1, calls[1].1);
}

fn same_inode(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    match (std::fs::metadata(a), std::fs::metadata(b)) {
        (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
        _ => a == b,
    }
}
