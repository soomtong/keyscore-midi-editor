//! 배치 뷰의 클립 키(S4-T2c, REQ 5.10·7.5). 대상(선택 클립, 없으면 커서 클립)을 고르고 core `arrange`의 계획을
//! 한 undo 단위로 적용한다. 계획이 실패하면 아무것도 바꾸지 않고 상태줄에 이유를 남긴다. 규칙은 결정
//! `docs/decisions/2026-12-11-s4-t2-clip-operations.md` 4·5절.

use gpui_kit::{Context, Window};
use keyscore_core::arrange::{self, ArrangeError, ClipRef, Placement, TrackChange};
use keyscore_core::{Edit, OutputPort, Project, Tick, TrackId};

use crate::actions::{clip, select};
use crate::arrangement::{ClipSelection, Spot};
use crate::clipboard;
use crate::pianoroll::Cursor;
use crate::window::ProjectWindow;

/// 연속한 같은 키를 undo 하나로 묶는 키. 피아노롤의 `0x5337_00xx`(ops)·`0x5337_01xx`(복제·반복)와 겹치지 않는다.
const COALESCE_NUDGE_EARLIER: u64 = 0x5337_0200;
const COALESCE_NUDGE_LATER: u64 = 0x5337_0201;
const COALESCE_MOVE_UP: u64 = 0x5337_0202;
const COALESCE_MOVE_DOWN: u64 = 0x5337_0203;
const COALESCE_LENGTHEN: u64 = 0x5337_0204;
const COALESCE_SHORTEN: u64 = 0x5337_0205;
const COALESCE_TRIM_START_EARLIER: u64 = 0x5337_0206;
const COALESCE_TRIM_START_LATER: u64 = 0x5337_0207;
/// 복제(`Cmd+D`)와 반복(`r`)은 한 묶음이다(5절 6).
const COALESCE_DUPLICATE: u64 = 0x5337_0208;

/// `edit::*` 처리기가 배치 뷰에서 맡기는 동작.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ClipKey {
    Delete,
    Cut,
    Copy,
    Paste,
    Duplicate,
    Repeat,
    Split,
    Join,
}

impl ProjectWindow {
    /// `edit::*` 처리기의 첫 줄: 배치 뷰면 클립 단위로 처리하고 참. 입력란에 포커스가 있거나 피아노롤이면 거짓
    /// (원래 처리기가 입력란·노트 편집을 맡는다).
    pub(crate) fn clip_key(
        &mut self,
        key: ClipKey,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.in_arrangement() || Self::text_input_focused(window) {
            return false;
        }
        self.settle_arrangement_visual(cx);
        // `clip_targets`와 같은 이유(리뷰 2 지적 2). 대기 중 `y y`(복사)는 원래 대기를 끝내는 키라 결과가 같다.
        self.clear_operator(cx);
        match key {
            ClipKey::Delete => self.clip_delete("지우기", cx),
            ClipKey::Cut => {
                if self.clip_copy(cx) {
                    self.clip_delete("잘라내기", cx);
                }
            }
            ClipKey::Copy => {
                self.clip_copy(cx);
            }
            ClipKey::Paste => self.clip_paste(cx),
            ClipKey::Duplicate => self.clip_duplicate("복제", cx),
            ClipKey::Repeat => self.clip_duplicate("반복", cx),
            ClipKey::Split => self.clip_split(cx),
            ClipKey::Join => self.clip_join(cx),
        }
        true
    }

    // ---------- 대상과 적용 ----------

    /// 대상: 선택이 있으면 선택 전부, 없으면 커서 클립. 둘 다 없으면 알리고 `None`(5절 3).
    pub(crate) fn clip_targets(
        &mut self,
        label: &str,
        cx: &mut Context<Self>,
    ) -> Option<Vec<ClipRef>> {
        // 클립 처리기가 돌면(메뉴·팔레트로 와서 문서를 바꾸지 않거나 거부돼도) 오퍼레이터 대기는 끝난다. 남겨 두면
        // 다음 이동 키가 범위가 되어 클립을 지운다(S4-T2d 리뷰 2 지적 2). 키로는 가로채기가 이미 대기를 끝낸다.
        self.clear_operator(cx);
        let selection = self.arrangement.selection();
        if !selection.is_empty() {
            self.settle_arrangement_visual(cx);
            return Some(selection.iter().collect());
        }
        if let Some(r) = self.clip_under_cursor(cx) {
            self.settle_arrangement_visual(cx);
            return Some(vec![r]);
        }
        self.say(format!("{label}: 커서에 클립이 없다"), cx);
        None
    }

    /// 계획을 적용한다. 계획이 실패하면 알리고 거짓.
    pub(crate) fn apply_plan(
        &mut self,
        label: &str,
        plan: Result<Vec<Edit>, ArrangeError>,
        key: Option<u64>,
        cx: &mut Context<Self>,
    ) -> bool {
        match plan {
            Ok(edits) => self.apply_edit(label, edits, key, cx),
            Err(e) => {
                self.say(format!("{label}: {e}"), cx);
                false
            }
        }
    }

    pub(crate) fn project_snapshot<'a>(&self, cx: &'a Context<Self>) -> &'a Project {
        self.document.read(cx).project()
    }

    /// 클립의 (시작, 끝).
    fn clip_span(&self, r: ClipRef, cx: &Context<Self>) -> Option<(u64, u64)> {
        let c = self.project_snapshot(cx).track(r.0)?.clip(r.1)?;
        Some((c.start().get(), c.end()))
    }

    /// 커서를 `tick`으로 옮기고 배치 뷰 커서 뒤처리를 한다.
    pub(crate) fn put_cursor(&mut self, tick: u64, cx: &mut Context<Self>) {
        let cursor = self.pianoroll.cursor();
        self.pianoroll.set_cursor(Cursor {
            tick: Tick::new(tick),
            ..cursor
        });
        self.arrangement_cursor_moved(cx);
    }

    // ---------- 밀기·트랙 옮기기·트림 ----------

    /// `Alt+h/l`: 같은 차이로 밀고 커서가 커서 클립을 따라간다(5절 2).
    fn clip_nudge(&mut self, later: bool, cx: &mut Context<Self>) {
        let Some(targets) = self.clip_targets("클립 밀기", cx) else {
            return;
        };
        let follow = self.clip_under_cursor(cx).filter(|r| targets.contains(r));
        let before = follow.and_then(|r| self.clip_span(r, cx));
        let plan = arrange::plan_nudge(self.project_snapshot(cx), &targets, later);
        let key = if later {
            COALESCE_NUDGE_LATER
        } else {
            COALESCE_NUDGE_EARLIER
        };
        if !self.apply_plan("클립 밀기", plan, Some(key), cx) {
            return;
        }
        if let (Some(r), Some((old, _))) = (follow, before)
            && let Some((new, _)) = self.clip_span(r, cx)
        {
            let tick = self.pianoroll.cursor().tick.get();
            let moved = if new >= old {
                tick.saturating_add(new - old)
            } else {
                tick.saturating_sub(old - new)
            };
            self.put_cursor(moved, cx);
        }
    }

    /// `Alt+j/k`: 이웃 트랙으로. 선택과 현재 트랙이 따라가고, 출력이 다르면 알린다(4절 3, 5절 7).
    fn clip_move_track(&mut self, down: bool, cx: &mut Context<Self>) {
        let Some(targets) = self.clip_targets("트랙 옮기기", cx) else {
            return;
        };
        let follow = self.clip_under_cursor(cx).filter(|r| targets.contains(r));
        let project = self.project_snapshot(cx);
        let (edits, changes) = match arrange::plan_move_track(project, &targets, down) {
            Ok(planned) => planned,
            Err(e) => {
                self.say(format!("트랙 옮기기: {e}"), cx);
                return;
            }
        };
        let warning = change_warning(project, &changes);
        let neighbour = |project: &Project, track: TrackId| -> Option<TrackId> {
            let index = project.track_index(track)?;
            let to = if down {
                index + 1
            } else {
                index.checked_sub(1)?
            };
            project.tracks().get(to).map(keyscore_core::Track::id)
        };
        let moved: Vec<ClipRef> = targets
            .iter()
            .filter_map(|&(t, c)| Some((neighbour(project, t)?, c)))
            .collect();
        let new_current = follow.and_then(|(t, _)| {
            let to = neighbour(project, t)?;
            project.track_index(to)
        });
        let had_selection = !self.arrangement.selection().is_empty();
        let key = if down {
            COALESCE_MOVE_DOWN
        } else {
            COALESCE_MOVE_UP
        };
        if !self.apply_edit("트랙 옮기기", edits, Some(key), cx) {
            return;
        }
        if had_selection {
            let mut selection = ClipSelection::default();
            for (t, c) in moved {
                selection.insert(t, c);
            }
            self.set_clip_selection(selection, cx);
        }
        if let Some(index) = new_current {
            self.select_track_at(index, cx);
            self.arrangement_cursor_moved(cx);
        }
        if let Some(warning) = warning {
            self.say(format!("클립 옮김: {warning}"), cx);
        }
    }

    /// 끝·시작 트림. 커서 클립이 커서를 벗어나면 커서를 그 시작으로(5절 2).
    fn clip_trim(&mut self, start: bool, earlier: bool, cx: &mut Context<Self>) {
        let label = if start { "시작 트림" } else { "길이" };
        let Some(targets) = self.clip_targets(label, cx) else {
            return;
        };
        let follow = self.clip_under_cursor(cx).filter(|r| targets.contains(r));
        let project = self.project_snapshot(cx);
        let (plan, key) = match (start, earlier) {
            (false, false) => (
                arrange::plan_trim_end(project, &targets, true),
                COALESCE_LENGTHEN,
            ),
            (false, true) => (
                arrange::plan_trim_end(project, &targets, false),
                COALESCE_SHORTEN,
            ),
            (true, true) => (
                arrange::plan_trim_start(project, &targets, true),
                COALESCE_TRIM_START_EARLIER,
            ),
            (true, false) => (
                arrange::plan_trim_start(project, &targets, false),
                COALESCE_TRIM_START_LATER,
            ),
        };
        if !self.apply_plan(label, plan, Some(key), cx) {
            return;
        }
        if let Some(r) = follow
            && let Some((s, e)) = self.clip_span(r, cx)
        {
            let tick = self.pianoroll.cursor().tick.get();
            if tick < s || tick >= e {
                self.put_cursor(s, cx);
            }
        }
    }

    pub(crate) fn clip_move_earlier(
        &mut self,
        _: &clip::MoveEarlier,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clip_nudge(false, cx);
    }

    pub(crate) fn clip_move_later(
        &mut self,
        _: &clip::MoveLater,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clip_nudge(true, cx);
    }

    pub(crate) fn clip_move_up(
        &mut self,
        _: &clip::MoveUp,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clip_move_track(false, cx);
    }

    pub(crate) fn clip_move_down(
        &mut self,
        _: &clip::MoveDown,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clip_move_track(true, cx);
    }

    pub(crate) fn clip_lengthen(
        &mut self,
        _: &clip::Lengthen,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clip_trim(false, false, cx);
    }

    pub(crate) fn clip_shorten(
        &mut self,
        _: &clip::Shorten,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clip_trim(false, true, cx);
    }

    pub(crate) fn clip_trim_start_earlier(
        &mut self,
        _: &clip::TrimStartEarlier,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clip_trim(true, true, cx);
    }

    pub(crate) fn clip_trim_start_later(
        &mut self,
        _: &clip::TrimStartLater,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clip_trim(true, false, cx);
    }

    // ---------- 선택 넓히기 ----------

    /// 현재 커서 칸.
    pub(crate) fn spot(&self) -> Option<Spot> {
        Some((self.current_track()?, self.pianoroll.cursor().tick))
    }

    /// `Shift+이동`: 커서를 `step`으로 옮기고, 선택을 기준 칸 ↔ 커서 칸 사각형과 겹치는 클립으로(5절 1).
    fn extend_selection(
        &mut self,
        step: impl FnOnce(&mut Self, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) {
        // vim 비주얼 중이면 비주얼만 끝내고 이 규칙으로 넘어간다(결정 6절 6, 피아노롤 `extend`와 같다)
        self.arrangement.set_visual(None);
        let Some(here) = self.spot() else {
            return;
        };
        // 기준 칸의 트랙이 사라졌으면(undo로 트랙이 없어짐 등) 낡은 기준이다(S4-T2c 리뷰 3 지적 1).
        let anchor = match self.arrangement.extend() {
            Some((anchor, at))
                if at == here && self.project_snapshot(cx).track(anchor.0).is_some() =>
            {
                anchor
            }
            _ => here,
        };
        step(self, cx);
        let Some(now) = self.spot() else {
            return;
        };
        let selection = {
            let project = self.project_snapshot(cx);
            let (Some(a), Some(b)) = (project.track_index(anchor.0), project.track_index(now.0))
            else {
                return;
            };
            ClipSelection::rubber_band(
                project,
                a.min(b)..=a.max(b),
                anchor.1.min(now.1),
                anchor.1.max(now.1),
            )
        };
        self.set_clip_selection(selection, cx);
        self.arrangement.set_extend(Some((anchor, now)));
    }

    pub(crate) fn select_extend_prev_clip(
        &mut self,
        _: &select::ExtendPrevClip,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.extend_selection(|this, cx| this.jump_to_boundary(true, cx), cx);
    }

    pub(crate) fn select_extend_next_clip(
        &mut self,
        _: &select::ExtendNextClip,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.extend_selection(|this, cx| this.jump_to_boundary(false, cx), cx);
    }

    pub(crate) fn select_extend_track_up(
        &mut self,
        _: &select::ExtendTrackUp,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.extend_selection(|this, cx| this.move_track(-1, cx), cx);
    }

    pub(crate) fn select_extend_track_down(
        &mut self,
        _: &select::ExtendTrackDown,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.extend_selection(|this, cx| this.move_track(1, cx), cx);
    }

    // ---------- 지우기·클립보드·복제·분할·합치기 ----------

    /// 지우기·잘라내기의 지우기. 뒤 클립을 당기지 않는다(4절 8). 선택은 빈다.
    fn clip_delete(&mut self, label: &str, cx: &mut Context<Self>) {
        let Some(targets) = self.clip_targets(label, cx) else {
            return;
        };
        let plan = arrange::plan_delete(self.project_snapshot(cx), &targets);
        if self.apply_plan(label, plan, None, cx) {
            self.set_clip_selection(ClipSelection::default(), cx);
        }
    }

    /// 대상의 사본을 클립 클립보드에 둔다. 대상이 없으면 거짓.
    fn clip_copy(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(targets) = self.clip_targets("복사", cx) else {
            return false;
        };
        self.copy_clip_refs(&targets, cx);
        true
    }

    /// `targets`의 사본을 클립 클립보드에 두고 시스템 클립보드에 SMF·텍스트를 올린다(트랙 간격은 가장 위 트랙
    /// 기준, 5절 4. 시스템 클립보드는 결정 `2026-12-16-s4-t5-new-project-and-clipboard.md` 4절 1).
    pub(crate) fn copy_clip_refs(&mut self, targets: &[ClipRef], cx: &mut Context<Self>) {
        let (mut copies, text, midi) = {
            let project = self.project_snapshot(cx);
            let mut found: Vec<(usize, &keyscore_core::Track, &keyscore_core::Clip)> = targets
                .iter()
                .filter_map(|&(t, c)| {
                    let track = project.track(t)?;
                    Some((project.track_index(t)?, track, track.clip(c)?))
                })
                .collect();
            found.sort_by_key(|(i, _, c)| (*i, c.start()));
            let export: Vec<_> = found.iter().map(|&(_, t, c)| (t, c)).collect();
            let (text, midi) = clipboard::export_clips(project, &export);
            let copies: Vec<(usize, keyscore_core::Clip)> =
                found.into_iter().map(|(i, _, c)| (i, c.clone())).collect();
            (copies, text, midi)
        };
        let top = copies.iter().map(|(i, _)| *i).min().unwrap_or(0);
        for (i, _) in &mut copies {
            *i -= top;
        }
        let count = copies.len();
        clipboard::store_clips(cx, copies, text.as_deref(), midi.as_deref());
        // 다른 앱에 건넬 형식이 빠졌으면 알린다(노트 복사와 같다). 앱 안 붙여넣기는 구조를 쓴다.
        let missing: Vec<&str> = [(text.is_none(), "텍스트"), (midi.is_none(), "SMF")]
            .into_iter()
            .filter_map(|(gone, name)| gone.then_some(name))
            .collect();
        if missing.is_empty() {
            self.say(format!("클립 {count}개를 복사했다"), cx);
        } else {
            self.say(
                format!(
                    "클립 {count}개를 복사했다(다른 앱용 {}를 만들지 못했다)",
                    missing.join("·")
                ),
                cx,
            );
        }
    }

    /// 붙여넣기: 가장 이른 시작을 커서 틱에, 가장 위 트랙을 현재 트랙에(5절 4). 겹치면 뒤로 민다(4절 4).
    fn clip_paste(&mut self, cx: &mut Context<Self>) {
        let copies = match clipboard::clip_paste_contents(cx) {
            Ok(copies) => copies,
            Err(why) => {
                self.say(format!("붙여넣기: {why}"), cx);
                return;
            }
        };
        if copies.is_empty() {
            self.say(
                "붙여넣기: 클립 클립보드가 비어 있다(배치 뷰에서 클립을 복사한다)",
                cx,
            );
            return;
        }
        let Some(base) = self.current_index(cx) else {
            self.say("붙여넣기: 트랙이 없다", cx);
            return;
        };
        let cursor = self.pianoroll.cursor().tick.get();
        let first = copies
            .iter()
            .map(|(_, c)| c.start().get())
            .min()
            .unwrap_or(0);
        let items: Result<Vec<_>, String> = {
            let project = self.project_snapshot(cx);
            copies
                .iter()
                .map(|(row, c)| {
                    let track = project
                        .tracks()
                        .get(base + row)
                        .ok_or_else(|| "아래에 트랙이 모자란다".to_owned())?;
                    let start = (c.start().get() - first)
                        .checked_add(cursor)
                        .ok_or_else(|| "곡 끝을 넘는다".to_owned())?;
                    let copy = c.relocated(Tick::new(start)).map_err(|e| e.to_string())?;
                    Ok((track.id(), copy))
                })
                .collect()
        };
        let items = match items {
            Ok(items) => items,
            Err(why) => {
                self.say(format!("붙여넣기: {why}"), cx);
                return;
            }
        };
        let planned = arrange::plan_place(self.project_snapshot(cx), items);
        self.apply_placement("붙여넣기", planned, None, cx);
    }

    /// 놓기 결과를 적용하고 놓인 클립을 선택으로 둔다(4절 4·5).
    fn apply_placement(
        &mut self,
        label: &str,
        planned: Result<(Vec<Edit>, Vec<Placement>), ArrangeError>,
        key: Option<u64>,
        cx: &mut Context<Self>,
    ) {
        let (edits, placed) = match planned {
            Ok(planned) => planned,
            Err(e) => {
                self.say(format!("{label}: {e}"), cx);
                return;
            }
        };
        if !self.apply_edit(label, edits, key, cx) {
            return;
        }
        let selection = {
            let project = self.project_snapshot(cx);
            let mut selection = ClipSelection::default();
            for p in &placed {
                // 놓인 자리에는 새 클립 하나뿐이다(같은 트랙 클립은 겹치지 않는다).
                if let Some((id, _)) = project
                    .track(p.track)
                    .and_then(|t| t.clips().find(|(_, c)| c.start() == p.start))
                {
                    selection.insert(p.track, id);
                }
            }
            selection
        };
        self.set_clip_selection(selection, cx);
    }

    /// `Cmd+D`·`r`: 선택 범위 뒤에 사본(4절 5). 사본이 새 선택이라 거듭 누르면 하나씩 더 붙는다.
    fn clip_duplicate(&mut self, label: &str, cx: &mut Context<Self>) {
        let Some(targets) = self.clip_targets(label, cx) else {
            return;
        };
        let planned = arrange::plan_duplicate(self.project_snapshot(cx), &targets);
        self.apply_placement(label, planned, Some(COALESCE_DUPLICATE), cx);
    }

    /// `/`: 현재 트랙에서 커서 틱을 품은 클립을 나눈다(4절 6, 선택과 무관).
    fn clip_split(&mut self, cx: &mut Context<Self>) {
        let Some(track) = self.current_track() else {
            self.say("분할: 트랙이 없다", cx);
            return;
        };
        let at = self.pianoroll.cursor().tick;
        let plan = arrange::plan_split(self.project_snapshot(cx), track, at);
        self.apply_plan("분할", plan, None, cx);
    }

    /// `Cmd+J`: 선택이 둘 이상이면 트랙마다 이웃한 선택 구간을, 아니면 커서 클립과 다음 클립을(4절 7).
    fn clip_join(&mut self, cx: &mut Context<Self>) {
        let selection = self.arrangement.selection();
        let targets: Vec<ClipRef> = if selection.len() >= 2 {
            selection.iter().collect()
        } else if let Some(r) = self.clip_under_cursor(cx) {
            vec![r]
        } else {
            self.say("합치기: 커서에 클립이 없다", cx);
            return;
        };
        match arrange::plan_join(self.project_snapshot(cx), &targets) {
            Err(ArrangeError::NothingToJoin) if targets.len() >= 2 => self.say(
                "합치기: 합칠 이웃 클립이 없다(같은 트랙에서 이웃한 클립을 둘 이상 고른다)",
                cx,
            ),
            plan => {
                self.apply_plan("합치기", plan, None, cx);
            }
        }
    }
}

/// 출력이 달라지는 쌍마다 「채널 n → m」 또는 「포트 a → b」(5절 7). 없으면 `None`.
pub(crate) fn change_warning(project: &Project, changes: &[TrackChange]) -> Option<String> {
    let parts = changes.iter().filter_map(|ch| {
        let from = project.track(ch.from)?;
        let to = project.track(ch.to)?;
        let mut out = Vec::new();
        if from.channel() != to.channel() {
            out.push(format!(
                "채널 {} → {}",
                from.channel().get(),
                to.channel().get()
            ));
        }
        if from.port() != to.port() {
            out.push(format!(
                "포트 {} → {}",
                port_name(from.port()),
                port_name(to.port())
            ));
        }
        (!out.is_empty()).then(|| out.join(", "))
    });
    // 트랙 쌍이 달라도 문구가 같으면 한 번만(S4-T2c 리뷰 1 제안 5).
    let mut unique: Vec<String> = Vec::new();
    for part in parts {
        if !unique.contains(&part) {
            unique.push(part);
        }
    }
    (!unique.is_empty()).then(|| unique.join("; "))
}

fn port_name(port: &OutputPort) -> &str {
    match port {
        OutputPort::Virtual => "가상 포트",
        OutputPort::Named(name) => name,
    }
}
