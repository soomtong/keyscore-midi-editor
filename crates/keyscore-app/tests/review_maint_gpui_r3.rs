//! 정비 gpui-kit 1.0(공식 GPUI 0.3) 적대적 리뷰 3회차(`docs/reports/maint/gpui-kit-1.0/review-3.md`).
//! 실패하는 시험은 리뷰 지적 사항이고, 통과하는 시험은 회귀 방지로 남긴다.

mod support;
use support::OpenNow as _;

use std::path::{Path, PathBuf};

use futures::FutureExt as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Action, AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::actions::{file, search};
use keyscore_app::autosave;
use keyscore_app::files;
use keyscore_app::window::{ProjectWindow, open_project_windows};
use keyscore_app::{init, open_project_window};
use keyscore_core::{Project, ksq};

fn start(cx: &mut TestAppContext, name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("ks-review-maint-r3-{}-{name}", std::process::id()));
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

fn render(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .unwrap();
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

/// 복구 시트의 [복구] 뒤 창이 열리기 전(한 틱) 사이에 사용자가 그 시트 창(손대지 않은 새 창)에서 저장을 눌러
/// 「다른 이름으로 저장」 대화상자가 떠 있다. 복구가 끝나 「손대지 않은 시트 창 닫기」를 할 때 흐름이 도는 창은
/// 닫지 않아야 한다. `files::settle_opened`는 같은 이유로 `file_flow`를 본다(S2-T7a 리뷰 1 지적 3). main의
/// 동기 복구에는 이 틈이 없었다.
#[gpui_kit::test]
fn review_recover_복구_창이_열리는_사이_시트_창에_흐름이_돌면_그_창을_닫지_않는다(
    cx: &mut TestAppContext,
) {
    let dir = start(cx, "recover-host-flow");
    let path = dir.join("song.ksq");
    write_sample(&path);
    let auto = cx.read(autosave::autosave_dir);
    plant_dead(&auto, "song", &path);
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
    // 복구 창은 아직 없다. 시트 창(경로 없음)에서 저장 → 다른 이름으로 저장 대화상자.
    run(cx, host, file::Save);
    cx.run_until_parked();
    assert!(cx.did_prompt_for_new_path(), "저장 대화상자가 없다");
    assert!(
        is_open(cx, host),
        "저장 대화상자가 떠 있는 시트 창을 복구가 닫았다"
    );
    // 대화상자에 답하면 닫힌 창의 문서가 파일로 써진다(보이는 창 없이)
    let chosen = dir.join("chosen.ksq");
    let target = chosen.clone();
    cx.simulate_new_path_selection(move |_| Some(target));
    cx.run_until_parked();
    let shown: Vec<Entity<ProjectWindow>> = {
        let open = cx.update(|cx| cx.windows());
        cx.update(|cx| open_project_windows(cx))
            .into_iter()
            .filter(|w| open.contains(&cx.read(|cx| w.read(cx).window_handle())))
            .collect()
    };
    if chosen.exists() {
        let has_window = shown
            .iter()
            .any(|w| cx.read(|cx| w.read(cx).document().read(cx).path() == Some(chosen.as_path())));
        assert!(has_window, "보이는 창 없이 {chosen:?}가 써졌다");
    }
}

/// 같은 경로를 한 번의 열기에 두 번 넣는다(손대지 않은 창에서). 둘째 요청은 첫 요청을 기다려 같은 창을 받고,
/// 창은 하나, 원래 창은 닫힌다.
#[gpui_kit::test]
fn review_open_path_같은_경로_두_요청은_같은_창을_받는다(cx: &mut TestAppContext) {
    let dir = start(cx, "dup");
    let path = dir.join("song.ksq");
    write_sample(&path);
    let a = cx.update(|cx| files::open_path(&path, cx));
    let b = cx.update(|cx| files::open_path(&path, cx));
    cx.run_until_parked();
    let (_, va) = a.now_or_never().unwrap().unwrap();
    let (_, vb) = b.now_or_never().unwrap().unwrap();
    assert_eq!(va, vb);
}

/// 첫 요청의 창 열기가 실패하면 기다리던 둘·셋째 요청이 함께 깨어난다. 둘째가 다시 예약하고, 셋째는 그 예약을
/// 기다려 같은 창을 받는다(창 하나).
#[gpui_kit::test]
fn review_open_path_첫_요청이_실패하면_기다리던_둘이_창_하나를_나눠_받는다(
    cx: &mut TestAppContext,
) {
    let dir = start(cx, "fail-two-waiters");
    let path = dir.join("song.ksq");
    write_sample(&path);
    cx.update(|cx| keyscore_app::fail_next_window_opens(cx, 1));
    let a = cx.update(|cx| files::open_path(&path, cx));
    let b = cx.update(|cx| files::open_path(&path, cx));
    let c = cx.update(|cx| files::open_path(&path, cx));
    cx.run_until_parked();
    assert!(a.now_or_never().unwrap().is_err());
    let (_, vb) = b.now_or_never().unwrap().unwrap();
    let (_, vc) = c.now_or_never().unwrap().unwrap();
    assert_eq!(vb, vc, "같은 파일이 두 창에 열렸다");
}

fn focus_in_bar(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    cx.update_window(handle, |_, window, _| {
        let stack = window.context_stack();
        stack.iter().any(|c| c.contains("SearchBar")) && stack.iter().any(|c| c.contains("Input"))
    })
    .unwrap()
}

/// 검색 막대는 겹 바깥 처리기(`content`) 위에 `deferred`로 겹치고, 누름은 아래 `content`의 처리기에도 간다
/// (그래서 막대 감싸개가 남긴 `field_press`는 그 누름에서 소비되고 남지 않는다). 막대 입력란 안을 가운데·왼쪽으로
/// 눌러도 포커스가 막대에 남는다(`mark_field_press`).
///
/// 오른쪽 누름은 넣지 않았다. 막대가 주 뷰를 가리지 않아(occlude 없음) 아래 주 뷰의 맥락 메뉴가 열려 막대가
/// 닫힌다. main(gpui-kit 0.7)에서도 같아 이 정비의 회귀가 아니다(리뷰 3 지적 2, 범위 밖).
#[gpui_kit::test]
fn review_focus_검색_막대_입력란_안의_가운데_왼쪽_누름은_막대_포커스를_지킨다(
    cx: &mut TestAppContext,
) {
    let mut fails = Vec::new();
    for button in [gpui_kit::MouseButton::Middle, gpui_kit::MouseButton::Left] {
        start(cx, &format!("search-{button:?}"));
        let (handle, view) = cx.open_now(|cx| open_project_window(sample(), cx)).unwrap();
        cx.update_window(handle, |_, window, _| window.activate_window())
            .unwrap();
        cx.run_until_parked();
        render(cx, handle);
        run(cx, handle, search::Open);
        cx.run_until_parked();
        render(cx, handle);
        assert!(focus_in_bar(cx, handle));
        let at = cx
            .update_window(handle, |_, window, _| {
                window.find("search-input").bounds().center()
            })
            .unwrap();
        let mut vcx = gpui_kit::VisualTestContext::from_window(handle, cx);
        vcx.simulate_mouse_down(at, button, gpui_kit::Modifiers::none());
        vcx.simulate_mouse_up(at, button, gpui_kit::Modifiers::none());
        cx.run_until_parked();
        render(cx, handle);
        let open = cx.read(|cx| view.read(cx).search_bar_open());
        if !open || !focus_in_bar(cx, handle) {
            fails.push(format!("{button:?}: 막대 열림 {open}"));
        }
    }
    assert!(fails.is_empty(), "{fails:?}");
}

/// 손대지 않은 창에서 파일 둘을 한 번에 열고 하나만 실패한다(없는 파일). 연 창이 생기고, 원래 창은 닫히며, 실패
/// 시트는 연 창에 하나 뜬다. 창 열기가 비동기라 닫기·시트 판단이 요청이 모두 끝난 뒤로 옮겨진 경로다.
#[gpui_kit::test]
fn review_open_paths_여러_파일_중_하나만_실패하면_연_창에_시트_하나(
    cx: &mut TestAppContext,
) {
    let dir = start(cx, "partial");
    let good = dir.join("good.ksq");
    write_sample(&good);
    let missing = dir.join("missing.ksq");
    let (origin, _) = cx
        .open_now(|cx| open_project_window(Project::new(), cx))
        .unwrap();
    cx.update_window(origin, |_, window, _| window.activate_window())
        .unwrap();
    run(cx, origin, file::Open);
    cx.run_until_parked();
    assert!(cx.did_prompt_for_paths(), "열기 대화상자가 없다");
    let paths = vec![missing.clone(), good.clone()];
    cx.simulate_path_prompt_response(move |_| Some(paths));
    cx.run_until_parked();
    assert!(!is_open(cx, origin), "손대지 않은 원래 창이 남았다");
    let open = cx.update(|cx| cx.windows());
    let shown: Vec<_> = cx
        .update(|cx| open_project_windows(cx))
        .into_iter()
        .filter(|w| open.contains(&cx.read(|cx| w.read(cx).window_handle())))
        .collect();
    assert_eq!(shown.len(), 1, "창 수");
    assert_eq!(
        cx.read(|cx| shown[0]
            .read(cx)
            .document()
            .read(cx)
            .path()
            .map(Path::to_path_buf)),
        Some(good.clone())
    );
    let (_, detail) = cx.pending_prompt().expect("실패 시트가 없다");
    assert!(detail.contains("missing.ksq"), "{detail:?}");
}
