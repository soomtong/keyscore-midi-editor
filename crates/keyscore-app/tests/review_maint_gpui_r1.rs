//! 정비 gpui-kit 1.0(공식 GPUI 0.3) 적대적 리뷰 1회차(`docs/reports/maint/gpui-kit-1.0/review-1.md`).
//! 실패하는 시험은 리뷰 지적 사항이고, 통과하는 시험은 회귀 방지로 남긴다.

mod support;
use support::OpenNow as _;

use std::path::{Path, PathBuf};

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Action, AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::actions::args::SettingsSection;
use keyscore_app::actions::{file, track};
use keyscore_app::autosave;
use keyscore_app::files;
use keyscore_app::settings_window;
use keyscore_app::window::{ProjectWindow, open_project_windows};
use keyscore_app::{init, open_project_window};
use keyscore_core::{Project, ksq};

fn start(cx: &mut TestAppContext, name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("ks-review-maint-r1-{}-{name}", std::process::id()));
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

fn windows_with_path(cx: &mut TestAppContext, path: &Path) -> usize {
    windows(cx)
        .iter()
        .filter(|w| cx.read(|cx| w.read(cx).document().read(cx).path() == Some(path)))
        .count()
}

fn activate(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .unwrap();
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, action: impl Action) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_action(Box::new(action), cx);
    })
    .unwrap();
    cx.run_until_parked();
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

/// 시도 1(지적 1): `open_path` 요청을 놓으면(취소) `Reservation`이 `release` 없이 drop된다. 보고서와 `find`의
/// 주석은 「끝남 신호가 이미 끝나 건너뛴다」고 하지만, `Shared::peek`은 누군가 poll하기 전에는 `None`이라 항목이
/// 「여는 중」으로 남는다. 그 경로를 연 창이 없는데도 다른 이름으로 저장이 「다른 창이 연 파일」로 거부된다.
/// 제품에서 같은 drop은 `autosave::recover`의 창 열기 실패(`continue`)에서 난다.
#[gpui_kit::test]
fn review_open_path_놓은_요청의_예약이_남아_다른_이름으로_저장을_막지_않는다(
    cx: &mut TestAppContext,
) {
    let dir = start(cx, "stale");
    let path = dir.join("song.ksq");
    write_sample(&path);
    let dropped = cx.update(|cx| files::open_path(&path, cx));
    drop(dropped);
    cx.run_until_parked();
    // 그 경로를 문서로 가진 창은 없다(요청이 창을 열었어도 경로는 붙지 않았다).
    assert_eq!(windows_with_path(cx, &path), 0);
    let (handle, view) = cx
        .open_now(|cx| open_project_window(Project::new(), cx))
        .unwrap();
    activate(cx, handle);
    run(cx, handle, track::New);
    run(cx, handle, file::SaveAs);
    assert!(cx.did_prompt_for_new_path(), "새 경로 대화상자가 없다");
    let target = path.clone();
    cx.simulate_new_path_selection(move |_| Some(target));
    cx.run_until_parked();
    let prompt = cx
        .pending_prompt()
        .map_or_default(|(m, d)| format!("{m}\n{d}"));
    assert!(
        !prompt.contains("다른 창"),
        "아무 창도 열지 않은 경로가 「다른 창이 연 파일」로 거부됐다: {prompt}"
    );
    assert_eq!(doc_path(cx, &view).as_deref(), Some(path.as_path()));
}

/// 시도 2(지적 2): 여는 중인 파일을 그 틱 안에 옮기고 새 이름으로 열면 같은 파일이 두 창에 열린다. 이전(동기
/// 열기)에는 첫 창이 이미 정체(inode)를 기억해 `moved_file_still_matches_remembered_identity`가 지켰다.
#[gpui_kit::test]
fn review_open_path_여는_중_옮긴_파일을_새_이름으로_열어도_창이_하나다(
    cx: &mut TestAppContext,
) {
    let dir = start(cx, "moved");
    let path = dir.join("song.ksq");
    write_sample(&path);
    let first = cx.update(|cx| files::open_path(&path, cx));
    let moved = dir.join("moved.ksq");
    std::fs::rename(&path, &moved).unwrap();
    let second = cx.update(|cx| files::open_path(&moved, cx));
    cx.run_until_parked();
    let (a, _) = futures::FutureExt::now_or_never(first).unwrap().unwrap();
    let (b, _) = futures::FutureExt::now_or_never(second).unwrap().unwrap();
    assert_eq!(a, b, "옮긴 파일이 두 창에 열렸다");
    assert_eq!(windows(cx).len(), 1);
}

/// 시도 3: 파일을 여는 중에 그 파일의 자동 저장본을 [복구]하면, 복구 창은 경로 없이 열리고 경로는 파일 창에만
/// 붙는다.
#[gpui_kit::test]
fn review_recover_파일을_여는_중이면_복구_창은_경로_없이_열린다(
    cx: &mut TestAppContext,
) {
    let dir = start(cx, "recover-cross");
    let path = dir.join("song.ksq");
    write_sample(&path);
    let auto = cx.read(autosave::autosave_dir);
    std::fs::create_dir_all(&auto).unwrap();
    std::fs::write(auto.join("one.ksq"), ksq::to_string(&sample())).unwrap();
    let meta = serde_json::json!({
        "path": path.display().to_string(),
        "read_only": null,
        "session": "dead-one",
        "pid": 999_999,
    });
    std::fs::write(auto.join("one.json"), meta.to_string()).unwrap();
    let (host, _) = cx
        .open_now(|cx| open_project_window(Project::new(), cx))
        .unwrap();
    activate(cx, host);
    cx.update(autosave::offer_recovery);
    cx.run_until_parked();
    assert!(cx.has_pending_prompt(), "복구 시트가 없다");
    // 파일 열기 요청을 먼저 내고(예약), 같은 틱에 복구 답을 준다.
    let opening = cx.update(|cx| files::open_path(&path, cx));
    cx.simulate_prompt_answer("복구");
    cx.run_until_parked();
    let (opened, _) = futures::FutureExt::now_or_never(opening).unwrap().unwrap();
    assert_eq!(
        windows_with_path(cx, &path),
        1,
        "같은 파일이 두 창에 열렸다"
    );
    let with_path = windows(cx)
        .into_iter()
        .find(|w| cx.read(|cx| w.read(cx).document().read(cx).path() == Some(path.as_path())))
        .unwrap();
    assert_eq!(opened, cx.read(|cx| with_path.read(cx).window_handle()));
}

/// 시도 4: 설정 창이 열리기 전에 `open_then`을 두 번 부르면 창은 하나이고, 콜백은 각각 정확히 한 번 그 창으로
/// 불린다. 창이 열린 뒤 부르면 바로 한 번 불린다.
#[gpui_kit::test]
fn review_settings_open_then_여는_중_두_번_부르면_콜백이_각각_한_번(
    cx: &mut TestAppContext,
) {
    start(cx, "settings-then");
    let calls = std::rc::Rc::new(std::cell::RefCell::new(Vec::<(u8, AnyWindowHandle)>::new()));
    let before = cx.update(|cx| cx.windows().len());
    cx.update(|cx| {
        let a = calls.clone();
        settings_window::open_then(cx, None, move |h, _, _| a.borrow_mut().push((1, h)));
        let b = calls.clone();
        settings_window::open_then(cx, Some(SettingsSection::Input), move |h, _, _| {
            b.borrow_mut().push((2, h));
        });
    });
    assert!(calls.borrow().is_empty(), "창이 열리기 전에 콜백이 불렸다");
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| cx.windows().len()), before + 1);
    let (handle, view) = cx.update(|cx| settings_window::current(cx)).unwrap();
    assert_eq!(*calls.borrow(), vec![(1, handle), (2, handle)]);
    assert_eq!(
        cx.read(|cx| view.read(cx).section()),
        SettingsSection::Input
    );
    let c = calls.clone();
    cx.update(|cx| {
        settings_window::open_then(cx, None, move |h, _, _| c.borrow_mut().push((3, h)));
    });
    cx.run_until_parked();
    assert_eq!(calls.borrow().len(), 3);
    assert_eq!(calls.borrow()[2], (3, handle));
    assert_eq!(cx.update(|cx| cx.windows().len()), before + 1);
}
