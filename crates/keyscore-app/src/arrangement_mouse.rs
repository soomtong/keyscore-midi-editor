//! 배치 뷰 마우스 선택(S4-T4a), REQ 7.4 「배치 뷰 (클립)」 열. 규칙은 `docs/decisions/2026-12-15-s4-t4-clip-mouse.md`
//! 2–3절, 구현 단위는 `docs/reports/s4-t4a/plan.md`.
//!
//! 마우스는 키 조작과 같은 클립 선택(`ClipSelection`, 모드 FSM)과 같은 처리기(`clip::Open`)를 쓴다. 여기에는 누른
//! 자리를 그 상태로 바꾸는 일만 있다. 피아노롤(`pianoroll_mouse`)과 같은 구조다.

use gpui_kit::{Context, Modifiers, Window};
use keyscore_core::arrange::ClipRef;
use keyscore_core::{Clip, ClipId, Edit, Tick, TrackId};

use crate::actions::clip;
use crate::arrangement::ClipSelection;
use crate::arrangement::element::Press;
use crate::arrangement::mouse::{self as m, Gesture};
use crate::dispatch::run_action;
use crate::mode::{Mode, View};
use crate::pianoroll::tick_u;
use crate::window::ProjectWindow;

impl ProjectWindow {
    /// 배치 뷰 마우스 편집을 하는가: Normal 모드의 배치 뷰이고 트랙이 있다(결정 2절 1).
    fn clip_mouse_edits(&self) -> bool {
        self.mode_state().mode() == Mode::Normal
            && self.mode_state().view() == View::Arrangement
            && self.current_track().is_some()
    }

    /// 진행 중 조작. 마우스 편집을 할 수 없는 자리(다른 모드·뷰, 트랙 없음)면 조작을 버리고 `None`이다. 뗌은
    /// 배치 뷰를 떠난 뒤 오지 않을 수 있어 끌기·뗌·`Esc` 모두 여기서 확인한다(피아노롤과 같다).
    fn live_clip_gesture(&mut self) -> Option<Gesture> {
        if !self.clip_mouse_edits() {
            self.arrangement.drop_gesture();
            return None;
        }
        self.arrangement.inner().borrow().gesture.clone()
    }

    fn set_clip_gesture(&self, gesture: Option<Gesture>) {
        self.arrangement.inner().borrow_mut().gesture = gesture;
    }

    /// 새 조작이 시작되는 문서 판을 기억한다(누름마다).
    fn mark_gesture_revision(&self, cx: &Context<Self>) {
        let revision = self.document.read(cx).revision();
        self.arrangement.inner().borrow_mut().gesture_revision = Some(revision);
    }

    /// 진행 중 마우스 조작을 취소한다. `restore`면 러버밴드가 누르기 전 선택으로 돌아간다(`Esc`). 문서가 바뀌어
    /// 취소할 때는 바뀐 문서에 맞춘 선택을 그대로 둔다. 취소했으면 참.
    pub(crate) fn cancel_arrangement_gesture(
        &mut self,
        restore: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.live_clip_gesture().is_none() {
            return false;
        }
        let gesture = {
            let mut inner = self.arrangement.inner().borrow_mut();
            match inner.gesture.take() {
                Some(g) if g.is_live() => {
                    inner.gesture = Some(Gesture::Cancelled);
                    g
                }
                other => {
                    inner.gesture = other;
                    return false;
                }
            }
        };
        if restore && let Gesture::Band { before, .. } = gesture {
            self.set_clip_selection(before, cx);
        }
        cx.notify();
        true
    }

    /// 왼쪽 단추 누름.
    pub(crate) fn arrangement_press(
        &mut self,
        press: &Press,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // 새 누름은 남은 조작을 버린다(뗌을 놓친 경우)
        self.set_clip_gesture(None);
        self.mark_gesture_revision(cx);
        let vp = self.arrangement.viewport();
        let inside = (0.0..vp.width).contains(&press.x) && (0.0..vp.height).contains(&press.y);
        if !inside {
            return;
        }
        if !self.clip_mouse_edits() {
            if let Some(cell) = press.cell {
                self.arrangement_move_to_cell(cell, cx);
            }
            return;
        }
        let origin = (press.x, press.y);
        let mods = press.modifiers;
        let anchor = m::anchor_at(&vp, origin);
        let Some(cell) = press.cell else {
            // 트랙 아래 빈 자리: 커서는 그대로, 끌면 러버밴드(결정 2절 7)
            self.leave_key_state(cx);
            self.set_clip_gesture(Some(Gesture::Empty {
                origin,
                anchor,
                add: mods.platform,
                before: self.arrangement.selection(),
            }));
            cx.notify();
            return;
        };
        // 누름은 뷰포트를 움직이지 않는다: 누른 자리는 보이고 있고, 커서 따라가기가 스크롤하면 포인터 아래 내용이
        // 바뀌어 더블클릭의 두 번째 누름이 다른 곳에 떨어진다(S4-T4a 리뷰 2 지적 1, 마우스 줌과 같은 태도)
        let scroll = self.arrangement.scroll_position();
        self.arrangement_move_to_cell(cell, cx);
        let Some(track) = self.current_track() else {
            return;
        };
        // 「클립 위」는 스텝으로 내리기 전 틱으로 본다(결정 2절 6)
        let tick = Tick::new(tick_u(anchor.tick));
        let hit = self
            .document
            .read(cx)
            .project()
            .track(track)
            .and_then(|t| m::clip_at(t, tick))
            .map(|id| (track, id));
        // 커서 칸은 스텝으로 내린 틱이라 시작이 스텝에 맞지 않는 클립을 누르면 앞 클립(또는 틈)에 떨어진다. 커서는
        // 누른 클립 안에 와야 한다(MS-5, 더블클릭이 그 클립을 연다, S4-T4a 리뷰 1 지적 1).
        if let Some((_, id)) = hit {
            let start = self
                .document
                .read(cx)
                .project()
                .track(track)
                .and_then(|t| t.clip(id))
                .map(|c| c.start().get());
            if let Some(start) = start.filter(|&s| s > cell.1.get()) {
                self.put_cursor(start, cx);
            }
        }
        self.arrangement.set_scroll_position(scroll);
        // `Cmd`·`Shift`를 쥔 빠른 두 번째 누름은 넣기·빼기·넓히기다(S4-T4a 리뷰 1 제안 4)
        if press.click_count == 2 && !mods.platform && !mods.shift {
            match hit {
                // 커서는 이미 그 클립 안이다. 뷰 전환은 키 `Enter`처럼 선택을 비운다(결정 3절 6).
                Some(_) => {
                    // 키 `Enter`와 같은 처리기. 창 엔티티를 빌린 채 디스패치하면 재진입이라 미룬다.
                    window.defer(cx, |window, cx| {
                        run_action(Box::new(clip::Open), window, cx);
                    });
                }
                None => self.create_clip_at(track, tick, cx),
            }
            cx.notify();
            return;
        }
        let gesture = match hit {
            Some(r) => {
                let mut collapse = None;
                if mods.platform {
                    self.toggle_clip(r, cx);
                } else if mods.shift {
                    self.extend_clips(track, Some(r.1), tick, cx);
                } else if self.arrangement.selection().contains(r.0, r.1) {
                    collapse = Some(r);
                } else {
                    self.click_clip(r, cx);
                }
                Some(Gesture::Clip { origin, collapse })
            }
            // 넓힐 기준이 그 트랙에 없으면 보통 빈 곳 누름이다: 뗄 때 비우고 끌면 러버밴드(리뷰 1 제안 5)
            None if mods.shift && self.extend_clips(track, None, tick, cx) => None,
            None => Some(Gesture::Empty {
                origin,
                anchor,
                add: mods.platform,
                before: self.arrangement.selection(),
            }),
        };
        self.set_clip_gesture(gesture);
        cx.notify();
    }

    /// 칸 누름의 키 쪽 뒤처리: 되돌리기 묶음을 끊고 오퍼레이터 대기·비주얼을 끝낸다(결정 2절 3).
    fn leave_key_state(&mut self, cx: &mut Context<Self>) {
        // 클릭은 키 입력이 아니므로 되돌리기 묶음을 여기서 끊는다(5.7 「다른 키가 끼면」)
        self.seal_history(cx);
        self.clear_operator(cx);
        // 칸을 누르면 비주얼이 끝난다(S4-T2 결정 6절 6)
        if self.arrangement.visual().is_some() {
            self.end_arrangement_visual(cx);
        }
    }

    /// 칸을 눌렀을 때: 그 행의 트랙을 현재 트랙으로, 커서 틱을 그 칸으로(S4-T1, MS-5).
    pub(crate) fn arrangement_move_to_cell(
        &mut self,
        (row, tick): (usize, Tick),
        cx: &mut Context<Self>,
    ) {
        self.leave_key_state(cx);
        self.select_track_at(row, cx);
        self.put_cursor(tick.get(), cx);
    }

    /// 왼쪽 단추를 누른 채 움직임.
    pub(crate) fn arrangement_drag(
        &mut self,
        at: (f32, f32),
        _modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) {
        match self.live_clip_gesture() {
            // 끌었으면 떼어도 줄이지 않는다. 끌어 옮기기는 S4-T4b다.
            Some(Gesture::Clip {
                origin,
                collapse: Some(_),
            }) if m::past_threshold(origin, at) => {
                self.set_clip_gesture(Some(Gesture::Clip {
                    origin,
                    collapse: None,
                }));
            }
            Some(Gesture::Empty {
                origin,
                anchor,
                add,
                before,
            }) if m::past_threshold(origin, at) => {
                self.update_clip_band(anchor, at, add, before, cx);
            }
            Some(Gesture::Band {
                anchor,
                add,
                before,
                ..
            }) => self.update_clip_band(anchor, at, add, before, cx),
            _ => {}
        }
    }

    /// 왼쪽 단추 뗌.
    pub(crate) fn arrangement_release(
        &mut self,
        _at: (f32, f32),
        _modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) {
        let gesture = self.live_clip_gesture();
        self.set_clip_gesture(None);
        match gesture {
            Some(Gesture::Clip {
                collapse: Some(r), ..
            }) => self.click_clip(r, cx),
            Some(Gesture::Empty { add: false, .. }) => {
                self.set_clip_selection(ClipSelection::default(), cx);
            }
            Some(Gesture::Band {
                anchor,
                now,
                add,
                before,
            }) => {
                // 마지막 움직임 뒤 스크롤·줌이 있었어도 그린 직사각형과 같은 선택으로 끝낸다
                self.update_clip_band(anchor, now, add, before, cx);
                self.set_clip_gesture(None);
            }
            _ => return,
        }
        cx.notify();
    }

    /// 뷰포트가 바뀐 뒤(휠·핀치, 줌·가운데 키, 커서 따라가기, 트랙 바꾸기 스크롤): 러버밴드면 포인터 자리(`now`)의
    /// 새 내용 위치로 선택을 다시 계산한다. 누른 뒤 문서가 바뀌었으면 다시 계산하지 않고 취소한다(`update_clip_band`).
    pub(crate) fn arrangement_view_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(Gesture::Band {
            anchor,
            now,
            add,
            before,
        }) = self.live_clip_gesture()
        {
            self.update_clip_band(anchor, now, add, before, cx);
        }
        cx.notify();
    }

    /// 러버밴드를 `at`까지로 다시 계산한다(끄는 동안 선택이 바뀐다, MS-1).
    fn update_clip_band(
        &mut self,
        anchor: m::Anchor,
        at: (f32, f32),
        add: bool,
        before: ClipSelection,
        cx: &mut Context<Self>,
    ) {
        // 문서가 바뀌었으면 다시 계산하지 않고 취소한다(선택은 바뀐 문서에 맞춘 그대로, 결정 3절 5). 문서 관찰자보다
        // 키 처리기 안의 커서 이동이 먼저 여기 올 수 있다(리뷰 3 지적 1).
        let revision = self.document.read(cx).revision();
        if self.arrangement.inner().borrow().gesture_revision != Some(revision) {
            self.cancel_arrangement_gesture(false, cx);
            return;
        }
        let vp = self.arrangement.viewport();
        // 그리기 전(크기 0)에는 지금 점의 내용 위치를 알 수 없다
        if vp.width <= 0.0 || vp.height <= 0.0 || vp.row_height <= 0.0 {
            return;
        }
        let mut selection = {
            let project = self.document.read(cx).project();
            let rows = project.tracks().len();
            let now = m::anchor_at(&vp, at);
            m::band_between(anchor, now, rows).map_or_else(ClipSelection::default, |band| {
                m::band_selection(project, band)
            })
        };
        if add {
            for (track, id) in before.iter() {
                selection.insert(track, id);
            }
        }
        self.set_clip_gesture(Some(Gesture::Band {
            anchor,
            now: at,
            add,
            before,
        }));
        self.set_clip_selection(selection, cx);
    }

    /// 클릭: 선택을 그 클립 하나로 하고 「마지막 선택」으로 기억한다.
    fn click_clip(&mut self, r: ClipRef, cx: &mut Context<Self>) {
        self.arrangement.inner().borrow_mut().last_clicked = Some(r);
        let mut selection = ClipSelection::default();
        selection.insert(r.0, r.1);
        self.set_clip_selection(selection, cx);
    }

    /// `Cmd+클릭`: 넣거나 뺀다. 다른 트랙의 선택은 그대로다(결정 3절 3).
    fn toggle_clip(&mut self, r: ClipRef, cx: &mut Context<Self>) {
        let mut selection = self.arrangement.selection();
        if !selection.remove(r.0, r.1) {
            selection.insert(r.0, r.1);
            self.arrangement.inner().borrow_mut().last_clicked = Some(r);
        }
        self.set_clip_selection(selection, cx);
    }

    /// `Shift+클릭`: 같은 트랙에서 기준 클립부터 누른 클립(빈 곳이면 누른 틱 한 틱)까지 걸치는 클립을 더한다
    /// (결정 3절 4). 기준이 없으면 클립 위는 보통 클릭을 하고, 빈 곳은 아무것도 하지 않고 거짓을 돌려준다(호출자가
    /// 보통 빈 곳 누름으로 다룬다).
    fn extend_clips(
        &mut self,
        track: TrackId,
        clicked: Option<ClipId>,
        tick: Tick,
        cx: &mut Context<Self>,
    ) -> bool {
        let mut selection = self.arrangement.selection();
        let last = self.arrangement.inner().borrow().last_clicked;
        let added = {
            let project = self.document.read(cx).project();
            let Some(t) = project.track(track) else {
                return false;
            };
            let span = |id: ClipId| t.clip(id).map(|c| (c.start().get(), c.end()));
            let base = last
                .filter(|&(tr, id)| tr == track && selection.contains(tr, id))
                .map(|(_, id)| id)
                .or_else(|| {
                    selection
                        .iter()
                        .filter(|(tr, _)| *tr == track)
                        .filter_map(|(_, id)| Some((span(id)?.0, id)))
                        .min()
                        .map(|(_, id)| id)
                });
            base.and_then(|base| {
                let (bs, be) = span(base)?;
                let (cs, ce) = match clicked {
                    Some(id) => span(id)?,
                    None => (tick.get(), tick.get().saturating_add(1)),
                };
                Some(m::clips_in_range(t, bs.min(cs), be.max(ce)))
            })
        };
        let Some(added) = added else {
            // 기준이 없으면 보통 클릭과 같다
            if let Some(id) = clicked {
                self.click_clip((track, id), cx);
                return true;
            }
            return false;
        };
        for id in added {
            selection.insert(track, id);
        }
        self.set_clip_selection(selection, cx);
        true
    }

    /// 더블클릭(빈 곳): 누른 틱이 든 마디(이웃이 걸치면 그 안의 빈 구간)에 빈 클립을 만든다(결정 3절 6).
    fn create_clip_at(&mut self, track: TrackId, tick: Tick, cx: &mut Context<Self>) {
        let span = {
            let project = self.document.read(cx).project();
            project
                .track(track)
                .and_then(|t| m::new_clip_span(project.meter_map(), t, tick))
        };
        let Some((start, length)) = span else {
            return;
        };
        let clip = match Clip::new(start, length) {
            Ok(c) => c,
            Err(e) => {
                self.say(format!("클립 만들기: {e}"), cx);
                return;
            }
        };
        let edit = Edit::InsertClip {
            track,
            clip: Box::new(clip),
        };
        if !self.apply_edit("클립 만들기", vec![edit], None, cx) {
            return;
        }
        let made = self
            .document
            .read(cx)
            .project()
            .track(track)
            .and_then(|t| m::clip_at(t, start));
        if let Some(id) = made {
            self.click_clip((track, id), cx);
        }
    }
}
