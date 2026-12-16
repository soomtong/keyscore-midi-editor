//! 노트·클립 클립보드(S3-T3a·S4-T2c·S4-T5b, REQ 7.5 「클립보드 규칙」, KM-15).
//!
//! 배치 뷰의 클립 복사도 같은 방식으로 시스템 클립보드에 쓴다. 앱이 마지막으로 쓴 `changeCount` 하나를 두 클립보드가
//! 함께 견주고, 우리가 쓴 그대로면 뷰마다 자기 클립보드(배치 뷰 = 클립, 피아노롤 = 노트)를 쓴다(결정
//! `2026-12-16-s4-t5-new-project-and-clipboard.md` 4절).
//!
//! 복사한 노트는 앱 전역 내부 클립보드에 구조 그대로 두고, 시스템 클립보드에는 같은 내용을 SMF Type 0 바이트와
//! 계이름 텍스트로 함께 올린다. 붙여넣기는 시스템 클립보드의 `changeCount`가 우리가 쓴 값 그대로면 내부 구조를,
//! 다르면(다른 앱이 바꿈) 시스템 클립보드의 SMF, 없으면 텍스트를 읽는다.
//!
//! GPUI 클립보드는 문자열·이미지만 쓸 수 있어 `NSPasteboard`를 직접 쓴다. 쓴 문자열은 GPUI의
//! `read_from_clipboard`에도 그대로 보인다.

use gpui_kit::{App, Global};
use keyscore_core::{Clip, ModelError, Note, Project, Tick, Track, TrackColor};
use keyscore_midi::{SmfFile, SmfFormat, smf_export, smf_import};
use keyscore_text::Mode;
use keyscore_text::project::{Loss, project_to_text, text_to_project};
use objc2::rc::Retained;
use objc2_app_kit::NSPasteboard;
use objc2_foundation::{NSData, NSString};

/// 계이름 텍스트를 담는 형식(UTI). `NSPasteboardTypeString`과 같은 값이다(정적 상수는 `unsafe`로만 읽혀 문자열을
/// 쓴다).
pub const TEXT_TYPE: &str = "public.utf8-plain-text";
/// SMF 바이트를 담는 형식(UTI, `kUTTypeMIDIAudio`).
pub const MIDI_TYPE: &str = "public.midi-audio";

/// 클립보드 내용: 노트 값(길이·음높이·벨로시티·피치 오프셋·가사·모르는 키)은 그대로, 시작만 가장 이른 노트 기준.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipNotes {
    /// 시작 순으로 정렬, 비지 않음.
    notes: Vec<Note>,
    /// 가장 늦은 끝(첫 노트 시작 기준).
    span: u64,
}

impl ClipNotes {
    /// 시작을 가장 이른 노트 기준으로 옮겨 담는다. 비면 `None`.
    #[must_use]
    pub fn new(notes: Vec<Note>) -> Option<Self> {
        let first = notes.iter().map(|n| n.start().get()).min()?;
        let mut moved: Vec<Note> = notes
            .into_iter()
            .filter_map(|n| n.with_start(Tick::new(n.start().get() - first)).ok())
            .collect();
        moved.sort();
        let span = moved.iter().map(Note::end).max().unwrap_or(0);
        Some(ClipNotes { notes: moved, span })
    }

    #[must_use]
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    /// 가장 늦은 끝(첫 노트 시작 기준).
    #[must_use]
    pub fn span(&self) -> u64 {
        self.span
    }

    /// 시작을 `by`만큼 민 노트들.
    ///
    /// # Errors
    ///
    /// 틱이 넘치면 [`ModelError::TickOverflow`].
    pub fn shifted(&self, by: u64) -> Result<Vec<Note>, ModelError> {
        self.notes
            .iter()
            .map(|n| {
                let start = n.start().checked_add(by)?;
                n.with_start(start)
            })
            .collect()
    }

    /// 다른 앱에 건넬 임시 프로젝트: 원래 트랙의 이름·채널·프로그램·뱅크로 트랙 하나, 틱 0의 클립 하나(마디 단위).
    /// 템포·박자표는 원래 곡의 `at`(복사 시작) 자리 값이다.
    fn export_project(&self, source: &Project, track: &Track, at: Tick) -> Option<Project> {
        let mut project = Project::new();
        project
            .tempo_map_mut()
            .set(Tick::ZERO, source.tempo_map().tempo_at(at));
        project
            .meter_map_mut()
            .set(Tick::ZERO, source.meter_map().signature_at(at));
        project.set_key(source.key());
        let bar = source.meter_map().signature_at(at).bar_ticks().max(1);
        let mut clip = Clip::new(Tick::ZERO, self.span.div_ceil(bar).max(1) * bar).ok()?;
        for n in &self.notes {
            clip.insert_note(n.clone()).ok()?;
        }
        let mut out = Track::new(track.name(), track.channel(), TrackColor::new(0).ok()?);
        out.set_program(track.program());
        out.set_bank(track.bank());
        out.insert_clip(clip).ok()?;
        project.push_track(out).ok()?;
        Some(project)
    }

    /// SMF Type 0 바이트. 만들지 못하면 `None`.
    #[must_use]
    pub fn to_smf(&self, source: &Project, track: &Track, at: Tick) -> Option<Vec<u8>> {
        let project = self.export_project(source, track, at)?;
        let (file, _) = smf_export(&project, SmfFormat::Single).ok()?;
        Some(file.write())
    }

    /// 계이름 텍스트. 내보내기가 실패하거나 다시 읽으면 달라지는 경우(`Loss::Mismatch`)는 `None`.
    #[must_use]
    pub fn to_text(&self, source: &Project, track: &Track, at: Tick) -> Option<String> {
        let project = self.export_project(source, track, at)?;
        let (text, losses) = project_to_text(&project).ok()?;
        if losses.iter().any(|l| matches!(l, Loss::Mismatch { .. })) {
            return None;
        }
        Some(text)
    }

    /// SMF 바이트를 읽는다(IO-2와 같은 변환). 모든 트랙·클립의 노트를 절대 틱으로 모은다.
    ///
    /// # Errors
    ///
    /// 읽기 실패나 노트 0개는 이유 문구.
    pub fn from_smf(bytes: &[u8]) -> Result<Self, String> {
        let project = smf_project(bytes)?;
        Self::from_project(&project).ok_or_else(|| "SMF에 노트가 없다".to_owned())
    }

    /// 계이름 텍스트를 읽는다(IO-3과 같은 변환, 느슨 모드). 헤더는 버린다.
    ///
    /// # Errors
    ///
    /// 문법 오류나 노트 0개는 이유 문구.
    pub fn from_text(text: &str) -> Result<Self, String> {
        let project = text_project(text)?;
        Self::from_project(&project).ok_or_else(|| "텍스트에 노트가 없다".to_owned())
    }

    fn from_project(project: &Project) -> Option<Self> {
        let mut notes = Vec::new();
        for track in project.tracks() {
            for (_, clip) in track.clips() {
                for n in clip.notes() {
                    notes.push(
                        n.with_start(n.start().checked_add(clip.start().get()).ok()?)
                            .ok()?,
                    );
                }
            }
        }
        Self::new(notes)
    }
}

/// 계이름 텍스트를 프로젝트로 읽는다(IO-3과 같은 변환, 느슨 모드).
fn text_project(text: &str) -> Result<Project, String> {
    let parsed = text_to_project(text, Mode::Lenient).or_else(|e| {
        // 다른 앱에서 복사한 MML 조각(`c d e`)에는 트랙 머리가 없다. 머리가 없을 때만 트랙 블록 하나로 다시 읽는다.
        if text.contains("@track") {
            Err(e.to_string())
        } else {
            // 머리 없는 글은 계이름 텍스트 조각으로만 읽는다. 첫 시도의 「@track 블록 밖…」 오류는 맨 글을 붙인
            // 사람에게 뜻이 없다(리뷰 1 제안 3).
            text_to_project(&format!("@track Clip ch1\n{text}\n"), Mode::Lenient)
                .map_err(|_| "클립보드의 글이 계이름 텍스트가 아니다".to_owned())
        }
    });
    parsed.map(|(project, _)| project)
}

/// SMF 바이트를 프로젝트로 읽는다(IO-2와 같은 변환).
fn smf_project(bytes: &[u8]) -> Result<Project, String> {
    let file = SmfFile::read(bytes).map_err(|e| e.to_string())?;
    smf_import(&file)
        .map(|(project, _)| project)
        .map_err(|e| e.to_string())
}

/// 시스템 클립보드에서 읽은 것.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SystemContents {
    pub change_count: isize,
    pub midi: Option<Vec<u8>>,
    pub text: Option<String>,
}

/// 앱 전역 클립보드 상태.
#[derive(Default)]
struct ClipboardState {
    /// 마지막으로 복사한 노트.
    internal: Option<ClipNotes>,
    /// 그때 쓴 시스템 클립보드의 `changeCount`.
    written: Option<isize>,
    /// 시험이 쓰는 이름 붙은 pasteboard. 없으면 일반 클립보드.
    name: Option<String>,
}

impl Global for ClipboardState {}

fn pasteboard(cx: &App) -> Retained<NSPasteboard> {
    match cx
        .try_global::<ClipboardState>()
        .and_then(|s| s.name.as_deref())
    {
        Some(name) => NSPasteboard::pasteboardWithName(&NSString::from_str(name)),
        None => NSPasteboard::generalPasteboard(),
    }
}

/// 시험용: 시스템 클립보드 대신 `name`의 pasteboard를 쓴다. 사람의 클립보드를 덮지 않기 위해서다.
///
/// 이름 붙은 pasteboard는 프로세스를 넘어 남는다. 지난 실행의 내용이 붙여넣기에 들어오지 않게 비우고 시작한다
/// (S4-T5b: 배치 뷰 붙여넣기도 시스템 클립보드를 읽는다).
pub fn use_named_pasteboard(cx: &mut App, name: &str) {
    let state = cx.default_global::<ClipboardState>();
    state.name = Some(name.to_owned());
    state.internal = None;
    state.written = None;
    pasteboard(cx).clearContents();
}

/// 시스템 클립보드를 비우고 `text`·`midi`를 함께 쓴다. 쓴 뒤의 `changeCount`.
pub fn write_system(cx: &App, text: Option<&str>, midi: Option<&[u8]>) -> isize {
    let board = pasteboard(cx);
    board.clearContents();
    if let Some(text) = text {
        board.setString_forType(&NSString::from_str(text), &NSString::from_str(TEXT_TYPE));
    }
    if let Some(midi) = midi {
        board.setData_forType(
            Some(&NSData::with_bytes(midi)),
            &NSString::from_str(MIDI_TYPE),
        );
    }
    board.changeCount()
}

/// 시스템 클립보드를 읽는다.
#[must_use]
pub fn read_system(cx: &App) -> SystemContents {
    let board = pasteboard(cx);
    SystemContents {
        change_count: board.changeCount(),
        midi: board
            .dataForType(&NSString::from_str(MIDI_TYPE))
            .map(|d| d.to_vec()),
        text: board
            .stringForType(&NSString::from_str(TEXT_TYPE))
            .map(|s| s.to_string()),
    }
}

/// 복사: 내부 클립보드에 `notes`를 두고 시스템 클립보드에 `text`(계이름 텍스트)와 `midi`(SMF)를 함께 올린다.
pub fn store(cx: &mut App, notes: ClipNotes, text: Option<&str>, midi: Option<&[u8]>) {
    let count = write_system(cx, text, midi);
    let state = cx.default_global::<ClipboardState>();
    state.internal = Some(notes);
    state.written = Some(count);
}

/// 붙여넣을 내용. 시스템 클립보드가 우리가 쓴 그대로면 내부 구조, 아니면 SMF, 없으면 텍스트.
///
/// # Errors
///
/// 붙여넣을 노트가 없으면 이유 문구.
pub fn paste_contents(cx: &App) -> Result<ClipNotes, String> {
    let board = pasteboard(cx);
    // 우리가 쓴 그대로면 내부 구조. 이때는 SMF·텍스트를 읽지 않는다(리뷰 1 제안 2).
    // 클립 복사가 마지막이어도 우리가 쓴 것이면 노트 클립보드를 쓴다(노트·클립 클립보드는 따로, 결정
    // `2026-12-16-s4-t5-new-project-and-clipboard.md` 4절 2). 클립 복사의 SMF를 노트로 읽지 않는다.
    if is_ours(cx, &board) {
        return cx
            .try_global::<ClipboardState>()
            .and_then(|s| s.internal.clone())
            .ok_or_else(|| "노트 클립보드가 비어 있다(피아노롤에서 노트를 복사한다)".to_owned());
    }
    if let Some(midi) = board.dataForType(&NSString::from_str(MIDI_TYPE)) {
        return ClipNotes::from_smf(&midi.to_vec());
    }
    if let Some(text) = board.stringForType(&NSString::from_str(TEXT_TYPE)) {
        return ClipNotes::from_text(&text.to_string());
    }
    Err("클립보드가 비었다".to_owned())
}

/// 시스템 클립보드가 앱이 마지막으로 쓴 그대로인가(노트 복사든 클립 복사든).
fn is_ours(cx: &App, board: &NSPasteboard) -> bool {
    cx.try_global::<ClipboardState>()
        .is_some_and(|s| s.written == Some(board.changeCount()))
}

/// 시험용: 내부 클립보드.
#[must_use]
pub fn internal(cx: &App) -> Option<ClipNotes> {
    cx.try_global::<ClipboardState>()
        .and_then(|s| s.internal.clone())
}

/// 배치 뷰의 클립 클립보드(S4-T2c, 결정 `2026-12-11-s4-t2-clip-operations.md` 4절 9·5절 4). 노트 클립보드와
/// 따로 둔다. 앱 안 전역이라 창 사이에도 같다. 복사할 때 시스템 클립보드에도 SMF·텍스트를 올린다(S4-T5b, 결정
/// `2026-12-16-s4-t5-new-project-and-clipboard.md` 4절).
#[derive(Default)]
struct ClipBoardState {
    clips: Vec<(usize, Clip)>,
}

impl Global for ClipBoardState {}

/// 클립 복사: 클립 클립보드에 (가장 위 트랙에서 센 트랙 간격, 숨긴 노트까지 담은 사본)을 두고, 시스템 클립보드에
/// `text`·`midi`를 함께 올린다. 사본의 시작은 복사할 때의 절대 자리다.
pub fn store_clips(
    cx: &mut App,
    clips: Vec<(usize, Clip)>,
    text: Option<&str>,
    midi: Option<&[u8]>,
) {
    let count = write_system(cx, text, midi);
    cx.default_global::<ClipboardState>().written = Some(count);
    cx.default_global::<ClipBoardState>().clips = clips;
}

/// 다른 앱에 건넬 (계이름 텍스트, SMF Type 0). `copies`는 (원래 트랙, 클립)이고 위 트랙부터·시작 순이다.
#[must_use]
pub fn export_clips(
    source: &Project,
    copies: &[(&Track, &Clip)],
) -> (Option<String>, Option<Vec<u8>>) {
    let Some(project) = export_clip_project(source, copies) else {
        return (None, None);
    };
    let midi = smf_export(&project, SmfFormat::Single)
        .ok()
        .map(|(file, _)| file.write());
    // 다시 읽으면 달라지는 글은 올리지 않는다(노트 복사와 같은 규칙).
    let text = project_to_text(&project).ok().and_then(|(text, losses)| {
        (!losses.iter().any(|l| matches!(l, Loss::Mismatch { .. }))).then_some(text)
    });
    (text, midi)
}

/// 다른 앱에 건넬 임시 프로젝트(4절 1): 복사한 클립이 있는 트랙마다 트랙 하나(원래 이름·채널·프로그램·뱅크),
/// 클립은 가장 이른 시작을 틱 0으로, 들리는 노트만. 템포·박자표·조성은 가장 이른 시작 자리의 값.
fn export_clip_project(source: &Project, copies: &[(&Track, &Clip)]) -> Option<Project> {
    let first = copies.iter().map(|(_, c)| c.start()).min()?;
    let mut project = Project::new();
    project
        .tempo_map_mut()
        .set(Tick::ZERO, source.tempo_map().tempo_at(first));
    project
        .meter_map_mut()
        .set(Tick::ZERO, source.meter_map().signature_at(first));
    project.set_key(source.key());
    let mut tracks: Vec<(keyscore_core::TrackId, Track)> = Vec::new();
    for &(track, clip) in copies {
        let at = tracks.iter().position(|(id, _)| *id == track.id());
        let index = if let Some(i) = at {
            i
        } else {
            let mut out = Track::new(track.name(), track.channel(), TrackColor::new(0).ok()?);
            out.set_program(track.program());
            out.set_bank(track.bank());
            tracks.push((track.id(), out));
            tracks.len() - 1
        };
        let mut visible =
            Clip::new(Tick::new(clip.start().get() - first.get()), clip.length()).ok()?;
        for n in clip.notes() {
            // 클립 끝에 걸친 노트(분할·트림의 숨김 꼬리)는 클립 끝에서 자른다. SMF 내보내기(IO-2)와 같은 규칙이고,
            // 들리는 만큼만 건넨다(리뷰 1 지적 1).
            let n = if n.end() > clip.length() {
                let length = u32::try_from(clip.length() - n.start().get()).ok()?;
                n.with_length(length).ok()?
            } else {
                n.clone()
            };
            visible.insert_note(n).ok()?;
        }
        tracks[index].1.insert_clip(visible).ok()?;
    }
    for (_, track) in tracks {
        project.push_track(track).ok()?;
    }
    Some(project)
}

/// 읽어 온 프로젝트의 클립을 붙여넣기 행으로: 클립이 있는 트랙을 차례로 0, 1, …(4절 3).
fn clips_by_row(project: &Project) -> Vec<(usize, Clip)> {
    project
        .tracks()
        .iter()
        .filter(|t| t.clips().next().is_some())
        .enumerate()
        .flat_map(|(row, t)| t.clips().map(move |(_, c)| (row, c.clone())))
        .collect()
}

/// 배치 뷰 붙여넣기 내용: (첫 트랙에서 센 행, 틱 0을 원점으로 한 시작의 클립). 붙이는 쪽은 원점을 커서 틱에
/// 맞춘다. 시스템 클립보드가 우리가 쓴 그대로면 클립 클립보드(가장 이른 시작이 0이 되게 옮김, 비면 빈 목록),
/// 다른 앱이 바꿨으면 그 SMF, 없으면 텍스트를 클립으로 읽는다. 다른 앱 내용은 그 틱 0이 원점이다. 우리가 내보낸
/// 내용은 가장 이른 시작을 틱 0에 두므로, 첫 마디가 빈 클립도 다른 프로세스를 거쳐 같은 자리에 붙는다(4절 2·3,
/// 리뷰 1 지적 2).
///
/// # Errors
///
/// 다른 앱의 내용을 읽지 못하면 이유 문구.
pub fn clip_paste_contents(cx: &App) -> Result<Vec<(usize, Clip)>, String> {
    let board = pasteboard(cx);
    if is_ours(cx, &board) {
        let clips = clip_contents(cx);
        let first = clips
            .iter()
            .map(|(_, c)| c.start())
            .min()
            .unwrap_or(Tick::ZERO);
        // 앞으로만 옮기므로 실패하지 않는다. 실패하면 붙일 수 없는 내용으로 알린다.
        return clips
            .into_iter()
            .map(|(row, c)| {
                let start = Tick::new(c.start().get() - first.get());
                c.relocated(start).map(|c| (row, c))
            })
            .collect::<Result<_, _>>()
            .map_err(|e| e.to_string());
    }
    let project = if let Some(midi) = board.dataForType(&NSString::from_str(MIDI_TYPE)) {
        smf_project(&midi.to_vec())?
    } else if let Some(text) = board.stringForType(&NSString::from_str(TEXT_TYPE)) {
        text_project(&text.to_string())?
    } else {
        // 다른 앱이 비웠거나 읽을 형식이 없다. 붙일 것이 없다는 지금 문구로 알린다.
        return Ok(Vec::new());
    };
    let clips = clips_by_row(&project);
    if clips.iter().all(|(_, c)| c.notes().is_empty()) {
        return Err("클립보드에 노트가 없다".to_owned());
    }
    Ok(clips)
}

/// 클립 클립보드의 내용. 비었으면 빈 목록.
#[must_use]
pub fn clip_contents(cx: &App) -> Vec<(usize, Clip)> {
    cx.try_global::<ClipBoardState>()
        .map_or_default(|s| s.clips.clone())
}
