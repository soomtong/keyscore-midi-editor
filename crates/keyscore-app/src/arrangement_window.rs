//! 배치 뷰를 창에 붙인 부분(S4-T1a): Action 처리기, 그리기, 커서 따라가기.
//!
//! 커서는 (현재 트랙, 피아노롤 커서 틱)이다(결정 `2026-12-09-s4-t1-arrangement-view.md` 2절 1). 이 파일은 그
//! 둘을 배치 뷰 규칙으로 움직이고 배치 뷰 뷰포트가 따라가게 한다.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{
    App, Context, Div, InteractiveElement as _, IntoElement, ParentElement as _, Stateful,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
};
use keyscore_core::{Tick, Track, TrackColor};

use crate::actions::cursor;
use crate::arrangement::element::{ArrangementElement, Palette, Press};
use crate::arrangement::{
    ArrangementMove, ArrangementState, ClipSelection, click_tick, moved_tick,
};
use crate::keymap;
use crate::mode::View;
use crate::window::ProjectWindow;

impl ProjectWindow {
    /// 배치 뷰 상태(S4-T1a).
    #[must_use]
    pub fn arrangement(&self) -> &ArrangementState {
        &self.arrangement
    }

    /// 배치 뷰의 클립 선택.
    #[must_use]
    pub fn clip_selection(&self) -> ClipSelection {
        self.arrangement.selection()
    }

    /// 배치 뷰 커서(현재 트랙의 줄, 커서 틱). 트랙이 없으면 `None`.
    #[must_use]
    pub fn arrangement_cursor(&self, cx: &App) -> Option<(usize, Tick)> {
        let id = self.current_track()?;
        let row = self.document.read(cx).project().track_index(id)?;
        Some((row, self.pianoroll.cursor().tick))
    }

    /// 배치 뷰 키 처리기(5.10 표의 수식키 없음 행).
    pub(crate) fn arrangement_handlers(
        element: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        element
            .on_action(cx.listener(Self::cursor_prev_clip_boundary))
            .on_action(cx.listener(Self::cursor_next_clip_boundary))
            .on_action(cx.listener(Self::cursor_track_up))
            .on_action(cx.listener(Self::cursor_track_down))
    }

    /// 배치 뷰에 있는가(Normal이 아니어도: Step 등도 배치 뷰 위에서 돈다).
    pub(crate) fn in_arrangement(&self) -> bool {
        self.mode_state().view() == View::Arrangement
    }

    /// 배치 뷰 커서가 움직인 뒤: 되돌리기 묶음을 끊고 뷰포트가 따라간다. 노트 미리듣기는 없다(결정 2절 4).
    pub(crate) fn arrangement_cursor_moved(&mut self, cx: &mut Context<Self>) {
        self.seal_history(cx);
        self.clear_operator(cx);
        self.follow_arrangement_cursor(cx);
        cx.notify();
    }

    /// 배치 뷰 뷰포트가 커서를 보이게.
    pub(crate) fn follow_arrangement_cursor(&mut self, cx: &mut Context<Self>) {
        if let Some(cursor) = self.arrangement_cursor(cx) {
            self.arrangement.ensure_visible(cursor);
        }
    }

    /// 커서 틱을 배치 뷰 규칙으로 `count`번 옮긴다.
    pub(crate) fn arrangement_move(&mut self, delta: ArrangementMove, cx: &mut Context<Self>) {
        let count = keymap::take_count(cx).unwrap_or(1).max(1);
        let mut c = self.pianoroll.cursor();
        {
            let project = self.document.read(cx).project();
            let track = self.current_track().and_then(|id| project.track(id));
            for _ in 0..count {
                c.tick = moved_tick(track, c.tick, delta, project.meter_map());
            }
        }
        self.pianoroll.set_cursor(c);
        self.arrangement_cursor_moved(cx);
    }

    /// 현재 트랙을 `delta`줄 옮긴다(끝에서 멈춤). 시간은 그대로(5.11).
    fn arrangement_track_by(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count = isize::try_from(keymap::take_count(cx).unwrap_or(1).max(1)).unwrap_or(1);
        let target = {
            let project = self.document.read(cx).project();
            let tracks = project.tracks();
            let Some(at) = self.current_track().and_then(|id| project.track_index(id)) else {
                return;
            };
            let last = tracks.len().saturating_sub(1);
            let to = at.saturating_add_signed(delta * count).min(last);
            tracks.get(to).map(Track::id)
        };
        self.set_current_track(target, cx);
        self.arrangement_cursor_moved(cx);
    }

    fn cursor_prev_clip_boundary(
        &mut self,
        _: &cursor::PrevClipBoundary,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // 배치 뷰의 Action이다. 피아노롤에서 팔레트·사용자 키맵으로 와도 아무것도 하지 않는다(S4-T1a 리뷰 3 지적 2)
        if !self.in_arrangement() {
            return;
        }
        self.arrangement_move(ArrangementMove::PrevBoundary, cx);
    }

    fn cursor_next_clip_boundary(
        &mut self,
        _: &cursor::NextClipBoundary,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // 배치 뷰의 Action이다. 피아노롤에서 팔레트·사용자 키맵으로 와도 아무것도 하지 않는다(S4-T1a 리뷰 3 지적 2)
        if !self.in_arrangement() {
            return;
        }
        self.arrangement_move(ArrangementMove::NextBoundary, cx);
    }

    fn cursor_track_up(&mut self, _: &cursor::TrackUp, _: &mut Window, cx: &mut Context<Self>) {
        // 배치 뷰의 Action이다. 피아노롤에서 팔레트·사용자 키맵으로 와도 아무것도 하지 않는다(S4-T1a 리뷰 3 지적 2)
        if !self.in_arrangement() {
            return;
        }
        self.arrangement_track_by(-1, cx);
    }

    fn cursor_track_down(&mut self, _: &cursor::TrackDown, _: &mut Window, cx: &mut Context<Self>) {
        // 배치 뷰의 Action이다. 피아노롤에서 팔레트·사용자 키맵으로 와도 아무것도 하지 않는다(S4-T1a 리뷰 3 지적 2)
        if !self.in_arrangement() {
            return;
        }
        self.arrangement_track_by(1, cx);
    }

    /// `Cmd+A`(배치 뷰): 클립 전부(S3-T2 이월).
    pub(crate) fn arrangement_select_all(&mut self, cx: &mut Context<Self>) {
        let all = ClipSelection::all(self.document.read(cx).project());
        self.arrangement.set_selection(all);
        self.sync_selection_mode(cx);
        cx.notify();
    }

    /// 문서가 바뀐 뒤: 클립 선택에서 사라진 클립을 뺀다.
    pub(crate) fn arrangement_document_changed(&mut self, cx: &mut Context<Self>) {
        let mut selection = self.arrangement.selection();
        if selection.is_empty() {
            return;
        }
        if selection.retain_existing(self.document.read(cx).project()) {
            self.arrangement.set_selection(selection);
            cx.notify();
        }
    }

    /// 배치 뷰를 눌렀을 때: 그 트랙을 현재 트랙으로, 커서 틱을 마디 시작(클립 안이면 클립 시작까지)으로(결정 5절 1).
    fn arrangement_press(&mut self, press: &Press, cx: &mut Context<Self>) {
        let Some((row, tick)) = press.cell else {
            return;
        };
        let (id, tick) = {
            let project = self.document.read(cx).project();
            let Some(track) = project.tracks().get(row) else {
                return;
            };
            (
                track.id(),
                click_tick(Some(track), tick, project.meter_map()),
            )
        };
        self.set_current_track(Some(id), cx);
        let mut c = self.pianoroll.cursor();
        c.tick = tick;
        self.pianoroll.set_cursor(c);
        self.seal_history(cx);
        self.clear_operator(cx);
        // 누른 칸은 이미 보인다. 키 이동의 오른쪽 여유로 뷰포트를 밀면 더블클릭의 둘째 누름이 다른 칸에 떨어진다
        // (S4-T1a 리뷰 3 제안 1). 그리기의 따라가기도 이 커서를 본 것으로 둔다
        if let Some(cursor) = self.arrangement_cursor(cx) {
            self.arrangement.accept_cursor(cursor);
        }
        cx.notify();
    }

    /// 가운데 주 뷰의 배치 뷰.
    pub(crate) fn render_arrangement(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let mut track_colors = [theme.primary; 12];
        for (i, slot) in (0u8..).zip(track_colors.iter_mut()) {
            if let Ok(color) = TrackColor::new(i) {
                *slot = crate::palette::track_color(color, cx);
            }
        }
        let theme = cx.theme();
        let palette = Palette {
            background: theme.background,
            row_alt: theme.muted.opacity(0.5),
            cursor_row: theme.primary.opacity(0.08),
            bar_line: theme.border,
            beat_line: theme.border.opacity(0.45),
            track_colors,
            clip_border: theme.foreground.opacity(0.35),
            selected: theme.selection,
            cursor: theme.primary,
            playhead: theme.danger,
            text: theme.foreground,
            text_dim: theme.foreground.opacity(0.55),
        };
        let animating = self.transport.state == crate::engine::TransportState::Playing;
        let playhead = self.piano_roll_playhead();
        let element = ArrangementElement::new(
            self.arrangement.clone(),
            self.document.clone(),
            self.arrangement_cursor(cx),
            palette,
        )
        .playhead(playhead, animating)
        .on_press(cx.listener(|this, press: &Press, _, cx| {
            this.arrangement_press(press, cx);
        }))
        .on_view_change({
            let listener = cx.listener(|_, (): &(), _, cx| cx.notify());
            move |window, cx| listener(&(), window, cx)
        });
        // 피아노롤과 같은 둘레 여백·id·라벨(창 시험이 「main-view」로 찾는다)
        gpui_kit::div().size_full().p(gpui_kit::px(4.)).child(
            gpui_kit::div()
                .id("main-view")
                .aria_label("배치 뷰")
                .test_support()
                .size_full()
                .overflow_hidden()
                .child(element),
        )
    }
}

impl ProjectWindow {
    /// 줌 처리기가 배치 뷰를 바꿀 때의 커서. 배치 뷰가 아니면 `None`(피아노롤을 바꾼다). 트랙이 없으면 줄 0.
    pub(crate) fn arrangement_zoom_cursor(&self, cx: &App) -> Option<(usize, Tick)> {
        self.in_arrangement().then(|| {
            self.arrangement_cursor(cx)
                .unwrap_or((0, self.pianoroll.cursor().tick))
        })
    }
}
