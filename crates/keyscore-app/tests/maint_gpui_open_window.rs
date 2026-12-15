//! 정비 gpui-kit 1.0(공식 GPUI 0.3): 창 열기가 비동기(`Task`)가 된 뒤에도 같은 파일 두 창 금지(IO-1)와
//! 설정 창 하나(7.6)가 지켜지는가. 창은 요청한 다음 틱에 생기므로, 첫 요청이 끝나기 전의 두 번째 요청을 본다.

mod support;
use support::OpenNow as _;

use std::path::{Path, PathBuf};

use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::actions::args::SettingsSection;
use keyscore_app::autosave;
use keyscore_app::files;
use keyscore_app::settings_window::{self, SettingsWindow};
use keyscore_app::window::{ProjectWindow, open_project_windows};
use keyscore_app::{init, open_project_window};
use keyscore_core::{Project, ksq};

fn start(cx: &mut TestAppContext, name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ks-maint-open-{}-{name}", std::process::id()));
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

/// 열린 프로젝트 창(닫힌 창의 뷰는 뺀다).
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

fn handle_of(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> AnyWindowHandle {
    cx.read(|cx| view.read(cx).window_handle())
}

#[gpui_kit::test]
fn open_path_같은_경로를_첫_요청이_끝나기_전에_다시_열면_창이_하나다(
    cx: &mut TestAppContext,
) {
    let dir = start(cx, "twice");
    let path = dir.join("song.ksq");
    write_sample(&path);
    let (first, second) =
        cx.update(|cx| (files::open_path(&path, cx), files::open_path(&path, cx)));
    cx.run_until_parked();
    let (first, _) = futures::FutureExt::now_or_never(first).unwrap().unwrap();
    let (second, _) = futures::FutureExt::now_or_never(second).unwrap().unwrap();
    assert_eq!(first, second, "두 요청이 다른 창을 받았다");
    assert_eq!(windows(cx).len(), 1, "같은 파일이 두 창에 열렸다");
}

#[gpui_kit::test]
fn open_path_여는_중인_파일을_다른_모양의_경로로_열어도_창이_하나다(
    cx: &mut TestAppContext,
) {
    let dir = start(cx, "alias");
    let path = dir.join("song.ksq");
    write_sample(&path);
    let link = dir.join("link.ksq");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    let roundabout = dir.join(".").join("song.ksq");
    let (a, b, c) = cx.update(|cx| {
        (
            files::open_path(&path, cx),
            files::open_path(&link, cx),
            files::open_path(&roundabout, cx),
        )
    });
    cx.run_until_parked();
    let handles: Vec<_> = [a, b, c]
        .into_iter()
        .map(|t| futures::FutureExt::now_or_never(t).unwrap().unwrap().0)
        .collect();
    assert!(handles.iter().all(|h| *h == handles[0]), "{handles:?}");
    assert_eq!(windows(cx).len(), 1);
}

#[gpui_kit::test]
fn open_path_첫_요청이_실패하면_기다린_요청도_제_오류를_낸다(
    cx: &mut TestAppContext,
) {
    let dir = start(cx, "fail");
    let path = dir.join("broken.ksq");
    std::fs::write(&path, "이건 ksq가 아니다").unwrap();
    let (first, second) =
        cx.update(|cx| (files::open_path(&path, cx), files::open_path(&path, cx)));
    cx.run_until_parked();
    assert!(futures::FutureExt::now_or_never(first).unwrap().is_err());
    assert!(futures::FutureExt::now_or_never(second).unwrap().is_err());
    assert_eq!(windows(cx).len(), 0);
}

/// 같은 파일의 저장본 둘을 한 번에 복구하면, 창은 둘이어도 파일 경로는 한 창에만 붙는다. 창이 열린 뒤에야 문서에
/// 경로가 붙으므로, 둘째 저장본은 첫째의 경로 예약을 보고 경로 없이 열려야 한다.
#[gpui_kit::test]
fn recover_같은_파일의_저장본_둘이면_경로는_한_창에만_붙는다(
    cx: &mut TestAppContext,
) {
    let dir = start(cx, "recover-two");
    let path = dir.join("song.ksq");
    write_sample(&path);
    let auto = cx.read(autosave::autosave_dir);
    std::fs::create_dir_all(&auto).unwrap();
    for key in ["one", "two"] {
        std::fs::write(auto.join(format!("{key}.ksq")), ksq::to_string(&sample())).unwrap();
        let meta = serde_json::json!({
            "path": path.display().to_string(),
            "read_only": null,
            "session": format!("dead-{key}"),
            "pid": 999_999,
        });
        std::fs::write(auto.join(format!("{key}.json")), meta.to_string()).unwrap();
    }
    let (host, _) = cx
        .open_now(|cx| open_project_window(Project::new(), cx))
        .unwrap();
    cx.update_window(host, |_, window, _| window.activate_window())
        .unwrap();
    cx.update(autosave::offer_recovery);
    cx.run_until_parked();
    assert!(cx.has_pending_prompt(), "복구 시트가 없다");
    cx.simulate_prompt_answer("복구");
    cx.run_until_parked();
    assert_eq!(
        windows_with_path(cx, &path),
        1,
        "같은 파일이 두 창에 열렸다"
    );
    // 두 저장본이 다 열렸다(손대지 않은 호스트 창은 닫힌다).
    assert_eq!(windows(cx).len(), 2);
    // 복구가 끝나 예약이 풀렸으므로, 그 파일을 다시 열면 경로가 붙은 창을 받는다.
    let (again, view) = cx.open_now(|cx| files::open_path(&path, cx)).unwrap();
    let with_path = windows(cx)
        .into_iter()
        .find(|w| cx.read(|cx| w.read(cx).document().read(cx).path() == Some(path.as_path())))
        .unwrap();
    assert_eq!(again, handle_of(cx, &with_path));
    assert_eq!(view, with_path);
}

#[gpui_kit::test]
fn settings_open_창이_열리기_전에_다시_부르면_창이_하나이고_마지막_구역이다(
    cx: &mut TestAppContext,
) {
    start(cx, "settings");
    let before = cx.update(|cx| cx.windows().len());
    cx.update(|cx| {
        settings_window::open(cx, None);
        settings_window::open(cx, Some(SettingsSection::Metronome));
        settings_window::open(cx, None);
    });
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| cx.windows().len()),
        before + 1,
        "설정 창이 둘 열렸다"
    );
    let (_, view): (AnyWindowHandle, Entity<SettingsWindow>) = cx
        .update(|cx| settings_window::current(cx))
        .expect("설정 창이 없다");
    assert_eq!(
        cx.read(|cx| view.read(cx).section()),
        SettingsSection::Metronome
    );
}
