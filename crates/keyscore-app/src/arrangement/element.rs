//! 배치 뷰 `Element`. 장면(`scene::Scene`)을 `paint_layer` 하나 안에서 그린다(SP-2 분기 A, 피아노롤과 같다).
//!
//! 블록 안의 글(클립 이름, 첫 소절 가사)은 prepaint에서 모양을 잡고 paint에서 블록 사각형으로 잘라 그린다.
//! 글은 [`LABEL_MIN_WIDTH`](super::LABEL_MIN_WIDTH)보다 넓은 블록에만 있어 보이는 글 수는 화면 폭에 묶인다.

use std::rc::Rc;

use gpui_kit::{
    App, BorderStyle, Bounds, ContentMask, DispatchPhase, Element, ElementId, GlobalElementId,
    Hitbox, HitboxBehavior, Hsla, InspectorElementId, IntoElement, LayoutId, Modifiers,
    MouseButton, MouseDownEvent, PinchEvent, Pixels, ScrollDelta, ScrollWheelEvent, ShapedLine,
    SharedString, Style, TextAlign, TextRun, Window, fill, point, px, quad, relative, size,
};
use keyscore_core::Tick;

use super::scene::{self, LineKind, Rect, SceneInput};
use super::{ArrangementState, first_bar_lyrics};
use crate::document::ProjectDocument;
use crate::pianoroll::ZOOM_FACTOR;

/// 휠의 「줄」 단위를 픽셀로(피아노롤과 같다).
const LINE_PX: f32 = 20.0;
/// 블록 안 글 크기와 줄 높이.
const FONT_PX: f32 = 11.0;
const LINE_HEIGHT_PX: f32 = 14.0;
/// 블록 왼쪽 안쪽 여백.
const TEXT_PAD: f32 = 4.0;

/// 그릴 때 쓰는 색.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub background: Hsla,
    pub row_alt: Hsla,
    pub cursor_row: Hsla,
    pub bar_line: Hsla,
    pub beat_line: Hsla,
    /// 트랙 팔레트 12색(`TrackColor` 0–11).
    pub track_colors: [Hsla; 12],
    pub clip_border: Hsla,
    pub selected: Hsla,
    pub cursor: Hsla,
    pub playhead: Hsla,
    pub text: Hsla,
    pub text_dim: Hsla,
}

/// 왼쪽 단추 누름.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Press {
    /// 뷰 기준 좌표.
    pub x: f32,
    pub y: f32,
    /// 눌린 (줄, 틱). 트랙이 없는 자리거나 뷰포트 밖이면 `None`.
    pub cell: Option<(usize, Tick)>,
    pub modifiers: Modifiers,
    pub click_count: usize,
}

/// 누름 콜백.
pub type PressHandler = Rc<dyn Fn(&Press, &mut Window, &mut App)>;
/// 휠·핀치로 뷰포트가 바뀐 뒤의 콜백.
pub type ViewChangeHandler = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct ArrangementElement {
    pub(crate) state: ArrangementState,
    pub(crate) document: gpui_kit::Entity<ProjectDocument>,
    /// (줄, 틱). 트랙이 없으면 `None`.
    pub(crate) cursor: Option<(usize, Tick)>,
    pub(crate) playhead: Option<Tick>,
    /// 재생 중이면 매 프레임 다시 그린다(UI-4).
    pub(crate) animating: bool,
    pub(crate) palette: Palette,
    pub(crate) on_press: Option<PressHandler>,
    pub(crate) on_view_change: Option<ViewChangeHandler>,
}

/// prepaint가 잡은 글 한 줄: 자를 사각형(뷰 기준), 글 원점(뷰 기준), 모양, 시험용 원문.
pub struct Label {
    clip: Rect,
    x: f32,
    y: f32,
    line: ShapedLine,
    text: SharedString,
}

pub struct Prepainted {
    hitbox: Hitbox,
    labels: Vec<Label>,
}

impl ArrangementElement {
    #[must_use]
    pub fn new(
        state: ArrangementState,
        document: gpui_kit::Entity<ProjectDocument>,
        cursor: Option<(usize, Tick)>,
        palette: Palette,
    ) -> Self {
        ArrangementElement {
            state,
            document,
            cursor,
            playhead: None,
            animating: false,
            palette,
            on_press: None,
            on_view_change: None,
        }
    }

    #[must_use]
    pub fn playhead(mut self, playhead: Option<Tick>, animating: bool) -> Self {
        self.playhead = playhead;
        self.animating = animating;
        self
    }

    #[must_use]
    pub fn on_press(mut self, handler: impl Fn(&Press, &mut Window, &mut App) + 'static) -> Self {
        self.on_press = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn on_view_change(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_view_change = Some(Rc::new(handler));
        self
    }

    fn rect(origin: gpui_kit::Point<Pixels>, r: Rect) -> Bounds<Pixels> {
        Bounds::new(
            point(origin.x + px(r.x), origin.y + px(r.y)),
            size(px(r.w), px(r.h)),
        )
    }

    /// 한 줄 글의 모양. 이름·가사는 `.ksq`·SMF에서 검사 없이 들어와 줄바꿈이 있을 수 있고 `shape_line`은 줄바꿈을
    /// 받지 않는다(디버그 빌드 패닉, S4-T1a 리뷰 1 지적 3). 줄바꿈은 공백으로 바꿔 한 줄로 그린다.
    fn shape(text: &str, color: Hsla, window: &Window) -> ShapedLine {
        let text = one_line(text);
        let run = TextRun {
            len: text.len(),
            font: window.text_style().font(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window
            .text_system()
            .shape_line(SharedString::from(text), px(FONT_PX), &[run], None)
    }
}

impl IntoElement for ArrangementElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for ArrangementElement {
    type RequestLayoutState = ();
    type PrepaintState = Prepainted;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Prepainted {
        let doc = self.document.read(cx);
        let project = doc.project();
        let mut labels = Vec::new();
        {
            let mut guard = self.state.inner().borrow_mut();
            let inner = &mut *guard;
            inner.set_size(
                f32::from(bounds.size.width),
                f32::from(bounds.size.height),
                project.tracks().len(),
            );
            inner.observe_cursor(self.cursor);
            let viewport = inner.viewport();
            let super::Inner {
                scene, selection, ..
            } = inner;
            scene::build(
                &SceneInput {
                    tracks: project.tracks(),
                    meter: project.meter_map(),
                    cursor: self.cursor,
                    selection,
                    playhead: self.playhead,
                    viewport,
                },
                scene,
            );
            for slot in &scene.labels {
                let Some(clip) = project
                    .tracks()
                    .get(slot.row)
                    .and_then(|t| t.clip(slot.clip))
                else {
                    continue;
                };
                let lyric = if slot.lyric_line || clip.name().is_none() {
                    first_bar_lyrics(clip, project.meter_map())
                } else {
                    String::new()
                };
                let mut lines: Vec<(&str, Hsla)> = Vec::with_capacity(2);
                if let Some(name) = clip.name().filter(|n| !n.is_empty()) {
                    lines.push((name, self.palette.text));
                }
                // 이름이 없으면 가사가 첫 줄로 올라간다. 둘째 줄은 높이가 될 때만(결정 4절 2)
                if !lyric.is_empty() && (lines.is_empty() || slot.lyric_line) {
                    lines.push((lyric.as_str(), self.palette.text_dim));
                }
                for (i, (text, color)) in lines.into_iter().enumerate() {
                    let line = Self::shape(text, color, window);
                    labels.push(Label {
                        clip: slot.rect,
                        x: slot.rect.x + TEXT_PAD,
                        y: slot.rect.y + 1.0 + LINE_HEIGHT_PX * f32_of(i),
                        line,
                        text: SharedString::from(one_line(text)),
                    });
                }
            }
        }
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        Prepainted { hitbox, labels }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        prepainted: &mut Prepainted,
        window: &mut Window,
        cx: &mut App,
    ) {
        let state = self.state.clone();
        let painted = {
            let inner = state.inner().borrow();
            let scene = &inner.scene;
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                window.paint_layer(bounds, |window| {
                    self.paint_scene(scene, &prepainted.labels, bounds, window, cx)
                })
            })
        };
        {
            let mut inner = state.inner().borrow_mut();
            inner.painted = painted;
            inner.painted_labels = prepainted
                .labels
                .iter()
                .map(|l| l.text.to_string())
                .collect();
        }
        if self.animating {
            window.request_animation_frame();
        }
        self.register_mouse(bounds, &prepainted.hitbox, window);
    }
}

/// 줄바꿈(`\n`, `\r`)을 공백으로 바꾼 한 줄.
fn one_line(text: &str) -> String {
    text.replace(['\n', '\r'], " ")
}

/// 작은 정수(글 줄 번호)를 f32로.
fn f32_of(i: usize) -> f32 {
    f32::from(u8::try_from(i).unwrap_or(u8::MAX))
}

impl ArrangementElement {
    /// 레이어 안에서 장면을 그린다. 그리는 순서가 곧 겹침 순서다. 그린 클립 블록 수를 돌려준다.
    fn paint_scene(
        &self,
        scene: &scene::Scene,
        labels: &[Label],
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> usize {
        let palette = self.palette;
        let origin = bounds.origin;
        let height = f32::from(bounds.size.height);
        window.paint_quad(fill(bounds, palette.background));
        for band in &scene.rows {
            // 줄을 번갈아 옅게 칠해 트랙 경계를 보인다
            if band.row % 2 == 1 {
                window.paint_quad(fill(Self::rect(origin, band.rect), palette.row_alt));
            }
        }
        if let Some(row) = scene.cursor_row {
            window.paint_quad(fill(Self::rect(origin, row), palette.cursor_row));
        }
        for line in &scene.lines {
            let color = match line.kind {
                LineKind::Bar => palette.bar_line,
                LineKind::Beat => palette.beat_line,
            };
            let r = Rect {
                x: line.x,
                y: 0.0,
                w: 1.0,
                h: height,
            };
            window.paint_quad(fill(Self::rect(origin, r), color));
        }
        let mut painted = 0;
        for clip in &scene.clips {
            let base = palette.track_colors[usize::from(clip.color.index()) % 12];
            let background = if clip.selected {
                palette.selected
            } else {
                base.opacity(0.75)
            };
            let (border, width) = if clip.current {
                (palette.cursor, 2.0)
            } else {
                (palette.clip_border, 1.0)
            };
            window.paint_quad(quad(
                Self::rect(origin, clip.rect),
                px(3.),
                background,
                px(width),
                border,
                BorderStyle::Solid,
            ));
            painted += 1;
        }
        for label in labels {
            let mask = Self::rect(origin, label.clip);
            window.with_content_mask(Some(ContentMask { bounds: mask }), |window| {
                // 글 그리기 실패(글꼴 없음)는 블록만 남기고 넘어간다
                let _ = label.line.paint(
                    point(origin.x + px(label.x), origin.y + px(label.y)),
                    px(LINE_HEIGHT_PX),
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            });
        }
        if let Some(cursor) = scene.cursor {
            window.paint_quad(fill(Self::rect(origin, cursor), palette.cursor));
        }
        if let Some(x) = scene.playhead {
            let r = Rect {
                x,
                y: 0.0,
                w: 2.0,
                h: height,
            };
            window.paint_quad(fill(Self::rect(origin, r), palette.playhead));
        }
        painted
    }

    /// 누름, 휠(스크롤, `Cmd+휠` 줌), 핀치(줌).
    fn register_mouse(&self, bounds: Bounds<Pixels>, hitbox: &Hitbox, window: &mut Window) {
        let origin = bounds.origin;
        let state = self.state.clone();
        if let Some(on_press) = self.on_press.clone() {
            let press_state = state.clone();
            let hit = hitbox.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble
                    || event.button != MouseButton::Left
                    || !hit.is_hovered(window)
                {
                    return;
                }
                let local = event.position - origin;
                let (x, y) = (f32::from(local.x), f32::from(local.y));
                let rows = press_state.inner().borrow().rows;
                let press = Press {
                    x,
                    y,
                    cell: press_state.viewport().cell_at(x, y, rows),
                    modifiers: event.modifiers,
                    click_count: event.click_count,
                };
                on_press(&press, window, cx);
            });
        }
        // `is_hovered`는 마지막 입력이 키보드면 거짓이라 휠은 `should_handle_scroll`을 쓴다(피아노롤 S3-T1 리뷰 1
        // 지적 2와 같다).
        let pinch_hit = hitbox.clone();
        let pinch_state = state.clone();
        let pinch_changed = self.on_view_change.clone();
        window.on_mouse_event(move |event: &PinchEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble || !pinch_hit.should_handle_scroll(window) {
                return;
            }
            let x = f32::from((event.position - origin).x);
            pinch_state.zoom_at(1.0 + f64::from(event.delta.max(-0.9)), x);
            if let Some(f) = &pinch_changed {
                f(window, cx);
            }
            window.refresh();
        });
        let wheel_hit = hitbox.clone();
        let wheel_changed = self.on_view_change.clone();
        window.on_mouse_event(move |event: &ScrollWheelEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble || !wheel_hit.should_handle_scroll(window) {
                return;
            }
            let (dx, dy) = match event.delta {
                ScrollDelta::Pixels(p) => (f32::from(p.x), f32::from(p.y)),
                ScrollDelta::Lines(l) => (l.x * LINE_PX, l.y * LINE_PX),
            };
            if event.modifiers.platform {
                // `Cmd+휠`은 가로 줌(7.4). 한 줄마다 한 단계, 위로 굴리면 확대다.
                let x = f32::from((event.position - origin).x);
                state.zoom_at(ZOOM_FACTOR.powf(f64::from(dy / LINE_PX)), x);
            } else {
                // 휠 델타는 내용이 움직이는 방향(자연 스크롤)이라 뷰포트는 반대로 간다.
                let (dx, dy) = if event.modifiers.shift && dx == 0.0 {
                    (-dy, 0.0)
                } else {
                    (-dx, -dy)
                };
                state.scroll_by(dx, dy);
            }
            if let Some(f) = &wheel_changed {
                f(window, cx);
            }
            window.refresh();
        });
    }
}
