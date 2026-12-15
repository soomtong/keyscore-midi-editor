//! 파일 열기·저장·닫기 흐름(S2-T7a, IO-1, 7.5).
//!
//! 대화상자와 시트는 GPUI 플랫폼 것(macOS 표준 시트)을 쓴다. 흐름은 비동기 작업이고, 시트가 떠 있는
//! 동안에도 문서는 편집할 수 있다. 한 창에는 흐름이 하나만 돈다(`ProjectWindow::file_flow`). 같은 창에
//! 시트를 겹쳐 띄우지 않기 위해서다.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use futures::FutureExt as _;
use futures::channel::oneshot;
use futures::future::Shared;
use gpui_kit::{
    AnyWindowHandle, App, AsyncApp, Context, Entity, Global, PathPromptOptions, PromptButton,
    PromptLevel, Task, Window,
};
use keyscore_core::Project;
use keyscore_core::ksq::{self, Compression, KsqError};

use crate::OpenError;
use crate::actions::file;
use crate::actions::window::Close;
use crate::app_state::AppSettings;
use crate::document::ReadOnly;
use crate::window::{ProjectWindow, project_windows};

/// 최근 파일 목록의 길이.
pub const MAX_RECENT_FILES: usize = 10;

/// 시트 단추. 시험이 이 글자로 답한다.
const SAVE: &str = "저장";
const DONT_SAVE: &str = "저장 안 함";
const CANCEL: &str = "취소";
const SAVE_AS: &str = "다른 이름으로 저장";
const OK: &str = "확인";

/// 파일 작업 오류.
#[derive(Debug, thiserror::Error)]
pub enum FileError {
    /// 읽지 못했다.
    #[error("{0}")]
    Read(KsqError),
    /// 쓰지 못했다.
    #[error("{0}")]
    Write(KsqError),
    /// 파일에 쓸 권한이 없다(결정 2026-10-21-s2-t7-save-policy-and-split 1 A).
    #[error("파일에 쓸 권한이 없다")]
    PermissionDenied,
    /// 새 버전 앱이 만든 원본 위에 다른 이름으로 저장하려 했다(결정 2026-10-12-ksq-newer-version-save A).
    #[error("새 버전 앱이 만든 원본은 덮어쓸 수 없다. 다른 파일을 고른다")]
    NewerFormatOriginal,
    /// 다른 창이 이미 그 파일을 열고 있다.
    #[error("다른 창이 이미 이 파일을 열고 있다: {}", .0.display())]
    AlreadyOpen(PathBuf),
    /// 창을 열지 못했다.
    #[error("{0}")]
    Window(#[from] OpenError),
}

/// 파일 작업 Action을 건다(`init`이 부른다). 저장·다른 이름·닫기는 창의 처리기다(`ProjectWindow`).
pub(crate) fn register(cx: &mut App) {
    cx.set_global(RecentCache(std::cell::RefCell::default()));
    cx.set_global(PendingOpens::default());
    cx.on_action(|_: &file::Open, cx| open_dialog(cx));
    cx.on_action(|action: &file::OpenRecent, cx| open_recent(PathBuf::from(&action.0), cx));
}

/// 프로젝트를 쓴다. `.ksqz`면 gzip, 그 밖은 평문이다. 쓰기는 임시 파일 + rename이라 도중에 죽어도 원본은
/// 옛 내용 그대로다.
///
/// # Errors
///
/// 쓸 권한이 없으면 [`FileError::PermissionDenied`], 그 밖의 실패는 [`FileError::Write`].
pub fn save_project(path: &Path, project: &Project) -> Result<(), FileError> {
    check_writable(path)?;
    let compression = if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("ksqz"))
    {
        Compression::Gzip
    } else {
        Compression::None
    };
    ksq::write_file(path, project, compression).map_err(|e| match e {
        KsqError::Io(io) if io.kind() == io::ErrorKind::PermissionDenied => {
            FileError::PermissionDenied
        }
        e => FileError::Write(e),
    })
}

/// 있는 파일에 쓸 권한이 있는지 본다. 임시 파일 + rename 쓰기는 폴더 권한만 보므로 그대로 두면 0444 파일도
/// 바뀐다(결정 1 A: 거부). 쓰기로 열기만 하고 내용·시각은 건드리지 않는다. 일반 파일만 연다(FIFO를 쓰기로
/// 열면 멈춘다).
pub(crate) fn check_writable(path: &Path) -> Result<(), FileError> {
    match fs::metadata(path) {
        Ok(meta) if meta.is_file() => match fs::OpenOptions::new().write(true).open(path) {
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                Err(FileError::PermissionDenied)
            }
            _ => Ok(()),
        },
        _ => Ok(()),
    }
}

/// 파일 열기 요청. 창은 작업이 끝날 때 생긴다(GPUI 0.3). 놓으면 요청이 취소되므로 결과가 필요 없으면
/// `detach`한다.
pub type OpenPathTask = Task<Result<(AnyWindowHandle, Entity<ProjectWindow>), FileError>>;

/// 파일을 새 창으로 연다. 이미 열린 파일이면 그 창을 앞으로 가져온다. 최근 파일에 넣는다.
///
/// 같은 파일을 여는 요청이 아직 끝나지 않았으면 창을 하나 더 열지 않는다. 그 요청이 끝나기를 기다렸다가 다시
/// 열어, 앞 요청이 연 창을 받는다(앞 요청이 실패했으면 다시 읽어 제 오류를 낸다).
///
/// 작업의 오류는 [`FileError`].
pub fn open_path(path: &Path, cx: &mut App) -> OpenPathTask {
    let path = match path.canonicalize() {
        Ok(path) => path,
        Err(e) => return Task::ready(Err(FileError::Read(KsqError::Io(e)))),
    };
    if let Some(view) = window_with_path(&path, None, cx) {
        let handle = view.read(cx).window_handle();
        let _ = handle.update(cx, |_, window, _| window.activate_window());
        add_recent(&path, cx);
        return Task::ready(Ok((handle, view)));
    }
    if let Some(earlier) = PendingOpens::find(&path, cx) {
        return cx.spawn(async move |cx| {
            let _ = earlier.await;
            cx.update(|cx| open_path(&path, cx)).await
        });
    }
    // 읽기 전에 정체를 잡는다. 읽은 뒤 창이 열리기 전에 파일이 옮겨져도 이 정체로 같은 파일을 알아본다.
    let file_id = FileId::of(&path);
    let (project, warnings) = match ksq::read_file(&path) {
        Ok(read) => read,
        Err(e) => return Task::ready(Err(FileError::Read(e))),
    };
    let read_only = warnings
        .iter()
        .find_map(ksq::Warning::newer_format_version)
        .map(ReadOnly::NewerFormat);
    let opening = crate::open_project_window(project, cx);
    let reservation = reserve_with_id(path.clone(), file_id, cx);
    cx.spawn(async move |cx| {
        let opened = opening.await;
        cx.update(|cx| {
            // 문서에 경로를 붙인 뒤 놓는다. 그 사이 같은 경로 요청이 창을 못 찾고 하나 더 여는 일이 없게.
            let reservation = reservation;
            let (handle, view) = match opened {
                Ok(opened) => opened,
                Err(e) => {
                    reservation.release(cx);
                    return Err(e.into());
                }
            };
            let name = file_name(&path);
            view.update(cx, |w, cx| {
                w.document()
                    .update(cx, |d, _| d.set_file(path.clone(), file_id, read_only));
                for warning in &warnings {
                    w.say(format!("{name}: {warning}"), cx);
                }
            });
            refresh(&view, cx);
            add_recent(&path, cx);
            // 다른 Mac에서 만든 프로젝트면 없는 포트의 대체 매핑을 묻는다(OUT-8)
            reservation.release(cx);
            crate::port_mapping::offer(&view, cx);
            Ok((handle, view))
        })
    })
}

/// 경로로 여는 중인 요청들. 창이 아직 없어 문서 경로로는 찾을 수 없는 동안 같은 파일 두 창 금지(IO-1)를 지키는
/// 데 쓴다.
#[derive(Default)]
struct PendingOpens(std::cell::RefCell<Vec<Pending>>);

impl Global for PendingOpens {}

/// 여는 중인 요청 하나.
struct Pending {
    /// 정규화 경로.
    path: PathBuf,
    /// 예약한 때(읽은 때)의 파일 정체. 그 사이 파일이 옮겨져도 새 이름으로 알아본다.
    file_id: Option<FileId>,
    /// 예약([`Reservation`])이 살아 있는가. 예약이 `release` 없이 drop되면(요청 취소, 창 열기 실패) 죽는다.
    /// `Shared::peek`은 누가 poll하기 전에는 끝남을 모르므로 생존 판정에 쓰지 않는다(maint 리뷰 1 지적 1).
    alive: std::rc::Weak<()>,
    /// 예약이 끝나면 깨어나는 신호(기다리는 요청용).
    done: Shared<oneshot::Receiver<()>>,
}

impl Pending {
    fn is_alive(&self) -> bool {
        self.alive.strong_count() > 0
    }

    fn matches(&self, path: &Path) -> bool {
        same_file(&self.path, path) || self.file_id.is_some_and(|id| FileId::of(path) == Some(id))
    }
}

impl PendingOpens {
    /// `path`와 같은 파일을 여는, 살아 있는 요청의 끝남 신호.
    fn find(path: &Path, cx: &App) -> Option<Shared<oneshot::Receiver<()>>> {
        let pending = cx.try_global::<Self>()?.0.borrow();
        pending
            .iter()
            .find(|p| p.is_alive() && p.matches(path))
            .map(|p| p.done.clone())
    }

    /// 죽은 예약의 항목을 치운다.
    fn prune(cx: &mut App) {
        cx.default_global::<Self>()
            .0
            .borrow_mut()
            .retain(Pending::is_alive);
    }
}

/// 경로 예약. 창이 열려 문서에 경로가 붙기 전까지 그 파일을 「여는 중」으로 둔다. 놓으면(작업이 끝나거나
/// 취소돼 drop) 더는 여는 중이 아니고, 기다리던 요청이 깨어난다.
pub(crate) struct Reservation {
    _alive: std::rc::Rc<()>,
    _sender: oneshot::Sender<()>,
}

impl Reservation {
    /// 예약을 끝내고 등록부에서 지운다.
    pub(crate) fn release(self, cx: &mut App) {
        drop(self);
        PendingOpens::prune(cx);
    }
}

/// `path`를 여는 중으로 예약한다(자동 저장 복구). 정체는 지금 잡는다.
pub(crate) fn reserve(path: PathBuf, cx: &mut App) -> Reservation {
    let file_id = FileId::of(&path);
    reserve_with_id(path, file_id, cx)
}

/// `path`를 `file_id`(읽은 때의 정체)와 함께 여는 중으로 예약한다. 죽은 예약이 남긴 항목은 여기서 치운다.
fn reserve_with_id(path: PathBuf, file_id: Option<FileId>, cx: &mut App) -> Reservation {
    let (sender, receiver) = oneshot::channel::<()>();
    let alive = std::rc::Rc::new(());
    PendingOpens::prune(cx);
    cx.default_global::<PendingOpens>()
        .0
        .borrow_mut()
        .push(Pending {
            path,
            file_id,
            alive: std::rc::Rc::downgrade(&alive),
            done: receiver.shared(),
        });
    Reservation {
        _alive: alive,
        _sender: sender,
    }
}

/// `path`를 여는 중인가(창이 아직 없는 요청).
pub(crate) fn is_opening(path: &Path, cx: &App) -> bool {
    PendingOpens::find(path, cx).is_some()
}

/// 바뀐 창마다 차례로 닫기 시트를 띄운다. 모두 저장하거나 버렸으면 참, 하나라도 취소하면 거짓이다
/// (`app::Quit`이 참일 때만 끝낸다). 답한 창은 바로 닫는다(macOS 「변경 사항 검토」와 같다).
///
/// 시트는 창 단위라 그동안 다른 창을 고치거나 새 창을 열 수 있다. 그래서 시작할 때의 목록이 아니라 매번
/// 지금 바뀐 창을 다시 찾고, 남지 않을 때까지 묻는다(리뷰 1 지적 2).
pub fn confirm_close_all(cx: &mut App) -> Task<bool> {
    cx.spawn(async move |cx| {
        loop {
            let Some(view) = cx.update(|cx| unsaved_windows(cx).into_iter().next()) else {
                return true;
            };
            let (handle, busy) = cx.update(|cx| {
                let w = view.read(cx);
                (w.window_handle(), w.file_flow)
            });
            // 다른 흐름의 시트가 떠 있으면 그 답을 모른다. 끝내지 않는다.
            if busy {
                return false;
            }
            set_busy(&view, true, cx);
            let _ = handle.update(cx, |_, window, _| window.activate_window());
            let close = confirm_close(&view, cx).await;
            set_busy(&view, false, cx);
            if !close {
                return false;
            }
            close_now(&view, cx);
        }
    })
}

/// 열려 있고 저장 안 된 변경이 있는 프로젝트 창.
pub(crate) fn unsaved_windows(cx: &App) -> Vec<Entity<ProjectWindow>> {
    let open = cx.windows();
    project_windows(cx)
        .into_iter()
        .filter(|w| {
            let w = w.read(cx);
            open.contains(&w.window_handle()) && w.document().read(cx).is_dirty()
        })
        .collect()
}

/// 최근 파일(최근이 먼저).
#[must_use]
pub fn recent_files(cx: &App) -> Vec<PathBuf> {
    recent_view(cx, |v| v.entries.iter().map(PathBuf::from).collect())
}

/// 최근 목록의 표시 형태. 같은 파일 판정과 라벨은 파일 시스템을 부르므로, 설정의 목록이 바뀔 때만 다시
/// 계산한다. 메뉴는 키맵을 걸 때마다, 팔레트는 열 때마다 만든다(S2-T7a 리뷰 3 참고: 느린 볼륨).
#[derive(Default)]
struct RecentView {
    /// 계산한 원본(설정의 `recent_files`).
    source: Option<Vec<String>>,
    /// 같은 파일을 하나로 합친 목록(앞의 것을 남긴다).
    entries: Vec<String>,
    labels: Vec<(String, String)>,
    computations: u64,
}

struct RecentCache(std::cell::RefCell<RecentView>);

impl gpui_kit::Global for RecentCache {}

fn recent_view<R>(cx: &App, read: impl FnOnce(&RecentView) -> R) -> R {
    let source = &AppSettings::get(cx).recent_files;
    let fresh;
    let cache = if cx.has_global::<RecentCache>() {
        &cx.global::<RecentCache>().0
    } else {
        // 전역을 만들 수 없는(읽기 전용) 문맥에서 처음 부르면 이번만 계산한다.
        fresh = std::cell::RefCell::new(RecentView::default());
        &fresh
    };
    let mut view = cache.borrow_mut();
    if view.source.as_ref() != Some(source) {
        let entries = merge_same_files(source);
        view.labels = label_entries(&entries);
        view.entries = entries;
        view.source = Some(source.clone());
        view.computations += 1;
    }
    read(&view)
}

/// 같은 파일을 하나로 합친다. 손으로 고친 설정은 같은 파일을 다른 모양으로 가질 수 있다(리뷰 2 지적 4).
fn merge_same_files(source: &[String]) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for entry in source {
        if !kept
            .iter()
            .any(|k| same_file(Path::new(k), Path::new(entry)))
        {
            kept.push(entry.clone());
        }
    }
    kept
}

/// 창을 닫아도 되는가. 참이면 바로 닫아도 된다(재생은 이미 멈췄다). 바뀐 창이면 시트를 띄우고 거짓을
/// 돌려주며, 답에 따라 흐름이 스스로 창을 닫는다. 창 닫기 단추와 `window::Close`가 함께 쓴다.
pub(crate) fn request_close(view: &Entity<ProjectWindow>, cx: &mut App) -> bool {
    let (busy, dirty) = {
        let w = view.read(cx);
        (w.file_flow, w.document().read(cx).is_dirty())
    };
    if busy {
        return false;
    }
    if !dirty {
        view.update(cx, |w, cx| {
            w.stop_playback(cx);
            w.close_autosave(cx);
        });
        return true;
    }
    set_busy_now(view, true, cx);
    let view = view.clone();
    cx.spawn(async move |cx| {
        let close = confirm_close(&view, cx).await;
        set_busy(&view, false, cx);
        if close {
            close_now(&view, cx);
        }
    })
    .detach();
    false
}

impl ProjectWindow {
    pub(crate) fn file_save(&mut self, _: &file::Save, _: &mut Window, cx: &mut Context<Self>) {
        self.run_file_flow(cx, async |view, cx| {
            save(view, cx).await;
        });
    }

    pub(crate) fn file_save_as(
        &mut self,
        _: &file::SaveAs,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run_file_flow(cx, async |view, cx| {
            save_as(view, cx).await;
        });
    }

    /// `:w 이름`(A12): 그 이름을 제안하는 「다른 이름으로 저장」 시트. 확장자가 없으면 `.ksq`를 붙여 제안한다.
    pub(crate) fn file_save_as_named(&mut self, name: String, cx: &mut Context<Self>) {
        self.run_file_flow(cx, async move |view, cx| {
            save_as_named(view, Some(name), cx).await;
        });
    }

    /// `:e 경로`(A12): `~`는 홈으로 풀고, 상대 경로는 문서 폴더(문서에 경로가 없으면 저장 시트와 같은 기본 폴더)
    /// 기준으로 그 파일을 연다(이미 열려 있으면 그 창). 실패는 이 창의 상태줄에 알린다.
    pub(crate) fn open_ex_path(&mut self, path: &str, cx: &mut Context<Self>) {
        let expanded = match path
            .strip_prefix("~/")
            .or_else(|| (path == "~").then_some(""))
        {
            Some(rest) => std::env::var_os("HOME").map_or_else(
                || PathBuf::from(path),
                |home| PathBuf::from(home).join(rest),
            ),
            None => PathBuf::from(path),
        };
        let resolved = if expanded.is_absolute() {
            expanded
        } else {
            let base = self
                .document
                .read(cx)
                .path()
                .and_then(Path::parent)
                .map_or_else(default_directory, Path::to_path_buf);
            base.join(expanded)
        };
        let view = cx.entity();
        // 처리기 안에서는 다른 창을 열지 않는다(디스패치 중). 끝난 뒤에 연다.
        cx.defer(move |cx| {
            let opening = open_path(&resolved, cx);
            cx.spawn(async move |cx| {
                if let Err(e) = opening.await {
                    cx.update(|cx| {
                        view.update(cx, |w, cx| {
                            w.say(format!("{}: {e}", resolved.display()), cx);
                        });
                    });
                }
            })
            .detach();
        });
    }

    pub(crate) fn window_close(&mut self, _: &Close, _: &mut Window, cx: &mut Context<Self>) {
        // 시트가 떠 있으면 그 답을 기다린다.
        if self.file_flow {
            return;
        }
        let view = cx.entity();
        // 처리기 안에서는 이 창을 닫을 수 없다(디스패치 중). 끝난 뒤에 묻고 닫는다.
        cx.defer(move |cx| {
            if request_close(&view, cx) {
                close_now_sync(&view, cx);
            }
        });
    }

    /// 이 창에서 흐름 하나를 돌린다. 이미 돌고 있으면 무시한다(시트를 겹치지 않는다).
    pub(crate) fn run_file_flow(
        &mut self,
        cx: &mut Context<Self>,
        flow: impl AsyncFnOnce(&Entity<ProjectWindow>, &mut AsyncApp) + 'static,
    ) {
        if self.file_flow {
            return;
        }
        self.file_flow = true;
        let view = cx.entity();
        cx.spawn(async move |_, cx| {
            flow(&view, cx).await;
            set_busy(&view, false, cx);
        })
        .detach();
    }

    /// 창 제목·편집됨 표시·문서 경로를 문서에 맞춘다.
    pub(crate) fn refresh_file_state(&self, window: &mut Window, cx: &App) {
        let doc = self.document().read(cx);
        let mut title = doc.display_name();
        if doc.read_only().is_some() {
            title.push_str(" (읽기 전용)");
        }
        if doc.is_recovered() {
            title.push_str(" (복구됨)");
        }
        window.set_window_title(&title);
        window.set_window_edited(doc.is_dirty());
        window.set_document_path(doc.path());
    }
}

// ---------------------------------------------------------------- 흐름

/// 저장. 성공하면 참.
async fn save(view: &Entity<ProjectWindow>, cx: &mut AsyncApp) -> bool {
    let (handle, path, read_only, name) = cx.update(|cx| {
        let w = view.read(cx);
        let d = w.document().read(cx);
        (
            w.window_handle(),
            d.path().map(Path::to_path_buf),
            d.read_only(),
            d.display_name(),
        )
    });
    if let Some(ReadOnly::NewerFormat(version)) = read_only {
        let answer = ask(
            handle,
            PromptLevel::Warning,
            &format!("“{name}”은 새 버전 앱이 만든 파일이라 덮어쓸 수 없다"),
            Some(&format!(
                "파일 형식 버전 {version}은 이 앱이 아는 버전({})보다 새롭다. 다른 이름으로 저장하면 원본은 그대로 남는다.",
                ksq::FORMAT_VERSION
            )),
            &[PromptButton::ok(SAVE_AS), PromptButton::cancel(CANCEL)],
            cx,
        )
        .await;
        return answer == Some(0) && save_as(view, cx).await;
    }
    let Some(path) = path else {
        return save_as(view, cx).await;
    };
    match write(view, &path, cx) {
        Ok(()) => true,
        Err(FileError::PermissionDenied) => {
            let answer = ask(
                handle,
                PromptLevel::Warning,
                &format!("“{name}”에 쓸 권한이 없다"),
                Some("읽기 전용 파일이다. 다른 이름으로 저장하면 원본은 그대로 남는다."),
                &[PromptButton::ok(SAVE_AS), PromptButton::cancel(CANCEL)],
                cx,
            )
            .await;
            answer == Some(0) && save_as(view, cx).await
        }
        Err(e) => {
            report_save_error(handle, &name, &e, cx).await;
            false
        }
    }
}

/// 다른 이름으로 저장. 성공하면 참.
async fn save_as(view: &Entity<ProjectWindow>, cx: &mut AsyncApp) -> bool {
    save_as_named(view, None, cx).await
}

/// 다른 이름으로 저장. `name`이 있으면 그 이름을 제안한다(`:w 이름`). 성공하면 참.
async fn save_as_named(
    view: &Entity<ProjectWindow>,
    name: Option<String>,
    cx: &mut AsyncApp,
) -> bool {
    let (handle, current, read_only) = cx.update(|cx| {
        let w = view.read(cx);
        let d = w.document().read(cx);
        (
            w.window_handle(),
            d.path().map(Path::to_path_buf),
            d.read_only(),
        )
    });
    let directory = current
        .as_deref()
        .and_then(Path::parent)
        .map_or_else(default_directory, Path::to_path_buf);
    let suggested = match (name, current.as_deref()) {
        (Some(name), _) => {
            if Path::new(&name).extension().is_some() {
                name
            } else {
                format!("{name}.ksq")
            }
        }
        (None, Some(path)) => file_name(path),
        (None, None) => format!(
            "{}.ksq",
            cx.update(|cx| view.read(cx).document().read(cx).suggested_stem())
        ),
    };
    let chosen = cx.update(|cx| cx.prompt_for_new_path(&directory, Some(&suggested)));
    let Ok(Ok(Some(path))) = chosen.await else {
        return false;
    };
    let name = file_name(&path);
    // 상위 버전 원본은 다른 이름으로 저장해도 덮어쓰지 않는다(리뷰 1 지적 1). 링크·하드 링크로 가리켜도 같다.
    if read_only.is_some()
        && cx.update(|cx| is_document_file(view.read(cx).document().read(cx), &path))
    {
        report_save_error(handle, &name, &FileError::NewerFormatOriginal, cx).await;
        return false;
    }
    if cx.update(|cx| window_with_path(&path, Some(view), cx).is_some() || is_opening(&path, cx)) {
        let target = normalize_new(&path);
        report_save_error(handle, &name, &FileError::AlreadyOpen(target), cx).await;
        return false;
    }
    match write(view, &path, cx) {
        Ok(()) => {
            let saved = cx.update(|cx| {
                view.read(cx)
                    .document()
                    .read(cx)
                    .path()
                    .map(Path::to_path_buf)
            });
            if let Some(saved) = saved {
                cx.update(|cx| add_recent(&saved, cx));
            }
            true
        }
        Err(e) => {
            report_save_error(handle, &name, &e, cx).await;
            false
        }
    }
}

/// 닫아도 되는가: 바뀌지 않았거나, [저장]해서 성공했거나, [저장 안 함]이면 참.
async fn confirm_close(view: &Entity<ProjectWindow>, cx: &mut AsyncApp) -> bool {
    let (handle, dirty, name) = cx.update(|cx| {
        let w = view.read(cx);
        let d = w.document().read(cx);
        (w.window_handle(), d.is_dirty(), d.display_name())
    });
    if !dirty {
        return true;
    }
    let answer = ask(
        handle,
        PromptLevel::Warning,
        &format!("“{name}”의 변경 사항을 저장하겠는가?"),
        Some("저장하지 않으면 변경 사항을 잃는다."),
        &[
            PromptButton::ok(SAVE),
            PromptButton::cancel(CANCEL),
            PromptButton::new(DONT_SAVE),
        ],
        cx,
    )
    .await;
    match answer {
        Some(0) => save(view, cx).await,
        Some(2) => true,
        _ => false,
    }
}

/// 문서를 `path`에 쓰고 저장한 것으로 표시한다.
fn write(view: &Entity<ProjectWindow>, path: &Path, cx: &mut AsyncApp) -> Result<(), FileError> {
    cx.update(|cx| {
        save_project(path, view.read(cx).document().read(cx).project())?;
        // 쓴 뒤의 실제 파일(링크면 대상)로 정규화한다. 실패하면 고른 경로 그대로다.
        let saved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let document = view.read(cx).document().clone();
        document.update(cx, |d, _| d.mark_saved(saved));
        // 저장은 내용을 바꾸지 않아 문서 관찰자를 깨우지 않는다. 자동 저장본은 여기서 지운다(S2-T7b).
        view.update(cx, ProjectWindow::autosave_document_changed);
        refresh(view, cx);
        Ok(())
    })
}

async fn report_save_error(
    handle: AnyWindowHandle,
    name: &str,
    error: &FileError,
    cx: &mut AsyncApp,
) {
    ask(
        handle,
        PromptLevel::Critical,
        &format!("“{name}”을 저장하지 못했다"),
        Some(&error.to_string()),
        &[PromptButton::ok(OK)],
        cx,
    )
    .await;
}

/// 시트를 띄우고 누른 단추의 번호를 기다린다. 창이 없어졌으면 `None`.
pub(crate) async fn ask(
    handle: AnyWindowHandle,
    level: PromptLevel,
    message: &str,
    detail: Option<&str>,
    answers: &[PromptButton],
    cx: &mut AsyncApp,
) -> Option<usize> {
    let answer = handle
        .update(cx, |_, window, cx| {
            window.prompt(level, message, detail, answers, cx)
        })
        .ok()?;
    answer.await.ok()
}

// ---------------------------------------------------------------- 열기

fn open_dialog(cx: &mut App) {
    let origin = active_project_window(cx);
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: true,
        prompt: Some("열기".into()),
    });
    cx.spawn(async move |cx| {
        let Ok(Ok(Some(paths))) = chosen.await else {
            return;
        };
        cx.update(|cx| open_paths(&paths, origin.as_ref(), false, cx));
    })
    .detach();
}

fn open_recent(path: PathBuf, cx: &mut App) {
    let origin = active_project_window(cx);
    open_paths(&[path], origin.as_ref(), true, cx);
}

/// 파일들을 연다. 실패는 시트 하나로 모아 알린다. 하나라도 열었고 `origin`이 손대지 않은 새 창이면 그
/// 창을 닫는다(macOS 문서 앱 관례). 그 창에 저장 흐름이 돌고 있으면(대화상자가 떠 있다) 닫지 않는다. 닫으면
/// 대화상자의 답이 보이지 않는 문서를 쓴다(리뷰 1 지적 3). `forget_failed`면 열지 못한 파일을 최근 목록에서 뺀다.
///
/// 창은 비동기로 열린다(GPUI 0.3). 요청은 모두 지금 내고, 닫기·시트 판단은 요청이 모두 끝난 뒤 그때의 창
/// 상태로 한다.
fn open_paths(
    paths: &[PathBuf],
    origin: Option<&Entity<ProjectWindow>>,
    forget_failed: bool,
    cx: &mut App,
) {
    let requests: Vec<(PathBuf, OpenPathTask)> = paths
        .iter()
        .map(|path| (path.clone(), open_path(path, cx)))
        .collect();
    let origin = origin.cloned();
    let message = if paths.len() == 1 {
        format!("“{}”을 열지 못했다", file_name(&paths[0]))
    } else {
        "파일을 열지 못했다".to_owned()
    };
    cx.spawn(async move |cx| {
        let mut opened = None;
        let mut failures = Vec::new();
        for (path, request) in requests {
            match request.await {
                Ok((handle, _)) => opened = opened.or(Some(handle)),
                Err(e) => {
                    if forget_failed {
                        cx.update(|cx| remove_recent(&path, cx));
                    }
                    failures.push(format!("{}: {e}", path.display()));
                }
            }
        }
        let host = cx.update(|cx| settle_opened(origin.as_ref(), opened, failures.is_empty(), cx));
        let host = match host {
            Settled::Done => return,
            Settled::Host(host) => Some(host),
            Settled::NeedWindow(request) => request.await.ok().map(|(_, v)| v),
        };
        let Some(host) = host else {
            eprintln!("KeyScore: 파일을 열지 못했다: {}", failures.join("; "));
            return;
        };
        let detail = failures.join("\n");
        set_busy(&host, true, cx);
        let handle = cx.update(|cx| host.read(cx).window_handle());
        ask(
            handle,
            PromptLevel::Critical,
            &message,
            Some(&detail),
            &[PromptButton::ok(OK)],
            cx,
        )
        .await;
        set_busy(&host, false, cx);
    })
    .detach();
}

/// 여러 파일 열기가 끝난 뒤 할 일.
enum Settled {
    /// 실패가 없다.
    Done,
    /// 실패 시트를 띄울 창.
    Host(Entity<ProjectWindow>),
    /// 시트를 띄울 창이 없어 새 창을 여는 중이다.
    NeedWindow(crate::OpenWindowTask),
}

/// 손대지 않은 `origin`을 닫고, 실패가 있으면 시트를 띄울 창을 고른다: 연 창, 명령을 낸 창, 그 밖의 창 가운데
/// 흐름이 돌지 않는 첫 창. 없으면 새 창. 흐름이 도는 창에는 이미 시트가 떠 있을 수 있어 겹치지 않게 피하고,
/// 띄우는 동안 그 창의 흐름으로 표시한다(리뷰 2 지적 3).
fn settle_opened(
    origin: Option<&Entity<ProjectWindow>>,
    opened: Option<AnyWindowHandle>,
    no_failures: bool,
    cx: &mut App,
) -> Settled {
    let open = cx.windows();
    let origin_handle = origin.map(|o| o.read(cx).window_handle());
    if let (Some(origin), Some(handle)) = (origin, opened)
        && origin_handle != Some(handle)
        && origin_handle.is_some_and(|h| open.contains(&h))
        && !origin.read(cx).file_flow
        && origin.read(cx).document().read(cx).is_pristine()
    {
        close_now_sync(origin, cx);
    }
    if no_failures {
        return Settled::Done;
    }
    let views = project_windows(cx);
    let open = cx.windows();
    let free = |handle: AnyWindowHandle, cx: &App| {
        views
            .iter()
            .find(|v| v.read(cx).window_handle() == handle)
            .filter(|v| open.contains(&handle) && !v.read(cx).file_flow)
            .cloned()
    };
    let host = opened
        .and_then(|h| free(h, cx))
        .or_else(|| origin_handle.and_then(|h| free(h, cx)))
        .or_else(|| {
            views
                .iter()
                .find_map(|v| free(v.read(cx).window_handle(), cx))
        });
    match host {
        Some(host) => Settled::Host(host),
        None => Settled::NeedWindow(crate::open_project_window(Project::new(), cx)),
    }
}

// ---------------------------------------------------------------- 최근 파일

fn add_recent(path: &Path, cx: &mut App) {
    let entry = path.display().to_string();
    let before = AppSettings::get(cx).recent_files.clone();
    AppSettings::update(cx, |s| {
        // 손으로 고친 설정은 정규화하지 않은 경로를 가질 수 있다. 같은 파일이면 모양이 달라도 뺀다(리뷰 1 지적 4).
        s.recent_files.retain(|p| !same_file(Path::new(p), path));
        s.recent_files.insert(0, entry);
        s.recent_files.truncate(MAX_RECENT_FILES);
    });
    cx.add_recent_document(path);
    if AppSettings::get(cx).recent_files != before {
        crate::set_menus(cx);
    }
}

/// 최근 목록에서 뺀다. 목록은 정규화한 경로라, 다른 모양(상대 경로, 링크)으로 가리켜도 같은 파일이면 뺀다.
fn remove_recent(path: &Path, cx: &mut App) {
    // 표시와 같은 판정이다. 하드 링크 쌍은 함께 빠진다(리뷰 3 제안 3).
    let same = |p: &String| same_file(Path::new(p), path);
    if !AppSettings::get(cx).recent_files.iter().any(same) {
        return;
    }
    AppSettings::update(cx, |s| s.recent_files.retain(|p| !same(p)));
    crate::set_menus(cx);
}

/// 최근 파일 메뉴·팔레트의 이름: 파일 이름. 같은 이름이 여럿이면 서로 구별될 때까지 위 폴더를 붙인다
/// (「song.ksq — x/proj」, 리뷰 1 지적 5).
pub(crate) fn recent_labels(cx: &App) -> Vec<(String, String)> {
    recent_view(cx, |v| v.labels.clone())
}

fn label_entries(recent: &[String]) -> Vec<(String, String)> {
    let names: Vec<String> = recent.iter().map(|p| file_name(Path::new(p))).collect();
    recent
        .iter()
        .zip(&names)
        .map(|(path, name)| {
            let others: Vec<&String> = recent
                .iter()
                .zip(&names)
                .filter(|(p, n)| *n == name && *p != path)
                .map(|(p, _)| p)
                .collect();
            let label = if others.is_empty() {
                name.clone()
            } else {
                format!("{name} — {}", distinct_folder(path, &others))
            };
            (label, path.clone())
        })
        .collect()
}

/// `path`의 부모 폴더 꼬리를 `others`의 것과 다를 때까지 늘린다. 끝까지 같으면 부모 경로 전체다.
fn distinct_folder(path: &str, others: &[&String]) -> String {
    let folders = |p: &str| -> Vec<String> {
        Path::new(p).parent().map_or_default(|d| {
            d.components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect()
        })
    };
    let tail = |parts: &[String], k: usize| parts[parts.len().saturating_sub(k)..].join("/");
    let mine = folders(path);
    let theirs: Vec<Vec<String>> = others.iter().map(|p| folders(p)).collect();
    for k in 1..=mine.len() {
        let candidate = tail(&mine, k);
        if theirs.iter().all(|t| tail(t, k) != candidate) {
            return candidate;
        }
    }
    Path::new(path)
        .parent()
        .map_or_else(String::new, |d| d.display().to_string())
}

// ---------------------------------------------------------------- 도움 함수

pub(crate) fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// 아직 없을 수 있는 경로의 정규형: 있으면 정규화, 없으면 부모를 정규화하고 이름을 붙인다.
fn normalize_new(path: &Path) -> PathBuf {
    if let Ok(p) = path.canonicalize() {
        return p;
    }
    match (path.parent().map(Path::canonicalize), path.file_name()) {
        (Some(Ok(parent)), Some(name)) => parent.join(name),
        _ => path.to_path_buf(),
    }
}

pub(crate) fn default_directory() -> PathBuf {
    let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from);
    let documents = home.join("Documents");
    if documents.is_dir() { documents } else { home }
}

/// 파일을 원자적으로 쓴다(내보내기). 있는 파일에 쓸 권한이 없으면 거부하고(결정 1 A), 같은 폴더의 임시 파일에
/// 쓰고 fsync한 뒤 이름을 바꾼다. 원래 파일의 권한을 지킨다.
///
/// # Errors
///
/// [`FileError::PermissionDenied`] 또는 [`FileError::Write`].
pub(crate) fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<(), FileError> {
    use std::io::Write as _;
    check_writable(path)?;
    let dir = match path.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let temp = dir.join(format!(".{}.tmp-{}", file_name(path), std::process::id()));
    let result = (|| {
        let mut file = fs::File::create(&temp)?;
        if let Ok(meta) = fs::metadata(path) {
            file.set_permissions(meta.permissions())?;
        }
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map_err(|e| {
        if e.kind() == io::ErrorKind::PermissionDenied {
            FileError::PermissionDenied
        } else {
            FileError::Write(KsqError::Io(e))
        }
    })
}

/// 어느 창이 `path`의 파일을 열고 있는가(복구가 같은 파일 두 창을 피한다).
pub(crate) fn is_open_anywhere(path: &Path, cx: &App) -> bool {
    window_with_path(path, None, cx).is_some() || is_opening(path, cx)
}

/// `path`를 연 창(`except`는 뺀다).
fn window_with_path(
    path: &Path,
    except: Option<&Entity<ProjectWindow>>,
    cx: &App,
) -> Option<Entity<ProjectWindow>> {
    project_windows(cx)
        .into_iter()
        .filter(|w| except.is_none_or(|e| e != w))
        .find(|w| is_document_file(w.read(cx).document().read(cx), path))
}

/// 같은 파일인가: 정규형 경로가 같거나(링크·`..`·대소문자 등은 `canonicalize`가 푼다), 둘 다 있고 같은
/// 장치의 같은 inode다(하드 링크, 리뷰 1 지적 6).
pub(crate) fn same_file(a: &Path, b: &Path) -> bool {
    if a == b || normalize_new(a) == normalize_new(b) {
        return true;
    }
    matches!((FileId::of(a), FileId::of(b)), (Some(x), Some(y)) if x == y)
}

/// 문서의 파일이 `path`와 같은가: 경로로, 또는 열거나 저장한 때의 정체로(바깥에서 옮기거나 이름을 바꾼 경우,
/// 리뷰 2 지적 1·2).
///
/// 기억한 정체는 문서 경로의 파일이 없어졌을 때만 쓴다. 경로에 다른 파일이 있으면(바깥에서 다시 썼거나
/// `.bak`으로 옮기고 새로 썼다) 기억한 정체는 낡았다. 그 inode는 옛 파일이거나, FAT처럼 번호를 다시 쓰는
/// 파일 시스템에서는 전혀 다른 파일일 수 있다(S2-T7a 리뷰 3 제안 1·2).
fn is_document_file(doc: &crate::document::ProjectDocument, path: &Path) -> bool {
    let Some(own) = doc.path() else {
        return false;
    };
    if same_file(own, path) {
        return true;
    }
    doc.file_id()
        .is_some_and(|id| FileId::of(own).is_none() && FileId::of(path) == Some(id))
}

/// 파일 정체: 장치와 inode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FileId {
    dev: u64,
    ino: u64,
}

impl FileId {
    /// 있는 파일의 정체. 없거나 읽을 수 없으면 `None`.
    pub(crate) fn of(path: &Path) -> Option<FileId> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt as _;
            fs::metadata(path).ok().map(|m| FileId {
                dev: m.dev(),
                ino: m.ino(),
            })
        }
        #[cfg(not(unix))]
        {
            let _ = path;
            None
        }
    }
}

pub(crate) fn active_project_window(cx: &App) -> Option<Entity<ProjectWindow>> {
    let active = cx.active_window()?;
    project_windows(cx)
        .into_iter()
        .find(|w| w.read(cx).window_handle() == active)
}

pub(crate) fn refresh(view: &Entity<ProjectWindow>, cx: &mut App) {
    let handle = view.read(cx).window_handle();
    let _ = handle.update(cx, |_, window, cx| {
        view.read(cx).refresh_file_state(window, cx);
    });
}

fn set_busy(view: &Entity<ProjectWindow>, busy: bool, cx: &mut AsyncApp) {
    cx.update(|cx| set_busy_now(view, busy, cx));
}

pub(crate) fn set_busy_now(view: &Entity<ProjectWindow>, busy: bool, cx: &mut App) {
    view.update(cx, |w, _| w.file_flow = busy);
}

/// 재생을 멈추고 창을 닫는다(확인은 끝났다).
fn close_now(view: &Entity<ProjectWindow>, cx: &mut AsyncApp) {
    cx.update(|cx| close_now_sync(view, cx));
}

pub(crate) fn close_now_sync(view: &Entity<ProjectWindow>, cx: &mut App) {
    // 닫는 창의 저장본은 지운다(저장했거나 버리기로 했다).
    view.update(cx, |w, cx| {
        w.stop_playback(cx);
        w.close_autosave(cx);
    });
    let handle = view.read(cx).window_handle();
    let _ = handle.update(cx, |_, window, _| window.remove_window());
}

/// 최근 목록 라벨을 계산한 횟수(시험이 메뉴 생성의 캐시를 본다).
#[doc(hidden)]
#[must_use]
pub fn recent_label_computations(cx: &App) -> u64 {
    recent_view(cx, |v| v.computations)
}
