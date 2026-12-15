//! 정비 gpui-kit 1.0(공식 GPUI 0.3) 적대적 리뷰 4회차(`docs/reports/maint/gpui-kit-1.0/review-4.md`).
//! 실패하는 시험은 리뷰 지적 사항이고, 통과하는 시험은 회귀 방지로 남긴다.

mod support;
use support::OpenNow as _;

use std::path::{Path, PathBuf};

use gpui_kit::{Action, AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::actions::args::SettingsSection;
use keyscore_app::actions::keymap as km;
use keyscore_app::actions::{file, window as win};
use keyscore_app::autosave;
use keyscore_app::settings_window::{self, SettingsWindow};
use keyscore_app::window::{ProjectWindow, open_project_windows};
use keyscore_app::{init, open_project_window};
use keyscore_core::{Project, ksq};

fn start(cx: &mut TestAppContext, name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("ks-review-maint-r4-{}-{name}", std::process::id()));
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

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, action: impl Action) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_action(Box::new(action), cx);
    })
    .unwrap();
}

fn is_open(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    cx.update(|cx| cx.windows().contains(&handle))
}

/// 열린 프로젝트 창 가운데 문서 경로가 `path`인 것.
fn shown_with_path(cx: &mut TestAppContext, path: &Path) -> Vec<Entity<ProjectWindow>> {
    let open = cx.update(|cx| cx.windows());
    cx.update(|cx| open_project_windows(cx))
        .into_iter()
        .filter(|w| open.contains(&cx.read(|cx| w.read(cx).window_handle())))
        .filter(|w| cx.read(|cx| w.read(cx).document().read(cx).path() == Some(path)))
        .collect()
}

/// 손대지 않은 창에 복구 시트를 띄우고 [복구]한 뒤, 복구가 저장본을 잠근 직후(창은 아직 없음)까지만 돌린다.
fn recover_until_claimed(cx: &mut TestAppContext, auto: &Path) -> AnyWindowHandle {
    let (host, _) = cx
        .open_now(|cx| open_project_window(Project::new(), cx))
        .unwrap();
    cx.update_window(host, |_, window, _| window.activate_window())
        .unwrap();
    cx.update(autosave::offer_recovery);
    cx.run_until_parked();
    assert!(cx.has_pending_prompt(), "복구 시트가 없다");
    cx.simulate_prompt_answer("복구");
    let content = auto.join("song.ksq");
    let mut ticks = 0;
    while claimable(&content) {
        assert!(cx.executor().tick(), "복구가 저장본을 잠그지 않았다");
        ticks += 1;
        assert!(ticks < 1000);
    }
    host
}

/// 복구가 경로를 예약했고 창은 아직 없는 틈에, 시트 창(경로 없음)에서 저장 → 다른 이름으로 저장 대화상자에
/// 복구할 원래 파일 경로를 고른다. 빈 문서가 원래 파일을 덮어쓰면 안 되고(데이터 손실), 그 경로의 창은 하나다.
#[gpui_kit::test]
fn review_recover_복구_창이_열리는_사이_시트_창이_복구할_파일로_다른_이름_저장하면_덮어쓰지_않는다(
    cx: &mut TestAppContext,
) {
    let dir = start(cx, "recover-saveas-same");
    let path = dir.join("song.ksq");
    write_sample(&path);
    let before = std::fs::read_to_string(&path).unwrap();
    let auto = cx.read(autosave::autosave_dir);
    plant_dead(&auto, "song", &path);
    let host = recover_until_claimed(cx, &auto);
    run(cx, host, file::Save);
    // 대화상자가 뜰 때까지만 돌린다(복구 창이 열리기 전에 답하려고).
    let mut ticks = 0;
    while !cx.did_prompt_for_new_path() {
        assert!(cx.executor().tick(), "저장 대화상자가 없다");
        ticks += 1;
        assert!(ticks < 1000);
    }
    let target = path.clone();
    cx.simulate_new_path_selection(move |_| Some(target));
    cx.run_until_parked();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        before,
        "복구할 원래 파일을 시트 창의 빈 문서가 덮어썼다"
    );
    assert_eq!(
        shown_with_path(cx, &path).len(),
        1,
        "복구할 파일의 창이 하나가 아니다"
    );
}

/// 복구 창이 열리기 전에 사용자가 시트 창을 닫는다. 복구 창은 그대로 열리고 경로·바뀜 표시가 붙는다.
#[gpui_kit::test]
fn review_recover_복구_창이_열리는_사이_시트_창을_닫아도_복구_창은_경로를_받는다(
    cx: &mut TestAppContext,
) {
    let dir = start(cx, "recover-host-closed");
    let path = dir.join("song.ksq");
    write_sample(&path);
    let auto = cx.read(autosave::autosave_dir);
    plant_dead(&auto, "song", &path);
    let host = recover_until_claimed(cx, &auto);
    run(cx, host, win::Close);
    cx.run_until_parked();
    assert!(!is_open(cx, host), "손대지 않은 시트 창이 닫히지 않았다");
    let shown = shown_with_path(cx, &path);
    assert_eq!(shown.len(), 1, "복구 창이 경로를 받지 못했다");
    assert!(
        cx.read(|cx| shown[0].read(cx).document().read(cx).is_dirty()),
        "복구 창이 바뀜 표시를 받지 못했다"
    );
}

/// 프로젝트 창에서 키맵 내보내기를 내면 설정 창을 열어 넘긴다. 설정 창이 열리기 전에 설정 창을 구역 없이 다시
/// 부르면, 창은 하나이고 구역은 키맵이며 넘긴 내보내기는 그 창에서 돈다.
///
/// 다시 부를 때 다른 구역(예: 메트로놈)을 주면 넘긴 Action이 설정 창의 처리기에 닿지 못하고 전역 `forward`로
/// 되돌아와 끝없이 돈다(앱이 멈춘다). 이미 다른 구역에 열린 설정 창으로 넘길 때도 같고 main에서도 같아(리뷰 4
/// 지적 1, 범위 밖) 여기서는 시험하지 않는다. 그 시험은 실행기를 멈추지 못해 게이트를 막는다.
#[gpui_kit::test]
fn review_settings_넘긴_내보내기가_여는_사이_설정_창을_다시_불러도_창_하나에서_돈다(
    cx: &mut TestAppContext,
) {
    let dir = start(cx, "forward-export");
    let (project, _) = cx
        .open_now(|cx| open_project_window(Project::new(), cx))
        .unwrap();
    let before = cx.update(|cx| cx.windows().len());
    run(cx, project, km::Export);
    cx.update(|cx| settings_window::open(cx, None));
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| cx.windows().len()),
        before + 1,
        "설정 창이 하나가 아니다"
    );
    let (_, view): (AnyWindowHandle, Entity<SettingsWindow>) = cx
        .update(|cx| settings_window::current(cx))
        .expect("설정 창이 없다");
    assert_eq!(
        cx.read(|cx| view.read(cx).section()),
        SettingsSection::Keymap
    );
    assert!(cx.did_prompt_for_new_path(), "넘긴 내보내기가 돌지 않았다");
    let out = dir.join("out.json");
    let target = out.clone();
    cx.simulate_new_path_selection(move |_| Some(target));
    cx.run_until_parked();
    assert!(out.exists(), "내보내기가 파일을 쓰지 않았다");
}
