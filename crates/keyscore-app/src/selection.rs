//! 피아노롤의 선택·수식키 조작·노트 단위 이동·마크(S3-T2, REQ 5.3, 5.7, 5.8, 5.8.1, PRE-1, UI-11).
//!
//! 순수 계산은 `pianoroll::select`(선택 영역·탐색)와 `pianoroll::ops`(편집 계산)에 있고, 여기는 창 처리기다.
//! 선택은 `PianoRollState`가 들고 모드 FSM의 `Selection` 컨텍스트는 `sync_selection_mode`가 한곳에서 맞춘다.

use std::collections::BTreeSet;

use gpui_kit::component::menu::PopupMenuItem;
use gpui_kit::{Action, Context, Div, InteractiveElement as _, Pixels, Point, Stateful, Window};
use keyscore_core::{ClipId, Note, Tick, Track, TrackId};

use crate::actions::{cursor, note, select};
use crate::app_state::AppSettings;
use crate::dispatch::run_action;
use crate::mode::{ModeEvent, View};
use crate::pianoroll::ops::{NoteOp, plan_note_op};
use crate::pianoroll::select as sel;
use crate::pianoroll::vim::Motion;
use crate::pianoroll::{Cursor, CursorMove, FindDirection, Mark, Selection};
use crate::window::{PopupKind, ProjectWindow};

/// 마크 이름(vim `m a` … `m z`).
pub(crate) const MARK_NAMES: &str = "abcdefghijklmnopqrstuvwxyz";

/// 음이름(`C4` = 60).
pub(crate) fn pitch_name(pitch: keyscore_core::Pitch) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let p = pitch.get();
    format!("{}{}", NAMES[usize::from(p % 12)], i16::from(p / 12) - 1)
}

/// 되돌리기 묶음에 드는 Action인가(5.7 `Alt` 행과 복제·반복, 이 키 입력은 묶음을 끊지 않는다).
pub(crate) fn is_coalescing_action(action: &dyn Action) -> bool {
    let a = action.as_any();
    a.is::<crate::actions::edit::Duplicate>()
        || a.is::<crate::actions::edit::Repeat>()
        || a.is::<note::NudgeEarlier>()
        || a.is::<note::NudgeLater>()
        || a.is::<note::NudgeBarEarlier>()
        || a.is::<note::NudgeBarLater>()
        || a.is::<note::TransposeUp>()
        || a.is::<note::TransposeDown>()
        || a.is::<note::OctaveUp>()
        || a.is::<note::OctaveDown>()
        || a.is::<note::Lengthen>()
        || a.is::<note::Shorten>()
        // 배치 뷰의 클립 밀기·트랙 옮기기·트림(S4-T2c, 결정 5절 6)
        || a.is::<crate::actions::clip::MoveEarlier>()
        || a.is::<crate::actions::clip::MoveLater>()
        || a.is::<crate::actions::clip::MoveUp>()
        || a.is::<crate::actions::clip::MoveDown>()
        || a.is::<crate::actions::clip::Lengthen>()
        || a.is::<crate::actions::clip::Shorten>()
        || a.is::<crate::actions::clip::TrimStartEarlier>()
        || a.is::<crate::actions::clip::TrimStartLater>()
}

impl ProjectWindow {
    // ---------- 공통 ----------

    /// 현재 트랙을 읽어 `f`를 돌린다.
    pub(crate) fn with_track<R>(
        &self,
        cx: &Context<Self>,
        f: impl FnOnce(&Track) -> R,
    ) -> Option<R> {
        let doc = self.document.read(cx);
        let track = doc.project().track(self.current_track()?)?;
        Some(f(track))
    }

    /// 커서 틱을 품은 현재 트랙의 클립.
    pub(crate) fn clip_under_cursor(&self, cx: &Context<Self>) -> Option<(TrackId, ClipId)> {
        let track_id = self.current_track()?;
        let doc = self.document.read(cx);
        let track = doc.project().track(track_id)?;
        let clip = self.pianoroll.current_clip(Some(track))?;
        Some((track_id, clip))
    }

    /// `tick`을 품은 현재 트랙의 클립.
    fn clip_at(&self, tick: Tick, cx: &Context<Self>) -> Option<(TrackId, ClipId)> {
        let track_id = self.current_track()?;
        self.with_track(cx, |track| {
            track
                .clips()
                .find(|(_, c)| c.start() <= tick && tick.get() < c.end())
                .map(|(id, _)| (track_id, id))
        })
        .flatten()
    }

    /// 커서가 옮겨진 뒤 할 일: 뷰포트가 따라가고, 설정이 켜져 있으면 커서 노트를 들려준다. `keep_anchor`가
    /// 거짓이면(수식키 없는 이동) 다음 `Shift+이동`의 기준 칸을 지운다.
    ///
    /// vim 비주얼 중이면 기준 칸을 지우지 않고 선택을 기준 칸 ↔ 커서 칸으로 다시 계산한다(S3-T3c).
    pub(crate) fn cursor_moved(&mut self, keep_anchor: bool, cx: &mut Context<Self>) {
        self.cursor_moved_quietly(keep_anchor, cx);
        self.preview_cursor_note(cx);
    }

    /// [`Self::cursor_moved`]에서 미리듣기만 뺀 것. 마우스 드래그는 끄는 동안 이미 들려줬다(MS-4, S3-T6b).
    pub(crate) fn cursor_moved_quietly(&mut self, keep_anchor: bool, cx: &mut Context<Self>) {
        if self.pianoroll.visual().is_some() {
            self.recompute_visual(cx);
        } else if self.arrangement.visual().is_some() {
            // 배치 뷰 비주얼(S4-T2d)
            self.recompute_arrangement_visual(cx);
        } else if !keep_anchor {
            self.pianoroll.set_anchor(None);
            // 배치 뷰 `Shift+이동`의 기준 칸도 지운다(결정 5절 1, S4-T2c 리뷰 1 지적 1). 선택 넓히기는 이동 전에
            // 기준 칸을 읽고 이동 뒤 다시 둔다.
            self.arrangement.set_extend(None);
        }
        self.sync_selection_mode(cx);
        self.pianoroll.ensure_cursor_visible();
        // 배치 뷰에서는 배치 뷰의 뷰포트가 커서 칸(틱·트랙 행)을 따라간다(S4-T1). 마디 이동·마크 점프처럼 공유
        // 커서를 옮기는 모든 길이 여기를 지난다.
        if self.in_arrangement() {
            let cell = self.arrangement_cell(cx);
            self.arrangement.ensure_visible(cell);
        }
        // 커서를 따라 뷰포트가 움직였으면 끄는 중인 러버밴드도 다시 계산한다(S3-T6a 리뷰 3 제안 1, 배치 뷰는
        // S4-T4a 리뷰 2 지적 2)
        self.piano_roll_view_changed(cx);
        self.arrangement_view_changed(cx);
        cx.notify();
    }

    /// 커서를 `to`로 옮기고 뒤처리를 한다.
    pub(crate) fn jump_cursor(&mut self, to: Cursor, cx: &mut Context<Self>) {
        self.pianoroll.set_cursor(to);
        self.cursor_moved(false, cx);
    }

    /// 되돌리기 묶음을 끊는다(다른 키·클릭이 끼었을 때).
    pub(crate) fn seal_history(&mut self, cx: &mut Context<Self>) {
        self.document.update(cx, |doc, _| doc.seal());
    }

    /// 커서 위의 노트(현재 클립).
    pub(crate) fn note_under_cursor(&self, cx: &Context<Self>) -> Option<(TrackId, ClipId, Note)> {
        let (track_id, clip_id) = self.clip_under_cursor(cx)?;
        let cursor = self.pianoroll.cursor();
        let doc = self.document.read(cx);
        let clip = doc.project().track(track_id)?.clip(clip_id)?;
        sel::note_under(clip, cursor).map(|n| (track_id, clip_id, n))
    }

    // ---------- 선택 ----------

    /// 선택 유무를 모드 FSM에 맞춘다(`Normal > PianoRoll > Selection` 컨텍스트, `Esc`=`select::Clear`). 노트가
    /// 비어도 `Shift+이동`의 기준 칸이 남아 있으면(빈 칸을 넓히는 중) 선택 중으로 본다. 그래야 `Esc`가 통상의
    /// 취소로 기준 칸을 지운다(리뷰 3 제안 5).
    pub(crate) fn sync_selection_mode(&mut self, cx: &mut Context<Self>) {
        // 뷰마다 선택이 다르다: 피아노롤은 노트(기준 칸 포함), 배치 뷰는 클립(S4-T1).
        let has = match self.mode_state().view() {
            View::PianoRoll => {
                !self.pianoroll.selection().is_empty() || self.pianoroll.anchor().is_some()
            }
            // 빈 자리에서 시작한 비주얼도 선택 중이다(`Esc`가 끝낸다, S4-T2d)
            View::Arrangement => {
                !self.arrangement.selection().is_empty() || self.arrangement.visual().is_some()
            }
        };
        // 오퍼레이터 대기와 선택은 함께 있지 않다(S3-T3c 불변식). 메뉴·팔레트의 선택이나 undo가 되살린 노트로 선택이
        // 생기면 대기를 끝낸다. 대기 중 키 입력은 가로채기가 거르지만 키가 아닌 경로는 여기서만 잡힌다(리뷰 1 지적 1).
        if has {
            self.clear_operator(cx);
        }
        if has != self.mode_state().has_selection() {
            self.apply_selection_event(if has {
                ModeEvent::Select
            } else {
                ModeEvent::ClearSelection
            });
            cx.notify();
        }
    }

    /// 문서가 바뀐 뒤: 선택에서 클립에 더 없는 노트를 뺀다.
    pub(crate) fn selection_document_changed(&mut self, cx: &mut Context<Self>) {
        // 누른 채 문서가 바뀌면(키 undo 등) 진행 중 마우스 조작은 낡은 선택을 다시 쓰지 않게 끝낸다(S3-T6a)
        self.cancel_piano_roll_gesture(false, cx);
        self.cancel_arrangement_gesture(false, cx);
        let mut selection = self.pianoroll.selection();
        if !selection.is_empty() {
            let changed = {
                let doc = self.document.read(cx);
                let clip = selection
                    .track()
                    .and_then(|t| doc.project().track(t))
                    .zip(selection.clip())
                    .and_then(|(track, id)| track.clip(id));
                selection.retain_existing(clip)
            };
            if changed {
                self.pianoroll.set_selection(selection);
                cx.notify();
            }
        }
        // 배치 뷰의 클립 선택도 없어진 클립을 뺀다(S4-T1). 그리기 전에 맞춰야 FSM의 선택 유무가 바로 맞는다.
        let mut clips = self.arrangement.selection();
        if !clips.is_empty() && clips.retain_existing(self.document.read(cx).project()) {
            self.arrangement.set_selection(clips);
            cx.notify();
        }
        // 배치 뷰 비주얼은 문서가 바뀌면(undo로 클립이 되살아남, 트랙 순서 바꾸기) 기준 칸 ↔ 커서 칸으로 다시
        // 계산한다. 없어진 클립만 빼면 커서를 옮겼다 돌아올 때 선택이 달라진다(S4-T2d 리뷰 1 지적 1·2).
        // 텍스트 객체로 고른 선택은 다시 계산하지 않는다(없어진 클립은 위에서 뺐다, 리뷰 2 지적 1).
        if self.arrangement.visual().is_some() && !self.arrangement.visual_pinned() {
            self.recompute_arrangement_visual(cx);
        }
        // 배치 뷰의 오퍼레이터 대기는 문서가 바뀌면 끝난다. 대기 중 문서를 바꾸는 길은 키가 아닌 메뉴·팔레트뿐이고
        // (키는 가로채기가 거른다), 그 뒤 남은 대기가 다음 이동 키를 범위로 삼아 클립을 지운다(S4-T2d 리뷰 1 지적 3).
        // 피아노롤은 메뉴 모션이 대기에 작용하는 S3-T3c 동작을 지키려고 건드리지 않는다.
        if self.in_arrangement() {
            self.clear_operator(cx);
        }
        self.sync_selection_mode(cx);
    }

    /// 선택을 `notes`로 바꾸고 FSM을 맞춘다.
    pub(crate) fn replace_selection(
        &mut self,
        track: TrackId,
        clip: ClipId,
        notes: BTreeSet<Note>,
        cx: &mut Context<Self>,
    ) {
        let mut selection = Selection::default();
        selection.set(track, clip, notes);
        self.set_selection(selection, cx);
    }

    /// `Shift+이동`: 커서를 옮기고 기준 칸 ↔ 커서 칸 직사각형의 노트를 선택한다(5.7 「선택 넓히기」).
    ///
    /// vim 비주얼 중이면 비주얼만 끝내고(기준 칸은 남긴다) 이 규칙으로 넘어간다(S3-T3c).
    fn extend(&mut self, mv: CursorMove, cx: &mut Context<Self>) {
        self.pianoroll.set_visual(None);
        let before = self.pianoroll.cursor();
        let meter = self.document.read(cx).project().meter_map().clone();
        self.pianoroll.move_cursor(mv, &meter);
        let after = self.pianoroll.cursor();
        let anchor = self.pianoroll.anchor().unwrap_or(before);
        self.pianoroll.set_anchor(Some(anchor));
        let step = self.pianoroll.step_ticks();
        // 직사각형이 걸치는 클립: 기준 칸이 든 클립, 없으면(틈) 커서가 든 클립, 그것도 없으면 지금 선택의 클립,
        // 그것도 없으면 직사각형의 시간 범위에 걸치는 첫 클립(리뷰 1 지적 2, 리뷰 2 지적 2, 리뷰 3 지적 1). 선택의
        // 클립이 첫 클립 규칙보다 앞서야 틈에서 넓힐 때 선택이 다른 클립으로 뒤집히지 않는다. 선택의 클립은 지금
        // 트랙의 것일 때만 쓴다. 다른 트랙으로 옮겨 온 뒤 쓰면 화면에 없는 트랙의 노트를 더한다(리뷰 4 지적 1).
        let current = self.pianoroll.selection();
        let current_track = self.current_track();
        let picked = self
            .clip_at(anchor.tick, cx)
            .or_else(|| self.clip_at(after.tick, cx))
            .or_else(|| {
                current
                    .track()
                    .zip(current.clip())
                    .filter(|(t, _)| Some(*t) == current_track)
            })
            .or_else(|| {
                let lo = anchor.tick.min(after.tick).get();
                let hi = anchor.tick.max(after.tick).get().saturating_add(step);
                let track_id = self.current_track()?;
                self.with_track(cx, |track| {
                    track
                        .clips()
                        .find(|(_, c)| c.start().get() < hi && lo < c.end())
                        .map(|(id, _)| (track_id, id))
                })
                .flatten()
            })
            .and_then(|(track_id, clip_id)| {
                let doc = self.document.read(cx);
                let clip = doc.project().track(track_id)?.clip(clip_id)?;
                Some((
                    track_id,
                    clip_id,
                    sel::region_notes(clip, anchor, after, step),
                ))
            });
        // 걸치는 클립이 없으면(트랙에 클립이 없음) 지금 선택을 그대로 둔다(리뷰 3 제안 4)
        if let Some((track_id, clip_id, mut notes)) = picked {
            // 「넓히기」는 좁히지 않는다: 같은 클립의 지금 선택(`Alt` 조작으로 옮겨진 노트 포함)에 직사각형의 노트를
            // 더한다. 조작 뒤 커서는 그대로라 기준 칸만 옮기면 직사각형이 줄어 방금 옮긴 노트를 떨어뜨리기 때문이다
            // (리뷰 2 지적 1). 좁히려면 Esc로 비우고 다시 고른다.
            if current.track() == Some(track_id) && current.clip() == Some(clip_id) {
                notes.extend(current.notes().cloned());
            }
            self.replace_selection(track_id, clip_id, notes, cx);
        }
        self.cursor_moved(true, cx);
    }

    fn select_extend_left(
        &mut self,
        _: &select::ExtendLeft,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.extend(CursorMove::StepBack, cx);
    }

    fn select_extend_right(
        &mut self,
        _: &select::ExtendRight,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.extend(CursorMove::StepForward, cx);
    }

    fn select_extend_up(&mut self, _: &select::ExtendUp, _: &mut Window, cx: &mut Context<Self>) {
        self.extend(CursorMove::SemitoneUp, cx);
    }

    fn select_extend_down(
        &mut self,
        _: &select::ExtendDown,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.extend(CursorMove::SemitoneDown, cx);
    }

    fn select_extend_bar_back(
        &mut self,
        _: &select::ExtendBarBack,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.extend(CursorMove::BarBack, cx);
    }

    fn select_extend_bar_forward(
        &mut self,
        _: &select::ExtendBarForward,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.extend(CursorMove::BarForward, cx);
    }

    fn select_extend_octave_up(
        &mut self,
        _: &select::ExtendOctaveUp,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.extend(CursorMove::OctaveUp, cx);
    }

    fn select_extend_octave_down(
        &mut self,
        _: &select::ExtendOctaveDown,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.extend(CursorMove::OctaveDown, cx);
    }

    /// 현재 클립의 노트 가운데 `pick`이 고른 것을 선택한다. 기준 칸은 지운다.
    fn select_in_current_clip(
        &mut self,
        pick: impl FnOnce(&keyscore_core::Clip, &keyscore_core::MeterMap) -> BTreeSet<Note>,
        cx: &mut Context<Self>,
    ) {
        self.pianoroll.set_anchor(None);
        let picked = self.clip_under_cursor(cx).and_then(|(track_id, clip_id)| {
            let doc = self.document.read(cx);
            let project = doc.project();
            let clip = project.track(track_id)?.clip(clip_id)?;
            Some((track_id, clip_id, pick(clip, project.meter_map())))
        });
        match picked {
            Some((track_id, clip_id, notes)) => {
                self.replace_selection(track_id, clip_id, notes, cx);
            }
            None => self.set_selection(Selection::default(), cx),
        }
    }

    /// `b`: 커서가 든 마디의 노트(5.3, 5.7).
    fn select_bar(&mut self, _: &select::Bar, _: &mut Window, cx: &mut Context<Self>) {
        let at = self.pianoroll.cursor().tick;
        self.select_in_current_clip(|clip, meter| sel::bar_notes(clip, meter, at), cx);
    }

    /// `Shift+b`: 클립 전체(5.7).
    fn select_clip(&mut self, _: &select::Clip, _: &mut Window, cx: &mut Context<Self>) {
        self.select_in_current_clip(|clip, _| clip.notes().iter().cloned().collect(), cx);
    }

    /// `Cmd+A`: 피아노롤에서는 클립 안 전체(7.5), 배치 뷰에서는 모든 트랙의 클립 전부(S4-T1).
    ///
    /// 입력란에 포커스가 있으면 글자 전체 선택이다. 표준 키(`cmd-a`)가 입력란의 바인딩보다 우선하므로 여기서
    /// 전파를 이어 입력란 바인딩이 실행되게 한다(KM-14의 undo와 같은 태도).
    fn select_all(&mut self, _: &select::All, window: &mut Window, cx: &mut Context<Self>) {
        if Self::text_input_focused(window) {
            cx.propagate();
            return;
        }
        match self.mode_state().view() {
            View::PianoRoll => {
                self.select_in_current_clip(|clip, _| clip.notes().iter().cloned().collect(), cx);
            }
            View::Arrangement => {
                let mut selection = crate::arrangement::ClipSelection::default();
                selection.set_all(self.document.read(cx).project());
                self.set_clip_selection(selection, cx);
            }
        }
    }

    /// `Esc`(`Normal > Selection`): 선택 해제. 커서·뷰는 그대로다(A13). 두 뷰의 선택을 모두 비운다.
    fn select_clear(&mut self, _: &select::Clear, _: &mut Window, cx: &mut Context<Self>) {
        self.pianoroll.set_anchor(None);
        self.arrangement
            .set_selection(crate::arrangement::ClipSelection::default());
        self.arrangement.set_extend(None);
        self.arrangement.set_visual(None);
        self.set_selection(Selection::default(), cx);
    }

    // ---------- Alt 조작 ----------

    /// 선택(없으면 커서 노트)에 `op`를 적용한다. 같은 조작의 연속은 undo 한 단위다(5.7).
    ///
    /// 선택이 가리키는 (트랙, 클립)이 커서의 현재 클립이 아니면 거부한다. 그 노트는 흐리게 그려지거나 화면에
    /// 없고 5.3은 「앞뒤 클립의 노트는 … 편집은 되지 않는다」다(리뷰 1 지적 1). 선택 자체는 남는다(5.11의
    /// 「선택을 유지한 채 다음 트랙」 흐름, `Esc`로 비운다).
    pub(crate) fn apply_note_op(&mut self, op: NoteOp, cx: &mut Context<Self>) {
        let selection = self.pianoroll.selection();
        let (track_id, clip_id, notes, on_cursor_note) = if selection.is_empty() {
            let Some((t, c, n)) = self.note_under_cursor(cx) else {
                self.say("커서 위에 노트가 없다(선택하거나 노트 위로 간다)", cx);
                return;
            };
            (t, c, vec![n], true)
        } else {
            let (Some(t), Some(c)) = (selection.track(), selection.clip()) else {
                return;
            };
            if self.clip_under_cursor(cx) != Some((t, c)) {
                self.say(
                    format!(
                        "{}: 선택이 현재 클립에 없다(Shift+p·Cmd+←로 그 클립에 돌아가거나 Esc로 선택을 비운다)",
                        op.label()
                    ),
                    cx,
                );
                return;
            }
            (t, c, selection.notes().cloned().collect(), false)
        };
        let step = self.pianoroll.step_ticks();
        let planned = {
            let doc = self.document.read(cx);
            plan_note_op(doc.project(), track_id, clip_id, &notes, op, step)
        };
        let planned = match planned {
            Ok(Some(p)) => p,
            Ok(None) => {
                self.say(
                    format!("{}: 바뀌는 노트가 없다(한 스텝 이하)", op.label()),
                    cx,
                );
                return;
            }
            Err(e) => {
                self.say(format!("{}: {e}", op.label()), cx);
                return;
            }
        };
        let key = op.coalesce_key();
        let result = self.document.update(cx, |doc, cx| {
            let r = doc.apply_coalesced(planned.edits, key);
            if r.is_ok() {
                cx.notify();
            }
            r
        });
        if let Err(e) = result {
            self.say(format!("{}: {e}", op.label()), cx);
            return;
        }
        self.remember_edit(crate::note_ops::LastEdit::Op(op));
        if on_cursor_note {
            if let Some((from, to)) = planned.moved.first() {
                self.follow_cursor_note(track_id, clip_id, from, to, cx);
            }
        } else {
            if let Some((from, to)) = planned.moved.first() {
                self.shift_anchor(from, to);
            }
            // 바뀐 노트는 새 값으로, 그대로 둔 노트(한 스텝 이하 줄이기)는 그대로 선택에 남긴다(리뷰 2 지적 4)
            let mut selected: BTreeSet<Note> = notes
                .iter()
                .filter(|n| !planned.moved.iter().any(|(from, _)| from == *n))
                .cloned()
                .collect();
            selected.extend(planned.moved.into_iter().map(|(_, to)| to));
            self.replace_selection(track_id, clip_id, selected, cx);
        }
        cx.notify();
    }

    /// 선택 없이 커서 노트에 조작한 뒤: 커서가 노트를 따라간다(연타가 같은 노트에 계속 적용되도록). 선택은 생기지
    /// 않는다. 길이를 줄여 커서가 노트 밖에 남으면 노트 안(끝 직전)으로 당긴다(리뷰 1 지적 3).
    pub(crate) fn follow_cursor_note(
        &mut self,
        track_id: TrackId,
        clip_id: ClipId,
        from: &Note,
        to: &Note,
        cx: &mut Context<Self>,
    ) {
        let clip_start = {
            let doc = self.document.read(cx);
            doc.project()
                .track(track_id)
                .and_then(|t| t.clip(clip_id))
                .map_or(0, |c| c.start().get())
        };
        let cursor = self.pianoroll.cursor();
        let step = i128::from(self.pianoroll.step_ticks().max(1));
        let delta = i128::from(to.start().get()) - i128::from(from.start().get());
        let moved_tick = i128::from(cursor.tick.get()) + delta;
        let abs_start = i128::from(clip_start) + i128::from(to.start().get());
        let abs_last = i128::from(clip_start) + i128::from(to.end()) - 1;
        // 노트 밖에 남으면 한 스텝씩 물러나 노트 안으로(커서의 스텝 격자를 지킨다, 리뷰 2 지적 3). 그래도 시작
        // 앞이면 시작으로.
        let tick = if moved_tick > abs_last {
            let steps = (moved_tick - abs_last + step - 1) / step;
            (moved_tick - steps * step).max(abs_start)
        } else {
            moved_tick.max(abs_start)
        };
        let new_cursor = Cursor {
            tick: Tick::new(u64::try_from(tick.max(0)).unwrap_or(u64::MAX)),
            pitch: to.pitch(),
        };
        if new_cursor != cursor {
            self.pianoroll.set_cursor(new_cursor);
            self.cursor_moved(false, cx);
        }
    }

    /// 선택에 조작한 뒤: 기준 칸도 노트와 함께 옮긴다. 그대로 두면 다음 `Shift+이동`이 낡은 직사각형으로 다시
    /// 계산해 방금 옮긴 노트를 선택에서 떨어뜨린다(리뷰 1 지적 4).
    fn shift_anchor(&mut self, from: &Note, to: &Note) {
        let Some(anchor) = self.pianoroll.anchor() else {
            return;
        };
        let dt = i128::from(to.start().get()) - i128::from(from.start().get());
        let dp = i16::from(to.pitch().get()) - i16::from(from.pitch().get());
        let tick = (i128::from(anchor.tick.get()) + dt).max(0);
        let pitch = (i16::from(anchor.pitch.get()) + dp).clamp(0, 127);
        let moved = Cursor {
            tick: Tick::new(u64::try_from(tick).unwrap_or(u64::MAX)),
            pitch: u8::try_from(pitch)
                .ok()
                .and_then(|p| keyscore_core::Pitch::new(p).ok())
                .unwrap_or(anchor.pitch),
        };
        self.pianoroll.set_anchor(Some(moved));
    }

    fn note_nudge_earlier(
        &mut self,
        _: &note::NudgeEarlier,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_note_op(NoteOp::NudgeEarlier, cx);
    }

    fn note_nudge_later(&mut self, _: &note::NudgeLater, _: &mut Window, cx: &mut Context<Self>) {
        self.apply_note_op(NoteOp::NudgeLater, cx);
    }

    fn note_nudge_bar_earlier(
        &mut self,
        _: &note::NudgeBarEarlier,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_note_op(NoteOp::NudgeBarEarlier, cx);
    }

    fn note_nudge_bar_later(
        &mut self,
        _: &note::NudgeBarLater,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_note_op(NoteOp::NudgeBarLater, cx);
    }

    fn note_transpose_up(&mut self, _: &note::TransposeUp, _: &mut Window, cx: &mut Context<Self>) {
        self.apply_note_op(NoteOp::TransposeUp, cx);
    }

    fn note_transpose_down(
        &mut self,
        _: &note::TransposeDown,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_note_op(NoteOp::TransposeDown, cx);
    }

    fn note_octave_up(&mut self, _: &note::OctaveUp, _: &mut Window, cx: &mut Context<Self>) {
        self.apply_note_op(NoteOp::OctaveUp, cx);
    }

    fn note_octave_down(&mut self, _: &note::OctaveDown, _: &mut Window, cx: &mut Context<Self>) {
        self.apply_note_op(NoteOp::OctaveDown, cx);
    }

    fn note_lengthen(&mut self, _: &note::Lengthen, _: &mut Window, cx: &mut Context<Self>) {
        self.apply_note_op(NoteOp::Lengthen, cx);
    }

    fn note_shorten(&mut self, _: &note::Shorten, _: &mut Window, cx: &mut Context<Self>) {
        self.apply_note_op(NoteOp::Shorten, cx);
    }

    // ---------- 노트·클립 단위 이동 ----------

    // 노트·클립 단위 이동은 모두 vim 모션의 공통 길(`run_motion`, S3-T3c)을 거친다. 카운트와 오퍼레이터 대기를
    // 거기서 처리한다.

    fn cursor_next_note(
        &mut self,
        _: &cursor::NextNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run_motion(Motion::NextNote, window, cx);
    }

    fn cursor_prev_note(
        &mut self,
        _: &cursor::PrevNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run_motion(Motion::PrevNote, window, cx);
    }

    fn cursor_next_clip(
        &mut self,
        _: &cursor::NextClip,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run_motion(Motion::NextClip, window, cx);
    }

    fn cursor_prev_clip(
        &mut self,
        _: &cursor::PrevClip,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run_motion(Motion::PrevClip, window, cx);
    }

    fn cursor_clip_start(
        &mut self,
        _: &cursor::ClipStart,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run_motion(Motion::ClipStart, window, cx);
    }

    fn cursor_clip_end(
        &mut self,
        _: &cursor::ClipEnd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run_motion(Motion::ClipEnd, window, cx);
    }

    fn cursor_next_same_pitch(
        &mut self,
        _: &cursor::NextSamePitch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run_find(FindDirection::Forward, true, window, cx);
    }

    fn cursor_prev_same_pitch(
        &mut self,
        _: &cursor::PrevSamePitch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.run_find(FindDirection::Backward, true, window, cx);
    }

    fn cursor_repeat_find(
        &mut self,
        _: &cursor::RepeatFind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(direction) = self.pianoroll.last_find() {
            self.run_find(direction, false, window, cx);
        } else {
            // 탐색 기록이 없으면 이동도 오퍼레이터도 없다
            self.clear_operator(cx);
        }
    }

    fn cursor_repeat_find_reverse(
        &mut self,
        _: &cursor::RepeatFindReverse,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(direction) = self.pianoroll.last_find() {
            let reverse = match direction {
                FindDirection::Forward => FindDirection::Backward,
                FindDirection::Backward => FindDirection::Forward,
            };
            self.run_find(reverse, false, window, cx);
        } else {
            self.clear_operator(cx);
        }
    }

    // ---------- 마크 ----------

    /// 마크 이름: a–z 한 글자.
    fn mark_name(name: &str) -> Option<char> {
        let mut chars = name.trim().chars();
        let c = chars.next()?.to_ascii_lowercase();
        (chars.next().is_none() && MARK_NAMES.contains(c)).then_some(c)
    }

    fn cursor_set_mark(
        &mut self,
        action: &cursor::SetMark,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(name) = Self::mark_name(&action.0) else {
            self.say(format!("마크 이름은 a–z 한 글자다: {}", action.0), cx);
            return;
        };
        let Some(track) = self.current_track() else {
            self.say("마크를 둘 트랙이 없다", cx);
            return;
        };
        self.pianoroll.set_mark(
            name,
            Mark {
                track,
                cursor: self.pianoroll.cursor(),
            },
        );
        self.say(format!("마크 {name}: {}", self.describe_cursor(cx)), cx);
    }

    fn cursor_jump_mark(
        &mut self,
        action: &cursor::JumpMark,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(name) = Self::mark_name(&action.0) else {
            self.say(format!("마크 이름은 a–z 한 글자다: {}", action.0), cx);
            return;
        };
        let Some(mark) = self.pianoroll.mark(name) else {
            self.say(format!("마크 {name}가 없다"), cx);
            return;
        };
        let exists = self.document.read(cx).project().track(mark.track).is_some();
        if !exists {
            self.say(format!("마크 {name}의 트랙이 없다"), cx);
            return;
        }
        if self.current_track() != Some(mark.track) {
            self.set_current_track(Some(mark.track), cx);
        }
        self.jump_cursor(mark.cursor, cx);
    }

    /// 상태줄용 커서 자리: 「마디.박 음이름」.
    fn describe_cursor(&self, cx: &Context<Self>) -> String {
        let c = self.pianoroll.cursor();
        let pos = self
            .document
            .read(cx)
            .project()
            .meter_map()
            .position(c.tick);
        format!(
            "{}.{} {}",
            pos.bar() + 1,
            pos.beat() + 1,
            pitch_name(c.pitch)
        )
    }

    /// 피아노롤 우클릭 메뉴(UI-11, 결정 `2026-10-17-vim-marks-visible-ui` a): 마크 설정·마크로 이동.
    /// 우클릭한 칸으로 커서를 옮긴다(MS-5와 같은 규칙).
    pub(crate) fn open_piano_roll_menu(
        &mut self,
        cell: Cursor,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.seal_history(cx);
        // 왼쪽 클릭과 같이 오퍼레이터 대기를 끝낸다(S3-T3c)
        self.clear_operator(cx);
        self.jump_cursor(cell, cx);
        self.open_popup_with(
            PopupKind::PianoRollMenu,
            at,
            window,
            cx,
            |menu, window, cx| {
                menu.submenu("마크 설정", window, cx, |menu, _, _| {
                    MARK_NAMES.chars().fold(menu, |menu, c| {
                        let name = c.to_string();
                        menu.item(PopupMenuItem::new(name.clone()).on_click(
                            move |_, window, cx| {
                                run_action(Box::new(cursor::SetMark(name.clone())), window, cx);
                            },
                        ))
                    })
                })
                .submenu("마크로 이동", window, cx, |menu, _, _| {
                    MARK_NAMES.chars().fold(menu, |menu, c| {
                        let name = c.to_string();
                        menu.item(PopupMenuItem::new(name.clone()).on_click(
                            move |_, window, cx| {
                                run_action(Box::new(cursor::JumpMark(name.clone())), window, cx);
                            },
                        ))
                    })
                })
            },
        );
    }

    // ---------- 미리듣기 ----------

    /// 설정 「이동 시 미리듣기」가 켜져 있으면 커서 위 노트를 들려준다(PRE-1). 실패는 이동마다 상태줄을 덮지
    /// 않게 창마다 한 번만 알린다(리뷰 1 제안 11).
    fn preview_cursor_note(&mut self, cx: &mut Context<Self>) {
        let settings = AppSettings::get(cx).preview.clone();
        if !settings.on_move {
            return;
        }
        let Some((track_id, _, note)) = self.note_under_cursor(cx) else {
            return;
        };
        self.preview_note(track_id, note.pitch(), note.velocity(), cx);
    }

    /// `track_id`의 포트·채널로 미리듣기(PRE-1, 설정 길이). 설정 「이동 시 미리듣기」는 부르는 쪽이 본다.
    /// 마우스 드래그(MS-4)도 이 길을 쓴다.
    pub(crate) fn preview_note(
        &mut self,
        track_id: keyscore_core::TrackId,
        pitch: keyscore_core::Pitch,
        velocity: keyscore_core::Velocity,
        cx: &mut Context<Self>,
    ) {
        let settings = AppSettings::get(cx).preview.clone();
        let Some(track) = self.document.read(cx).project().track(track_id).cloned() else {
            return;
        };
        let result = self.sound_note(
            &track,
            pitch,
            velocity,
            settings.length(),
            crate::preview::Purpose::Preview,
            cx,
        );
        if let Some(message) = result.failure("미리듣기")
            && !self.preview_notice_shown
        {
            self.preview_notice_shown = true;
            self.say(format!("{message}(이 알림은 창마다 한 번만)"), cx);
        }
    }

    /// `note::Audition`(vim `enter`, 팔레트): 커서 노트를 설정과 무관하게 들려준다.
    fn note_audition(&mut self, _: &note::Audition, _: &mut Window, cx: &mut Context<Self>) {
        let Some((track_id, _, note)) = self.note_under_cursor(cx) else {
            self.say("커서 위에 노트가 없다", cx);
            return;
        };
        let Some(track) = self.document.read(cx).project().track(track_id).cloned() else {
            return;
        };
        let length = AppSettings::get(cx).preview.length();
        let result = self.sound_note(
            &track,
            note.pitch(),
            note.velocity(),
            length,
            crate::preview::Purpose::Preview,
            cx,
        );
        if let Some(message) = result.failure("미리듣기") {
            self.say(message, cx);
        }
    }

    /// 선택·조작·탐색·마크 처리기를 단다(`piano_roll_handlers`에서).
    pub(crate) fn selection_handlers(
        element: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        element
            .on_action(cx.listener(Self::select_extend_left))
            .on_action(cx.listener(Self::select_extend_right))
            .on_action(cx.listener(Self::select_extend_up))
            .on_action(cx.listener(Self::select_extend_down))
            .on_action(cx.listener(Self::select_extend_bar_back))
            .on_action(cx.listener(Self::select_extend_bar_forward))
            .on_action(cx.listener(Self::select_extend_octave_up))
            .on_action(cx.listener(Self::select_extend_octave_down))
            .on_action(cx.listener(Self::select_bar))
            .on_action(cx.listener(Self::select_clip))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::select_clear))
            .on_action(cx.listener(Self::note_nudge_earlier))
            .on_action(cx.listener(Self::note_nudge_later))
            .on_action(cx.listener(Self::note_nudge_bar_earlier))
            .on_action(cx.listener(Self::note_nudge_bar_later))
            .on_action(cx.listener(Self::note_transpose_up))
            .on_action(cx.listener(Self::note_transpose_down))
            .on_action(cx.listener(Self::note_octave_up))
            .on_action(cx.listener(Self::note_octave_down))
            .on_action(cx.listener(Self::note_lengthen))
            .on_action(cx.listener(Self::note_shorten))
            .on_action(cx.listener(Self::cursor_next_note))
            .on_action(cx.listener(Self::cursor_prev_note))
            .on_action(cx.listener(Self::cursor_next_clip))
            .on_action(cx.listener(Self::cursor_prev_clip))
            .on_action(cx.listener(Self::cursor_clip_start))
            .on_action(cx.listener(Self::cursor_clip_end))
            .on_action(cx.listener(Self::cursor_next_same_pitch))
            .on_action(cx.listener(Self::cursor_prev_same_pitch))
            .on_action(cx.listener(Self::cursor_repeat_find))
            .on_action(cx.listener(Self::cursor_repeat_find_reverse))
            .on_action(cx.listener(Self::cursor_set_mark))
            .on_action(cx.listener(Self::cursor_jump_mark))
            .on_action(cx.listener(Self::note_audition))
    }
}
