//! KeyScore macOS 앱. GPUI(gpui-kit) UI, 키맵, 모드 FSM, 온보딩, 설정.
//!
//! 바이너리(`main.rs`)는 [`run`]만 부른다. 테스트는 이 라이브러리의 [`init`]과
//! [`open_project_window`]로 창을 연다.

pub mod actions;
pub mod app_state;
pub mod arrangement;
mod arrangement_edit;
mod arrangement_mouse;
mod arrangement_vim;
mod arrangement_window;
pub mod autosave;
pub mod clipboard;
pub mod command_palette;
pub mod commands;
pub mod dispatch;
pub mod document;
pub mod engine;
mod fields;
pub mod files;
pub mod gm;
pub mod import_export;
mod inspector;
pub mod keyboard_view;
mod keyboard_view_window;
pub mod keymap;
pub mod mode;
mod note_edit;
pub mod note_info;
mod note_ops;
mod overlay;
pub mod palette;
pub mod pianoroll;
mod pianoroll_mouse;
mod pianoroll_window;
pub mod port_mapping;
pub mod ports;
mod preview;
pub mod quantize_sheet;
pub mod search;
mod search_bar;
mod selection;
pub mod settings;
mod settings_ports;
mod settings_tabs;
pub mod settings_window;
pub mod step;
mod step_input;
pub mod theme;
mod track_list;
pub mod tracks;
mod transport;
mod transport_bar;
pub mod transport_drag;
mod vim;
pub mod window;

use std::path::PathBuf;

use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Entity, Focusable as _, Task, TitlebarOptions,
    WindowOptions,
};
use keyscore_core::Project;

use crate::actions::args::ThemeKind;
use crate::actions::view::SetTheme;
use crate::actions::{app::Quit, file::New, window::Close};
use crate::app_state::AppSettings;
use crate::document::ProjectDocument;
use crate::settings::ThemeChoice;
use crate::window::ProjectWindow;

/// 앱을 초기화한다. 창을 열기 전에 한 번 부른다. `settings_path`는 설정 파일 위치다(테스트가 주입).
pub fn init(cx: &mut App, settings_path: PathBuf) {
    gpui_kit::init(cx);
    // 사용자 키맵은 설정 파일 옆에 둔다(KM-6: ~/Library/Application Support/KeyScore/keymap.json).
    let keymap_path = settings_path.with_file_name("keymap.json");
    AppSettings::install(settings_path, cx);
    autosave::init(cx);
    theme::apply(AppSettings::get(cx).theme, cx);
    cx.on_action(|_: &New, cx| {
        open_new_project_window(cx).detach();
    });
    // 프로젝트 창은 자기 처리기(`ProjectWindow::window_close`)가 저장 확인을 거쳐 닫는다. 이것은 그 밖의 창
    // (설정 창)이다.
    cx.on_action(|_: &Close, cx| {
        // 키로 부르면 그 창의 디스패치 안이라 지금은 그 창을 갱신할 수 없다. 디스패치가 끝난 뒤 닫는다
        // (S2-T6a 리뷰 1 지적 9).
        if let Some(window) = cx.active_window() {
            cx.defer(move |cx| {
                let _ = window.update(cx, |_, window, _| window.remove_window());
            });
        }
    });
    // 끝내기 전에 바뀐 창마다 닫기 시트로 묻는다(7.5). 하나라도 취소하면 끝내지 않는다.
    cx.on_action(|_: &Quit, cx| {
        let confirmed = files::confirm_close_all(cx);
        cx.spawn(async move |cx| {
            if confirmed.await {
                cx.update(|cx| {
                    // 확인이 끝난 뒤 이 갱신 전에 고친 창이 있으면 다시 묻는다(리뷰 1 지적 2).
                    if !files::unsaved_windows(cx).is_empty() {
                        cx.dispatch_action(&Quit);
                        return;
                    }
                    AppSettings::flush(cx);
                    cx.quit();
                });
            }
        })
        .detach();
    });
    // Quit Action을 거치지 않는 종료(Dock 메뉴, 로그아웃)에서도 디바운스 중인 설정을 저장한다(리뷰 1 제안 9).
    cx.on_app_quit(|cx| {
        AppSettings::flush(cx);
        async {}
    })
    .detach();
    settings_window::register(cx);
    files::register(cx);
    settings_ports::register(cx);
    cx.on_action(|action: &SetTheme, cx| {
        let choice = match action.0 {
            ThemeKind::System => ThemeChoice::System,
            ThemeKind::Light => ThemeChoice::Light,
            ThemeKind::Dark => ThemeChoice::Dark,
        };
        theme::choose(choice, cx);
    });
    // 키맵을 건 뒤에 메뉴를 건다(메뉴는 걸 때의 단축키를 구워 둔다). 다시 걸 때마다 메뉴도 다시 건다.
    let km = AppSettings::get(cx).keymap;
    keymap::install(
        cx,
        keymap_path,
        keymap::KeymapOptions {
            preset: km.preset,
            swap_alt_cmd: km.swap_alt_cmd,
        },
        set_menus,
    );
}

/// 키맵을 걸 때마다: 앱 메뉴(S2-T4)와 상태줄.
pub(crate) fn set_menus(cx: &mut App) {
    // 명령 표가 메뉴의 유일한 원천이다(KM-13). 키 등가물은 GPUI가 메뉴를 걸 때 현재 키맵에서 굽는다.
    let menus = commands::menus(cx);
    cx.set_menus(menus);
    // 상태줄의 키맵 오류(KM-6)는 다시 걸 때마다 바뀐다. 열린 창을 다시 그린다.
    cx.refresh_windows();
}

/// 창을 열지 못한 이유.
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    /// 프로젝트를 문서로 만들 수 없다(히스토리 상한 등).
    #[error("{0}")]
    Model(#[from] keyscore_core::ModelError),
    /// 플랫폼이 창을 만들지 못했다.
    #[error("창을 열 수 없다: {0}")]
    Window(String),
}

/// 프로젝트 창의 최소 크기(논리 픽셀). 펴진 세 패널의 기본 크기(트랙 목록 220, 인스펙터 260, 아래 160)와
/// 메인 영역, 트랜스포트 줄·상태줄이 들어가고, 상태줄 위에 뜨는 모드 메뉴가 모드 표시를 덮지 않는 크기다.
pub const PROJECT_WINDOW_MIN_SIZE: gpui_kit::Size<gpui_kit::Pixels> = gpui_kit::Size {
    width: gpui_kit::px(720.0),
    height: gpui_kit::px(480.0),
};

/// 설정 창의 최소 크기(구역 목록 + 선택 상자 한 줄이 들어간다).
pub const SETTINGS_WINDOW_MIN_SIZE: gpui_kit::Size<gpui_kit::Pixels> = gpui_kit::Size {
    width: gpui_kit::px(560.0),
    height: gpui_kit::px(400.0),
};

/// 프로젝트 창의 창 옵션.
#[must_use]
pub fn project_window_options(_: &App) -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("KeyScore".into()),
            ..Default::default()
        }),
        window_min_size: Some(PROJECT_WINDOW_MIN_SIZE),
        ..Default::default()
    }
}

/// 시험이 실패시킬 남은 창 열기 수([`fail_next_window_opens`]).
#[derive(Default)]
struct FailWindowOpens(usize);

impl gpui_kit::Global for FailWindowOpens {}

impl FailWindowOpens {
    fn take(cx: &mut App) -> bool {
        let left = cx.default_global::<Self>();
        if left.0 == 0 {
            return false;
        }
        left.0 -= 1;
        true
    }
}

/// 시험용: 다음 `count`번의 프로젝트 창 열기를 실패시킨다. 시험 플랫폼은 창 열기가 실패하지 않으므로, 실패
/// 뒤 정리(자동 저장 복구의 잠금·경로 예약)를 시험이 볼 수 있게 한다.
#[doc(hidden)]
pub fn fail_next_window_opens(cx: &mut App, count: usize) {
    cx.default_global::<FailWindowOpens>().0 = count;
}

/// 창 열기 요청. GPUI 0.3은 창을 다음 틱에 연다(`App::open_window`가 `Task`를 돌려준다). 놓아도(drop) 취소가
/// 보장되지 않으므로(시험 플랫폼에서는 창이 열렸다) 결과가 필요 없으면 `detach`한다.
pub type OpenWindowTask = Task<Result<(AnyWindowHandle, Entity<ProjectWindow>), OpenError>>;

/// 「제목 없음」 새 창을 새 프로젝트 기본값(REQ 2, [`Project::starter`])으로 연다. `Cmd+N`, 앱 시작의 첫 창,
/// 시트를 띄우려고 여는 빈 창이 쓴다(결정 `2026-12-16-s4-t5-new-project-and-clipboard.md` 2절 3).
pub fn open_new_project_window(cx: &mut App) -> OpenWindowTask {
    open_project_window(Project::starter(), cx)
}

/// 프로젝트 하나로 새 창을 연다. 창은 돌려준 작업이 끝날 때 생긴다.
///
/// 작업의 오류는 [`OpenError`].
pub fn open_project_window(project: Project, cx: &mut App) -> OpenWindowTask {
    open_project_window_with_history_limit(project, document::HISTORY_LIMIT_BYTES, cx)
}

/// undo 히스토리 상한을 정해 창을 연다(시험이 작은 상한으로 상한 알림을 본다). 앱은 [`open_project_window`]를 쓴다.
///
/// 작업의 오류는 [`OpenError`]. 문서를 만들 수 없으면 창을 요청하지 않고 바로 실패한다.
pub fn open_project_window_with_history_limit(
    project: Project,
    limit_bytes: usize,
    cx: &mut App,
) -> OpenWindowTask {
    if FailWindowOpens::take(cx) {
        return Task::ready(Err(OpenError::Window("시험이 실패시켰다".to_owned())));
    }
    let document = match ProjectDocument::with_limit(project, limit_bytes) {
        Ok(document) => document,
        Err(e) => return Task::ready(Err(e.into())),
    };
    let options = project_window_options(cx);
    let opening = gpui_kit::open_window(options, cx, move |window, cx| {
        let document = cx.new(|_| document);
        cx.new(|cx| {
            let view = ProjectWindow::new(document, window, cx);
            window.focus(&view.focus_handle(cx), cx);
            view
        })
    });
    cx.spawn(async move |_| opening.await.map_err(|e| OpenError::Window(e.to_string())))
}

/// 앱을 실행한다(바이너리 진입점).
pub fn run() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            init(cx, settings::Settings::default_path());
            // 창보다 먼저, 앱의 첫 CoreMIDI 호출로 엔진을 연다(S1-T2). 실패해도 앱은 뜨고, 재생 Action이
            // 창에 「MIDI 엔진이 없다」를 남긴다.
            // 기본 포트 이름은 설정 > MIDI 출력에서 바꾼 이름(OUT-2)이 있으면 그것이다.
            let options = engine::EngineOptions {
                port_name: AppSettings::get(cx).midi_output.main_or_default(),
                ..engine::EngineOptions::default()
            };
            if let Err(e) = engine::install(cx, &options) {
                eprintln!("KeyScore: MIDI 엔진을 열지 못했다: {e}");
            }
            // 포트 소멸·복귀 감시(OUT-3). 엔진이 없으면 아무 일도 하지 않는다.
            ports::start_monitor(cx);
            let first = open_new_project_window(cx);
            cx.activate(true);
            // 끝난 세션의 자동 저장본이 있으면 첫 창에서 복구를 묻는다(IO-5, 8.4). 창은 다음 틱에 생기므로 그
            // 창이 열린 뒤 묻는다. 그래야 시트가 첫 창에 뜨고 빈 창을 하나 더 열지 않는다.
            cx.spawn(async move |cx| {
                let _ = first.await;
                cx.update(autosave::offer_recovery);
            })
            .detach();
        });
}
