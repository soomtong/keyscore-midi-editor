//! S4-T3 적대적 리뷰 2회차(`docs/reports/s4-t3/review-2.md`). `brk_`는 결함 재현(지금 실패), `rev_`는 깨지지
//! 않은 경계 고정. 창 도우미는 `tests/review_s4_t3_r1.rs`를 본떴고, 기억 규칙만 보는 시험은 창 없이
//! `ProjectDocument`에 편집을 바로 건다.

mod support;
use support::OpenNow as _;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::app_state::AppSettings;
use keyscore_app::document::ProjectDocument;
use keyscore_app::import_export::import_text_into;
use keyscore_app::keymap::{self, Preset};
use keyscore_app::mode::{ModeEvent, View};
use keyscore_app::pianoroll::Cursor;
use keyscore_app::window::ProjectWindow;
use keyscore_app::{init, open_project_window};
use keyscore_core::arrange;
use keyscore_core::{
    Channel, Clip, ClipId, Edit, Note, Pitch, Project, Tick, Track, TrackColor, TrackId, Velocity,
};
use keyscore_text::Mode;

const BAR: u64 = 3840;

// ---------- 도우미(문서) ----------

fn note(start: u64, len: u32, pitch: u8) -> Note {
    Note::new(
        Tick::new(start),
        len,
        Pitch::new(pitch).unwrap(),
        Velocity::from_midi1(100).unwrap(),
    )
    .unwrap()
}

fn clip(start: u64, len: u64, notes: &[(u64, u32, u8)]) -> Clip {
    let mut c = Clip::new(Tick::new(start), len).unwrap();
    for &(s, l, p) in notes {
        c.insert_note(note(s, l, p)).unwrap();
    }
    c
}

/// 채널 1..=n의 빈 트랙 n개.
fn empty_doc(n: u8) -> ProjectDocument {
    let mut p = Project::new();
    for i in 1..=n {
        p.push_track(Track::new(
            format!("T{i}"),
            Channel::new(i).unwrap(),
            TrackColor::new(0).unwrap(),
        ))
        .unwrap();
    }
    ProjectDocument::new(p).unwrap()
}

fn tid(d: &ProjectDocument, i: usize) -> TrackId {
    d.project().tracks()[i].id()
}

/// 트랙 `i`의 클립 id를 시작 순서로.
fn clip_ids(d: &ProjectDocument, i: usize) -> Vec<ClipId> {
    d.project().tracks()[i].clips().map(|(id, _)| id).collect()
}

fn remembered(d: &ProjectDocument, i: usize) -> Option<u8> {
    d.last_edited_pitch(tid(d, i)).map(Pitch::get)
}

fn insert_clip(d: &mut ProjectDocument, i: usize, c: Clip) {
    let track = tid(d, i);
    d.apply(vec![Edit::InsertClip {
        track,
        clip: Box::new(c),
    }])
    .unwrap();
}

// ---------- 도우미(창) ----------

fn start(cx: &mut TestAppContext, name: &str) {
    let dir = std::env::temp_dir().join(format!("ks-s4t3r2-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| {
        init(cx, dir.join("settings.json"));
        // 사람의 클립보드를 덮지 않는다
        keyscore_app::clipboard::use_named_pasteboard(cx, &format!("ks-s4t3r2-{name}"));
    });
}

/// 트랙마다 (채널, 클립들의 (시작, 길이, 노트들의 (클립 안 시작, 길이, 음높이))).
type ClipSpec<'a> = (u64, u64, &'a [(u64, u32, u8)]);

fn project(tracks: &[(u8, &[ClipSpec])]) -> Project {
    let mut project = Project::new();
    for (i, (channel, clips)) in tracks.iter().enumerate() {
        let mut t = Track::new(
            format!("T{i}"),
            Channel::new(*channel).unwrap(),
            TrackColor::new(0).unwrap(),
        );
        for &(s, l, notes) in *clips {
            t.insert_clip(clip(s, l, notes)).unwrap();
        }
        project.push_track(t).unwrap();
    }
    project
}

fn render(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .unwrap();
}

fn open(cx: &mut TestAppContext, p: Project) -> (AnyWindowHandle, Entity<ProjectWindow>) {
    let (handle, view) = cx.open_now(|cx| open_project_window(p, cx)).unwrap();
    cx.update_window(handle, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        AppSettings::update(cx, |s| s.preview.on_move = false);
        keymap::set_preset(cx, Preset::Default);
    });
    cx.run_until_parked();
    render(cx, handle);
    if cx.read(|cx| view.read(cx).mode_state().view()) != View::PianoRoll {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |this, cx| {
                this.apply_mode_event(ModeEvent::ToggleView, window, cx);
            });
        })
        .unwrap();
        cx.run_until_parked();
        render(cx, handle);
    }
    (handle, view)
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    for key in keys.split_whitespace() {
        cx.simulate_keystrokes(handle, key);
        cx.run_until_parked();
        render(cx, handle);
    }
}

fn set_cursor(cx: &mut TestAppContext, view: &Entity<ProjectWindow>, tick: u64, pitch: u8) {
    cx.update(|cx| {
        view.read(cx).piano_roll().set_cursor(Cursor {
            tick: Tick::new(tick),
            pitch: Pitch::new(pitch).unwrap(),
        });
    });
}

fn cursor_pitch(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> u8 {
    cx.read(|cx| view.read(cx).piano_roll().cursor().pitch.get())
}

fn current_index(cx: &mut TestAppContext, view: &Entity<ProjectWindow>) -> Option<usize> {
    cx.read(|cx| {
        let this = view.read(cx);
        let id = this.current_track()?;
        this.document().read(cx).project().track_index(id)
    })
}

fn win_remembered(cx: &mut TestAppContext, view: &Entity<ProjectWindow>, i: usize) -> Option<u8> {
    cx.read(|cx| {
        let d = view.read(cx).document().read(cx);
        d.last_edited_pitch(d.project().tracks()[i].id())
            .map(Pitch::get)
    })
}

fn track_notes(cx: &mut TestAppContext, view: &Entity<ProjectWindow>, i: usize) -> usize {
    cx.read(|cx| {
        view.read(cx).document().read(cx).project().tracks()[i]
            .clips()
            .map(|(_, c)| c.notes().len())
            .sum()
    })
}

// ---------- 1회차 지적의 수정 확인(문서 수준) ----------

/// 노트를 담은 새 클립은 그 클립의 시간순 마지막 노트를 남긴다(결정 3절 1).
#[test]
fn rev_insert_clip_remembers_time_last_note() {
    let mut d = empty_doc(1);
    insert_clip(&mut d, 0, clip(0, BAR, &[(960, 480, 50), (0, 480, 70)]));
    assert_eq!(remembered(&d, 0), Some(50), "시간순 마지막(삽입 순서 아님)");
}

/// 노트 없는 새 클립은 기억을 바꾸지 않는다.
#[test]
fn rev_empty_insert_clip_keeps_memory() {
    let mut d = empty_doc(1);
    insert_clip(&mut d, 0, clip(0, BAR, &[(0, 480, 67)]));
    insert_clip(&mut d, 0, clip(BAR, BAR, &[]));
    assert_eq!(remembered(&d, 0), Some(67));
}

/// 숨긴 노트만 가진 클립을 다른 트랙에 놓아도 기억은 생기지 않고, 보이는 노트가 있으면 그것을 센다
/// (`Clip::notes`는 보이는 노트만).
#[test]
fn rev_placed_clip_counts_only_visible_notes() {
    let mut d = empty_doc(3);
    insert_clip(&mut d, 0, clip(0, BAR, &[(0, 480, 64), (2000, 480, 70)]));
    let (t0, id) = (tid(&d, 0), clip_ids(&d, 0)[0]);
    // 끝을 줄여 70을 숨긴다.
    d.apply(vec![Edit::SetClipBounds {
        track: t0,
        id,
        start: Tick::new(0),
        length: 960,
    }])
    .unwrap();
    let trimmed = d.project().tracks()[0].clip(id).unwrap().clone();
    assert_eq!(trimmed.notes().len(), 1, "전제: 64만 보인다");
    assert_eq!(trimmed.hidden_after().len(), 1, "전제: 70은 숨김");
    let items = vec![(tid(&d, 1), trimmed.relocated(Tick::new(0)).unwrap())];
    let (edits, _) = arrange::plan_place(d.project(), items).unwrap();
    d.apply(edits).unwrap();
    assert_eq!(remembered(&d, 1), Some(64), "숨긴 70이 아니라 보이는 64");

    // 시작을 당겨 보이는 노트를 모두 숨긴 클립.
    d.apply(vec![Edit::SetClipBounds {
        track: t0,
        id,
        start: Tick::new(600),
        length: 300,
    }])
    .unwrap();
    let hidden_only = d.project().tracks()[0].clip(id).unwrap().clone();
    assert!(hidden_only.notes().is_empty(), "전제: 보이는 노트 없음");
    let items = vec![(tid(&d, 2), hidden_only.relocated(Tick::new(0)).unwrap())];
    let (edits, _) = arrange::plan_place(d.project(), items).unwrap();
    d.apply(edits).unwrap();
    assert_eq!(remembered(&d, 2), None, "숨긴 노트만 있으면 기억 없음");
}

/// 결정 3절 1 하위 항목: 클립 옮기기(다른 트랙 포함)·밀기·트림·분할·합치기는 세지 않는다.
#[test]
fn rev_clip_structure_edits_do_not_touch_memory() {
    let mut d = empty_doc(2);
    insert_clip(&mut d, 0, clip(0, BAR, &[(0, 480, 72), (1920, 480, 74)]));
    insert_clip(&mut d, 0, clip(BAR, BAR, &[(0, 480, 76)]));
    insert_clip(&mut d, 1, clip(0, BAR, &[(0, 480, 55)]));
    let (t0, t1) = (tid(&d, 0), tid(&d, 1));
    assert_eq!((remembered(&d, 0), remembered(&d, 1)), (Some(76), Some(55)));
    let ids = clip_ids(&d, 0);
    // 합치기 → 분할 → 트림 → 밀기 → 다른 트랙으로 옮기기
    d.apply(vec![Edit::JoinClips {
        track: t0,
        left: ids[0],
        right: ids[1],
    }])
    .unwrap();
    let id = clip_ids(&d, 0)[0];
    d.apply(vec![Edit::SplitClip {
        track: t0,
        id,
        at: Tick::new(1000),
    }])
    .unwrap();
    let ids = clip_ids(&d, 0);
    assert_eq!(ids.len(), 2, "전제: 나뉨");
    d.apply(vec![Edit::SetClipBounds {
        track: t0,
        id: ids[1],
        start: Tick::new(1000),
        length: 1500,
    }])
    .unwrap();
    d.apply(vec![Edit::MoveClip {
        track: t0,
        id: ids[1],
        to: Tick::new(4 * BAR),
    }])
    .unwrap();
    d.apply(vec![Edit::MoveClipToTrack {
        from: t0,
        id: ids[1],
        to: t1,
        start: Tick::new(4 * BAR),
    }])
    .unwrap();
    assert_eq!(
        (remembered(&d, 0), remembered(&d, 1)),
        (Some(76), Some(55)),
        "클립 구조 편집은 기억을 바꾸지 않는다"
    );
}

/// undo는 기억을 되돌리지 않고 redo는 다시 세지 않는다(결정 3절 2). 되돌린 클립의 음이 남는다.
#[test]
fn rev_undo_redo_leave_memory_as_last_apply() {
    let mut d = empty_doc(1);
    insert_clip(&mut d, 0, clip(0, BAR, &[(0, 480, 62)]));
    let track = tid(&d, 0);
    let id = clip_ids(&d, 0)[0];
    d.apply(vec![Edit::InsertNote {
        track,
        clip: id,
        note: note(960, 480, 69),
    }])
    .unwrap();
    assert!(d.undo().unwrap());
    assert_eq!(remembered(&d, 0), Some(69), "undo는 기억을 되돌리지 않는다");
    assert!(d.undo().unwrap());
    assert!(
        d.project().tracks()[0].clips().next().is_none(),
        "전제: 클립까지 사라짐"
    );
    assert_eq!(remembered(&d, 0), Some(69));
    assert!(d.redo().unwrap());
    assert_eq!(remembered(&d, 0), Some(69), "redo는 다시 세지 않는다");
}

/// 같은 트랙의 클립 둘을 함께 복제하면 편집 목록은 `ClipId` 순서라, 시간상 앞에 놓인 사본의 음이 남는다.
/// 지금 동작을 기록한다(제안 1). 사본 둘 가운데 시간상 마지막은 70을 담은 사본이다.
#[test]
fn rev_duplicate_two_clips_on_one_track_follows_clip_id_order() {
    let mut d = empty_doc(1);
    let track = tid(&d, 0);
    // 늦은 자리의 클립을 먼저 만들어 작은 id를 준다.
    insert_clip(&mut d, 0, clip(2 * BAR, BAR, &[(0, 480, 70)]));
    insert_clip(&mut d, 0, clip(0, BAR, &[(0, 480, 65)]));
    let mut targets: Vec<(TrackId, ClipId)> =
        clip_ids(&d, 0).into_iter().map(|c| (track, c)).collect();
    // 선택(`ClipSelection`)은 `BTreeSet<ClipId>` 순서로 준다.
    targets.sort_by_key(|(_, c)| *c);
    let (edits, placed) = arrange::plan_duplicate(d.project(), &targets).unwrap();
    d.apply(edits).unwrap();
    let latest = placed.iter().map(|p| p.start).max().unwrap();
    let latest_pitch = d.project().tracks()[0]
        .clips()
        .find(|(_, c)| c.start() == latest)
        .and_then(|(_, c)| c.notes().last().map(|n| n.pitch().get()));
    assert_eq!(latest_pitch, Some(70), "전제: 시간상 마지막 사본은 70");
    assert_eq!(
        remembered(&d, 0),
        Some(65),
        "지금은 `ClipId` 순서의 마지막(시간상 앞 사본)의 음"
    );
}

/// 텍스트 가져오기(`import_text_into`)도 `InsertClip`이라 기존 트랙의 기억을 덮는다. 결정 3절 1 목록에 없는
/// 길이다. 지금 동작을 기록한다(제안 2).
#[test]
fn rev_text_import_into_existing_track_overwrites_memory() {
    let mut p = Project::new();
    p.push_track(Track::new(
        "Lead",
        Channel::new(5).unwrap(),
        TrackColor::new(0).unwrap(),
    ))
    .unwrap();
    let mut d = ProjectDocument::new(p).unwrap();
    insert_clip(&mut d, 0, clip(0, BAR, &[(0, 480, 72)]));
    assert_eq!(remembered(&d, 0), Some(72));
    let parsed = keyscore_text::parse("@track Lead ch5\nc e g\n", Mode::Lenient).unwrap();
    let s = import_text_into(&mut d, &parsed, Tick::new(4 * BAR)).unwrap();
    assert_eq!(s.new_tracks, 0, "전제: 같은 트랙에 들어감");
    let imported_last = d.project().tracks()[0]
        .clips()
        .last()
        .and_then(|(_, c)| c.notes().last().map(|n| n.pitch().get()));
    assert_ne!(
        imported_last,
        Some(72),
        "전제: 가져온 마지막 음은 72가 아니다"
    );
    assert_eq!(remembered(&d, 0), imported_last, "가져오기가 기억을 덮는다");
}

// ---------- 창 수준 ----------

/// 같은 화음(같은 틱의 67·72)을 클립 밖과 클립 안에 붙여 넣으면 같은 음이 남는다(길에 따라 다르지 않다).
#[gpui_kit::test]
fn rev_chord_paste_inside_and_outside_clip_agree(cx: &mut TestAppContext) {
    start(cx, "rev-chord-paste");
    let (handle, view) = open(
        cx,
        project(&[
            (1, &[(0, 2 * BAR, &[(BAR, 480, 72), (BAR, 480, 67)])]),
            (2, &[]),
            (3, &[(0, 2 * BAR, &[])]),
        ]),
    );
    set_cursor(cx, &view, BAR, 72);
    press(cx, handle, "b cmd-c tab cmd-v");
    assert_eq!(track_notes(cx, &view, 1), 2, "전제: 클립 밖에 붙음");
    press(cx, handle, "tab cmd-v");
    assert_eq!(track_notes(cx, &view, 2), 2, "전제: 클립 안에 붙음");
    let outside = win_remembered(cx, &view, 1);
    let inside = win_remembered(cx, &view, 2);
    assert!(outside.is_some());
    assert_eq!(outside, inside, "클립 밖 {outside:?}, 클립 안 {inside:?}");
}

/// 새 트랙(`Cmd+T`, 끝에 붙음)을 undo로 없앤 뒤 `Shift+Tab`이 패닉 없이 남은 트랙으로 가고 그 트랙의 기억을 쓴다.
#[gpui_kit::test]
fn rev_tab_after_undoing_new_track(cx: &mut TestAppContext) {
    start(cx, "rev-undo-new-tab");
    let (handle, view) = open(
        cx,
        project(&[
            (1, &[(0, 2 * BAR, &[(BAR, 960, 72)])]),
            (2, &[(0, 2 * BAR, &[])]),
        ]),
    );
    set_cursor(cx, &view, BAR, 72);
    press(cx, handle, "+");
    press(cx, handle, "cmd-t");
    assert_eq!(current_index(cx, &view), Some(2), "전제: 새 트랙이 현재");
    press(cx, handle, "cmd-z");
    assert_eq!(
        current_index(cx, &view),
        Some(1),
        "undo 뒤 남은 끝 트랙이 현재"
    );
    press(cx, handle, "shift-tab");
    assert_eq!(current_index(cx, &view), Some(0));
    assert_eq!(cursor_pitch(cx, &view), 73, "트랙 0의 마지막 편집 음");
}
