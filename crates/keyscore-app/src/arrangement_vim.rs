//! 배치 뷰의 vim 오퍼레이터·텍스트 객체·비주얼(S4-T2d, REQ 5.8.1). 키 가로채기·대기·카운트는 피아노롤과 같은
//! `vim.rs`의 길을 쓰고, 여기서는 대상 클립을 고르고 적용한다. 계산은 `arrangement::vim`(순수), 규칙은 결정
//! `docs/decisions/2026-12-11-s4-t2-clip-operations.md` 6절.

use gpui_kit::{Context, Window};
use keyscore_core::arrange::{self, ClipRef};

use crate::arrangement::ClipSelection;
use crate::arrangement::vim::{motion_clips, object_clips, visual_clips};
use crate::mode::{Mode, ModeEvent};
use crate::note_ops::LastEdit;
use crate::pianoroll::vim::{Operator, Reach, TextObject, VisualKind};
use crate::vim::OperatorTarget;
use crate::window::ProjectWindow;

/// 클립에 맞지 않는 텍스트 객체의 알림(6절 5).
const INNER_NOTE_MESSAGE: &str =
    "i n(노트)은 피아노롤의 객체다. 배치 뷰는 a c(커서 클립)·i b(커서 마디의 클립)를 쓴다";

impl ProjectWindow {
    // ---------- 오퍼레이터 ----------

    /// 대상 클립과 커서를 옮길 앞쪽 틱. 대상을 못 고르면 알리고 `None`(대기는 이미 끝났다).
    fn clip_operator_targets(
        &mut self,
        op: Operator,
        target: OperatorTarget,
        cx: &mut Context<Self>,
    ) -> Option<(Vec<ClipRef>, Option<u64>)> {
        let label = op.label();
        if target == OperatorTarget::Selection {
            // 선택도 커서 클립도 없는 자리의 `c c`는 지울 것 없이 Step으로 간다(피아노롤과 같다)
            if op == Operator::Change
                && self.arrangement.selection().is_empty()
                && self.clip_under_cursor(cx).is_none()
            {
                return Some((Vec::new(), None));
            }
            return self.clip_targets(label, cx).map(|t| (t, None));
        }
        let Some(track) = self.current_track() else {
            self.say(format!("{label}: 트랙이 없다"), cx);
            return None;
        };
        let from = self.pianoroll.cursor().tick;
        match target {
            OperatorTarget::Motion { motion, count } => {
                if motion.reach() == Reach::Pitch {
                    self.say("오퍼레이터를 취소했다(음높이 이동은 범위가 없다)", cx);
                    return None;
                }
                let Some(to) = self.motion_destination(motion, count, cx) else {
                    self.say(format!("{label}: 대상이 없다"), cx);
                    return None;
                };
                let clips = motion_clips(
                    self.project_snapshot(cx),
                    track,
                    from,
                    to.tick,
                    motion.reach(),
                );
                Some((clips, Some(from.min(to.tick).get())))
            }
            OperatorTarget::Object(obj) => {
                let Some(clips) = object_clips(self.project_snapshot(cx), track, from, obj) else {
                    self.say(INNER_NOTE_MESSAGE, cx);
                    return None;
                };
                Some((clips, None))
            }
            OperatorTarget::Selection => unreachable!("위에서 돌려줬다"),
        }
    }

    /// 대상 가운데 가장 이른 클립 시작.
    fn earliest_start(&self, targets: &[ClipRef], cx: &Context<Self>) -> Option<u64> {
        let project = self.project_snapshot(cx);
        targets
            .iter()
            .filter_map(|&(t, c)| Some(project.track(t)?.clip(c)?.start().get()))
            .min()
    }

    /// 배치 뷰의 오퍼레이터(6절 2–4). 성공하면 참.
    pub(crate) fn apply_clip_operator(
        &mut self,
        op: Operator,
        target: OperatorTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.vim.pending = None;
        let was_visual = self.arrangement.visual().is_some();
        // 대상을 못 고르면 선택과 비주얼은 그대로 둔다(피아노롤과 같다)
        let Some((targets, front)) = self.clip_operator_targets(op, target, cx) else {
            cx.notify();
            return false;
        };
        let label = op.label();
        if targets.is_empty() && op != Operator::Change {
            let what = if op == Operator::Delete {
                "지울"
            } else {
                "복사할"
            };
            self.say(format!("{label}: {what} 클립이 없다"), cx);
            if was_visual {
                self.end_arrangement_visual(cx);
            }
            cx.notify();
            return false;
        }
        let earliest = self.earliest_start(&targets, cx);
        match op {
            Operator::Yank => {
                self.copy_clip_refs(&targets, cx);
                if was_visual {
                    self.end_arrangement_visual(cx);
                }
            }
            Operator::Delete | Operator::Change => {
                if !targets.is_empty() {
                    let plan = arrange::plan_delete(self.project_snapshot(cx), &targets);
                    if !self.apply_plan(label, plan, None, cx) {
                        return false;
                    }
                }
                self.arrangement.set_visual(None);
                self.set_clip_selection(ClipSelection::default(), cx);
                self.remember_edit(LastEdit::ClipOperator { op, target });
            }
        }
        // 커서는 범위의 앞으로(뒤로 간 모션이면 목적지). `c`는 선택·객체여도 가장 이른 클립 시작에서 입력한다.
        let to = match (op, front) {
            (_, Some(front)) => Some(front),
            (Operator::Change, None) => earliest,
            _ => None,
        };
        if let Some(to) = to
            && to != self.pianoroll.cursor().tick.get()
        {
            self.put_cursor(to, cx);
        }
        if op == Operator::Change {
            self.apply_mode_event(ModeEvent::Enter(Mode::Step), window, cx);
        }
        cx.notify();
        true
    }

    // ---------- 비주얼 ----------

    /// `v` `V` `Ctrl+v`(배치 뷰): 시작, 종류 바꾸기, 같은 키면 끝(6절 6).
    pub(crate) fn toggle_arrangement_visual(&mut self, kind: VisualKind, cx: &mut Context<Self>) {
        self.vim.pending = None;
        match self.arrangement.visual() {
            Some((current, _)) if current == kind => {
                self.end_arrangement_visual(cx);
                return;
            }
            Some((_, anchor)) => self.arrangement.set_visual(Some((kind, anchor))),
            None => {
                let Some(spot) = self.spot() else {
                    self.say("비주얼 선택: 트랙이 없다", cx);
                    return;
                };
                self.arrangement.set_visual(Some((kind, spot)));
            }
        }
        // `Shift+이동`의 기준 칸과 섞이지 않는다
        self.arrangement.set_extend(None);
        self.recompute_arrangement_visual(cx);
        cx.notify();
    }

    /// 클립 키가 비주얼 선택에 작용할 때: 비주얼만 끝내고 선택은 남긴다(vim에서 비주얼 중 편집 뒤 Normal로 돌아오는
    /// 것과 같다). 그대로 두면 커서가 클립을 따라갈 때(`Alt+l`) 낡은 기준 칸으로 선택이 다시 계산된다.
    pub(crate) fn settle_arrangement_visual(&mut self, cx: &mut Context<Self>) {
        if self.arrangement.visual().is_some() {
            self.arrangement.set_visual(None);
            self.sync_selection_mode(cx);
            cx.notify();
        }
    }

    /// 배치 뷰 비주얼을 끝내고 선택을 비운다.
    pub(crate) fn end_arrangement_visual(&mut self, cx: &mut Context<Self>) {
        self.arrangement.set_visual(None);
        self.set_clip_selection(ClipSelection::default(), cx);
    }

    /// 비주얼 중: 기준 칸 ↔ 커서 칸으로 선택을 다시 계산한다. 기준 트랙이 사라졌으면(undo 등) 비주얼을 끝낸다.
    pub(crate) fn recompute_arrangement_visual(&mut self, cx: &mut Context<Self>) {
        let Some((kind, anchor)) = self.arrangement.visual() else {
            return;
        };
        // 커서 칸으로 다시 계산하면 텍스트 객체의 고정은 풀린다
        self.arrangement.set_visual_pinned(false);
        let picked = self.spot().and_then(|here| {
            let project = self.project_snapshot(cx);
            let a = project.track_index(anchor.0)?;
            let b = project.track_index(here.0)?;
            Some(visual_clips(project, (a, anchor.1), (b, here.1), kind))
        });
        match picked {
            Some(selection) => {
                self.arrangement.set_selection(selection);
                self.sync_selection_mode(cx);
                cx.notify();
            }
            None => self.end_arrangement_visual(cx),
        }
    }

    /// 비주얼 중의 텍스트 객체: 선택을 그 클립으로(비주얼은 이어진다, 피아노롤과 같다).
    pub(crate) fn arrangement_visual_object(&mut self, obj: TextObject, cx: &mut Context<Self>) {
        let Some(track) = self.current_track() else {
            return;
        };
        let tick = self.pianoroll.cursor().tick;
        let Some(clips) = object_clips(self.project_snapshot(cx), track, tick, obj) else {
            self.say(INNER_NOTE_MESSAGE, cx);
            return;
        };
        let mut selection = ClipSelection::default();
        for (t, c) in clips {
            selection.insert(t, c);
        }
        self.arrangement.set_selection(selection);
        self.arrangement.set_visual_pinned(true);
        self.sync_selection_mode(cx);
        cx.notify();
    }
}
