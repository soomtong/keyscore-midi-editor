//! Step 입력 창 처리기(S3-T4a, REQ 5.1, 5.6, 5.10, 5.11). 상태는 `step`, 규칙은
//! `docs/decisions/2026-10-29-s3-t4-step-input-details.md`.
//!
//! 음 키는 조합을 열고 확정이 노트를 쓴다. 쓰기는 삽입이다: 커서가 든 클립에서 커서 뒤 노트를 민다(core
//! `transform::splice`). 확정 하나가 `Document::apply` 하나, 곧 undo 한 단위다.

use std::time::Duration;

use gpui_kit::{App, Context, Div, InteractiveElement as _, Stateful, Window};
use keyscore_core::transform::{Splice, clip_for_notes, splice};
use keyscore_core::{
    Clip, ClipId, Edit, MeterMap, ModelError, Note, Pitch, Project, Tick, TrackId,
};

use crate::actions::args::{AccidentalKind, KeyLayout};
use crate::actions::{mode, step};
use crate::app_state::AppSettings;
use crate::arrangement::scene::StepGhost;
use crate::mode::{Mode, ModeEvent, View};
use crate::pianoroll::Cursor;
use crate::pianoroll::edit::plan_legato;
use crate::pianoroll::keys::semitone_of_key;
use crate::step::{
    ArrangementStep, Composing, LastStep, MmlInput, MmlKind, OCTAVE_MAX, OpenChord, StepLength,
    StepStatus, code_digit, mml_length, pitch_of, semitone_name, step_ticks,
};
use crate::window::ProjectWindow;

/// Step 모드의 키 컨텍스트 경로(바깥 → 안). 레이아웃, 조합 중 `Pending` 또는 MML 접두 대기 `Mml`(S3-T4b),
/// 고스트 `Ghost`.
const PATHS: [[&[&str]; 6]; 2] = [
    [
        &["Step", "Piano"],
        &["Step", "Piano", "Pending"],
        &["Step", "Piano", "Mml"],
        &["Step", "Piano", "Ghost"],
        &["Step", "Piano", "Pending", "Ghost"],
        &["Step", "Piano", "Mml", "Ghost"],
    ],
    [
        &["Step", "Solfege"],
        &["Step", "Solfege", "Pending"],
        &["Step", "Solfege", "Mml"],
        &["Step", "Solfege", "Ghost"],
        &["Step", "Solfege", "Pending", "Ghost"],
        &["Step", "Solfege", "Mml", "Ghost"],
    ],
];

/// vim Step 진입 위치(S3-T4b 결정 1절).
#[derive(Clone, Copy)]
enum Entry {
    /// `i`: 커서 그대로
    Cursor,
    /// `a`: 커서 노트의 끝(없으면 그대로)
    AfterNote,
    /// `I`: 커서가 든 마디의 시작
    BarStart,
    /// `A`: 커서가 든 마디의 끝
    BarEnd,
}

/// 「마디 처음」: 마디 중간이면 그 마디 시작, 마디 시작이면 앞 마디 시작(`Ctrl+h`와 같은 읽기, S3-T1 이월).
fn bar_back(meter: &MeterMap, tick: Tick) -> Tick {
    let bar = meter.position(tick).bar();
    let start = meter.bar_start(bar).unwrap_or(Tick::ZERO);
    if tick > start {
        start
    } else {
        meter.bar_start(bar.saturating_sub(1)).unwrap_or(Tick::ZERO)
    }
}

/// 클립 `clip`에서 시작이 [`from`, `to`)(클립 기준)인 노트. 덮어쓰기가 지울 노트다.
fn starting_in(project: &Project, track: TrackId, clip: ClipId, from: u64, to: u64) -> Vec<Note> {
    project
        .track(track)
        .and_then(|t| t.clip(clip))
        .map_or_default(|c| {
            c.notes()
                .iter()
                .filter(|n| (from..to).contains(&n.start().get()))
                .cloned()
                .collect()
        })
}

/// 노트를 쓸 자리: 있던 클립(클립 기준 시작) 또는 틈.
enum Host {
    Clip { id: ClipId, start: u64 },
    Gap,
}

/// 커서가 든 클립: 시작 ≤ 커서 < 끝, 없으면 끝 = 커서(이어 쓰기). 둘 다 없으면 틈. 트랙이 없으면 `None`.
fn step_host(project: &Project, track: TrackId, at: Tick) -> Option<Host> {
    let t = project.track(track)?;
    let at = at.get();
    let inside = t
        .clips()
        .find(|(_, c)| c.start().get() <= at && at < c.end());
    let ending = || t.clips().find(|(_, c)| c.end() == at);
    Some(match inside.or_else(ending) {
        Some((id, c)) => Host::Clip {
            id,
            start: c.start().get(),
        },
        None => Host::Gap,
    })
}

impl ProjectWindow {
    // ---------- 상태 ----------

    /// Step 상태(길이·옥타브·조합 표시). 시험·접근성용.
    #[must_use]
    pub fn step_status(&self) -> StepStatus {
        let s = &self.step;
        StepStatus {
            length: s.length,
            octave: s.octave,
            composing: s.composition(),
            chord_open: s.chord.is_some(),
            overwrite: s.overwrite,
        }
    }

    /// Step 모드의 키 컨텍스트 경로. FSM 경로(`Step`, `Step > Ghost`)에 레이아웃과 조합 중 `Pending`을 더한다.
    pub(crate) fn step_context_path(&self) -> &'static [&'static str] {
        let layout = usize::from(self.step.layout == KeyLayout::Solfege);
        let wait = if self.step.composing.is_some() {
            1
        } else if self.step.mml.is_some() {
            2
        } else {
            0
        };
        let ghost = usize::from(self.mode_state().has_ghost());
        PATHS[layout][wait + 3 * ghost]
    }

    /// 배치 뷰의 Step 위치 표시(S3-T4c). 배치 뷰의 Step 모드가 아니거나 트랙이 없으면 `None`. 다음 확정이 쓸
    /// 자리·길이(`next_step_write`)로 쓰기와 같은 계획(`plan_step_write`)을 세워, 그 클립 또는 새 클립의 마디를
    /// 보이고 거부되면 이유를 보인다.
    #[must_use]
    pub fn arrangement_step(&self, cx: &App) -> Option<ArrangementStep> {
        let mode = self.mode_state();
        if mode.mode() != Mode::Step || mode.view() != View::Arrangement {
            return None;
        }
        let track = self.current_track()?;
        let project = self.document.read(cx).project();
        let t = project.track(track)?;
        let cursor = self.pianoroll.cursor();
        let named = |c: &Clip| {
            c.name().map_or_else(
                || crate::tracks::format_position(project, c.start()),
                |n| format!("「{n}」"),
            )
        };
        let (write_track, at, push, len, pitch) = self.next_step_write()?;
        let host_clip = match step_host(project, write_track, at) {
            Some(Host::Clip { id, .. }) => project.track(write_track).and_then(|w| w.clip(id)),
            _ => None,
        };
        let extends = host_clip.is_some_and(|c| c.end() == at.get());
        let place = match host_clip {
            Some(c) if c.end() == at.get() => format!("클립 {} 끝", named(c)),
            Some(c) => format!("클립 {} 안", named(c)),
            None => "클립 밖".to_owned(),
        };
        let planned = pitch.map(|pitch| {
            Self::plan_step_write(
                project,
                write_track,
                at,
                push,
                len,
                pitch,
                self.step.overwrite,
            )
        });
        let clip = match planned {
            // 확정이 「음높이가 0–127을 벗어나 쓰지 않았다」고 알릴 조합이다
            None => format!("{place}: 음높이가 0–127을 벗어나 쓸 수 없다"),
            Some(planned) => match planned {
                Ok((edits, None, _)) => match edits.first() {
                    Some(Edit::InsertClip { clip, .. }) => {
                        let meter = project.meter_map();
                        let first = meter.position(clip.start()).bar() + 1;
                        let last = meter
                            .position(Tick::new(clip.end().saturating_sub(1)))
                            .bar()
                            + 1;
                        format!("{place}: 입력하면 마디 {first}–{last}에 새 클립")
                    }
                    _ => format!("{place}: 입력하면 새 클립"),
                },
                // 클립 끝이면 그 클립을 늘려 이어 쓴다
                Ok(_) if extends => format!("{place}에 이어 쓴다"),
                Ok(_) => place,
                Err(e) => format!("{place}: 여기서는 쓸 수 없다({e})"),
            },
        };
        Some(ArrangementStep {
            cursor: format!(
                "Step: {} {}",
                t.name(),
                crate::tracks::format_position(project, cursor.tick)
            ),
            clip,
        })
    }

    /// 배치 뷰 격자 위의 Step 고스트(S4-T1, S3-T4c 이월): 커서가 클립 밖이면 다음 확정이 만들 새 클립의 범위,
    /// 기존 클립에 써서 클립이 늘어나면 늘어나는 구간(끝의 이어 쓰기 `ExtendClip`, 리뷰 1 제안 5와 밀기 확장
    /// `ReplaceNotes`, 리뷰 2 지적 2). 쓸 수 없으면(다음 클립에 막힘, 틱 넘침) 커서가 든 마디를 `blocked`로. 클립이
    /// 늘어나지 않으면 `None`(커서 칸만 보인다). `arrangement_step`과 같은 계획(`plan_step_write`)을 쓴다.
    #[must_use]
    pub fn step_ghost(&self, cx: &App) -> Option<StepGhost> {
        let mode = self.mode_state();
        if mode.mode() != Mode::Step || mode.view() != View::Arrangement {
            return None;
        }
        let project = self.document.read(cx).project();
        let (write_track, at, push, len, pitch) = self.next_step_write()?;
        let pitch = pitch?;
        let planned = Self::plan_step_write(
            project,
            write_track,
            at,
            push,
            len,
            pitch,
            self.step.overwrite,
        );
        match planned {
            Ok((edits, None, _)) => match edits.first() {
                Some(Edit::InsertClip { clip, .. }) => Some(StepGhost {
                    start: clip.start(),
                    end: clip.end(),
                    blocked: false,
                }),
                _ => None,
            },
            // 기존 클립에 쓰는데 클립이 늘어나면 늘어나는 구간(옛 끝부터 새 끝까지)이 고스트다. 늘리는 길은 둘이다:
            // 클립 끝의 이어 쓰기(`ExtendClip`)와 클립 안 밀어 넣기가 뒤 노트를 끝 밖으로 미는 경우(`ReplaceNotes`의
            // `length`, core `splice`, 리뷰 2 지적 2). 안 늘어나면 고스트 없음
            Ok((edits, Some(id), _)) => {
                let clip = project.track(write_track)?.clip(id)?;
                let length = edits
                    .iter()
                    .filter_map(|e| match e {
                        Edit::ExtendClip {
                            id: target, length, ..
                        }
                        | Edit::ReplaceNotes {
                            clip: target,
                            length,
                            ..
                        } if *target == id => Some(*length),
                        _ => None,
                    })
                    .max()?;
                (length > clip.length()).then(|| StepGhost {
                    start: Tick::new(clip.end()),
                    end: clip.start().get().saturating_add(length),
                    blocked: false,
                })
            }
            Err(_) => {
                // 틱 u64 끝 근처에서는 마디 끝 계산이 넘칠 수 있다(리뷰 1 지적 1). 포화시켜 `end ≥ start`를 지킨다.
                let meter = project.meter_map();
                let bar = meter.position(at).bar();
                let start = meter.bar_start(bar).unwrap_or(at);
                let end = meter.bar_start(bar + 1).map_or_else(
                    || {
                        start
                            .get()
                            .saturating_add(meter.signature_at(at).bar_ticks())
                    },
                    Tick::get,
                );
                Some(StepGhost {
                    start,
                    end: end.max(start.get()),
                    blocked: true,
                })
            }
        }
    }

    /// 상태줄 모드 표시(`STEP ♩ oct4`, 조합 중 `STEP 1/16 oct4 5c_`).
    pub(crate) fn step_label(&self) -> String {
        self.step.label()
    }

    /// 그리기 전에: 설정의 레이아웃을 읽어 둔다(키 컨텍스트는 `&self`에서 고른다).
    pub(crate) fn refresh_step_layout(&mut self, cx: &mut Context<Self>) {
        self.step.layout = AppSettings::get(cx).input.key_layout;
        // MML은 계이름 레이아웃의 문법이다. 대기 중 건반형으로 바뀌면 받을 바인딩이 없으니 여기서 확정한다(리뷰 1 지적 3).
        if self.step.layout != KeyLayout::Solfege && self.step.mml.is_some() {
            self.step_settle_mml(cx);
        }
    }

    fn in_step(&self) -> bool {
        self.mode_state().mode() == Mode::Step
    }

    /// 지금 스텝 길이(셋잇단·절반 없이).
    fn plain_step(&self) -> u64 {
        u64::from(step_ticks(self.step.length, false, false))
    }

    // ---------- 확정 ----------

    /// 조합을 확정하고 열린 화음을 닫는다. 다른 Step 동작·모드 나가기·undo 전에 부른다.
    pub(crate) fn step_settle(&mut self, cx: &mut Context<Self>) {
        self.step_commit(cx);
        self.step_close_chord(cx);
    }

    /// 열린 화음을 닫는다: 스텝 길이만큼 전진하고 직전 스텝이 된다.
    fn step_close_chord(&mut self, cx: &mut Context<Self>) {
        if let Some(chord) = self.step.chord.take() {
            let end = Tick::new(chord.at.get() + chord.len);
            self.step.push_step(self.step_trail_key(cx), chord.at, end);
            self.step_move_to(end, None, cx);
            self.step.last = Some(LastStep {
                track: chord.track,
                clip: chord.clip,
                notes: chord.notes,
                end,
            });
        }
    }

    /// 조합 중인 음을 확정한다(노트 쓰기 + 전진, 화음 음은 전진 없음). 조합이 없으면 아무 일도 없다.
    pub(crate) fn step_commit(&mut self, cx: &mut Context<Self>) {
        // MML 접두 대기는 조합과 함께 있지 않다. 다음 동작이 오면 먼저 확정한다(S3-T4b 결정 4절).
        self.step_settle_mml(cx);
        let Some(c) = self.step.composing.take() else {
            return;
        };
        self.step.prefix.clear();
        cx.notify();
        let Some(pitch) = c.pitch() else {
            self.say("Step: 음높이가 0–127을 벗어나 쓰지 않았다", cx);
            return;
        };
        let len = step_ticks(self.step.length, c.triplet, c.half);
        let chord = self.step.chord.clone().filter(|ch| ch.track == c.track);
        if self.step.chord.is_some() && chord.is_none() {
            // 다른 트랙의 화음은 그 자리에서 닫는다.
            self.step_close_chord(cx);
        }
        let (at, push) = match &chord {
            Some(ch) => (ch.at, 0),
            None => (self.pianoroll.cursor().tick, i64::from(len)),
        };
        let Some((clip, written)) = self.step_write(c.track, at, push, len, pitch, cx) else {
            return;
        };
        if c.sounded != Some(pitch) {
            self.step_sound(c.track, pitch, cx);
        }
        match (c.chord, chord) {
            // 화음을 이어 간다
            (true, Some(mut ch)) => {
                ch.notes.push(written);
                self.step.chord = Some(ch);
                self.step_move_to(at, Some(pitch), cx);
            }
            // 화음을 연다
            (true, None) => {
                self.step.chord = Some(OpenChord {
                    track: c.track,
                    clip,
                    at,
                    len: u64::from(len),
                    notes: vec![written],
                });
                self.step.last = None;
                self.step_move_to(at, Some(pitch), cx);
            }
            // 화음의 마지막 음: 닫고 전진
            (false, Some(mut ch)) => {
                ch.notes.push(written);
                self.step.chord = Some(ch);
                self.step_close_chord(cx);
                let tick = self.pianoroll.cursor().tick;
                self.step_move_to(tick, Some(pitch), cx);
            }
            (false, None) => {
                let end = Tick::new(at.get() + u64::from(len));
                self.step.push_step(self.step_trail_key(cx), at, end);
                self.step_move_to(end, Some(pitch), cx);
                self.step.last = Some(LastStep {
                    track: c.track,
                    clip,
                    notes: vec![written],
                    end,
                });
            }
        }
    }

    /// 커서를 옮기고(음높이는 주면 그것으로) 보이게 한다.
    fn step_move_to(&mut self, tick: Tick, pitch: Option<Pitch>, cx: &mut Context<Self>) {
        let cursor = self.pianoroll.cursor();
        self.pianoroll.set_cursor(Cursor {
            tick,
            pitch: pitch.unwrap_or(cursor.pitch),
        });
        self.pianoroll.ensure_cursor_visible();
        cx.notify();
    }

    /// 노트 하나를 `at`(절대)에 쓰고 커서 뒤 노트를 `push`만큼 미는 편집을 계획한다(적용하지 않는다). 쓰기
    /// (`step_write`)와 배치 뷰 표시(`arrangement_step`)가 같은 계획을 쓴다(S3-T4c 리뷰 1 지적 1). 돌려주는 것은
    /// (편집, 있던 클립(새 클립이면 `None`), 쓸 노트(있던 클립이면 클립 기준, 새 클립이면 절대)).
    fn plan_step_write(
        project: &Project,
        track: TrackId,
        at: Tick,
        push: i64,
        len: u32,
        pitch: Pitch,
        overwrite: bool,
    ) -> Result<(Vec<Edit>, Option<ClipId>, Note), ModelError> {
        let t = project.track(track).ok_or(ModelError::UnknownTrack)?;
        let velocity = t.default_velocity();
        if let Some(Host::Clip { id, start }) = step_host(project, track, at) {
            let rel = at.get() - start;
            // 덮어쓰기는 밀지 않고 스텝 범위에서 시작하는 노트를 지운다(화음의 다음 음은 `push` = 0이라 지우지
            // 않는다, S3-T4b 결정 2절).
            let (by, remove) = if overwrite {
                let to = rel + u64::try_from(push).unwrap_or(0);
                (0, starting_in(project, track, id, rel, to))
            } else {
                (push, Vec::new())
            };
            let n = Note::new(Tick::new(rel), len, pitch, velocity)?;
            let s = Splice {
                at: rel,
                by,
                remove,
                insert: vec![n.clone()],
                ..Splice::default()
            };
            splice(project, track, id, &s).map(|edits| (edits, Some(id), n))
        } else {
            let n = Note::new(at, len, pitch, velocity)?;
            clip_for_notes(project, track, std::slice::from_ref(&n), at)
                .map(|edit| (vec![edit], None, n))
        }
    }

    /// 다음 음 키 하나(또는 조합 중이면 그 조합)의 확정이 쓸 (트랙, 자리, 밀기, 길이, 음높이). `step_key` →
    /// `step_commit`이 쓰기 전에 거치는 차례를 그대로 따른다(리뷰 1 지적 2, 리뷰 2 지적 1): MML 길이 대기를 먼저
    /// 확정하고(`step_settle_mml`), 다른 트랙의 화음은 닫아 커서가 화음 끝으로 가며(`step_close_chord`), 같은
    /// 트랙의 화음이면 화음 자리에 밀지 않고 쓴다. 조합이 없으면 지금 커서 음높이의 보통 음 키로 본다.
    fn next_step_write(&self) -> Option<(TrackId, Tick, i64, u32, Option<Pitch>)> {
        let length = match &self.step.mml {
            Some(m) if m.kind == MmlKind::Length => {
                mml_length(&m.digits, m.dotted).unwrap_or(self.step.length)
            }
            _ => self.step.length,
        };
        let cursor = self.pianoroll.cursor();
        let (track, triplet, half, pitch) = match &self.step.composing {
            Some(c) => (c.track, c.triplet, c.half, c.pitch()),
            None => (
                self.current_track()?,
                self.step.triplet_next,
                false,
                Some(cursor.pitch),
            ),
        };
        let len = step_ticks(length, triplet, half);
        let (at, push) = match &self.step.chord {
            Some(ch) if ch.track == track => (ch.at, 0),
            Some(ch) => (Tick::new(ch.at.get() + ch.len), i64::from(len)),
            None => (cursor.tick, i64::from(len)),
        };
        Some((track, at, push, len, pitch))
    }

    /// 노트 하나를 `at`(절대)에 쓰고 커서 뒤 노트를 `push`만큼 민다. 성공하면 (클립, 쓴 노트(클립 기준)).
    fn step_write(
        &mut self,
        track: TrackId,
        at: Tick,
        push: i64,
        len: u32,
        pitch: Pitch,
        cx: &mut Context<Self>,
    ) -> Option<(ClipId, Note)> {
        if self.document.read(cx).project().track(track).is_none() {
            self.say("Step: 트랙이 없다", cx);
            return None;
        }
        let planned = Self::plan_step_write(
            self.document.read(cx).project(),
            track,
            at,
            push,
            len,
            pitch,
            self.step.overwrite,
        );
        let (edits, clip, note) = match planned {
            Ok(p) => p,
            Err(e) => {
                self.say(format!("Step: 쓰지 못했다: {e}"), cx);
                return None;
            }
        };
        if !self.apply_edit("Step", edits, None, cx) {
            return None;
        }
        self.step_edited(cx);
        if let Some(id) = clip {
            return Some((id, note));
        }
        // 새 클립의 id는 적용한 뒤에 정해진다. 같은 트랙에 그 노트를 품은 클립은 하나뿐이다.
        let doc = self.document.read(cx);
        let (id, c) = doc
            .project()
            .track(track)?
            .clips()
            .find(|(_, c)| c.start() <= at && at.get() < c.end())?;
        let rel = note
            .with_start(Tick::new(at.get() - c.start().get()))
            .ok()?;
        Some((id, rel))
    }

    /// 자취의 열쇠: (현재 트랙, 문서 revision).
    fn step_trail_key(&self, cx: &Context<Self>) -> (Option<TrackId>, u64) {
        (self.current_track(), self.document.read(cx).revision())
    }

    /// Step이 문서를 바꿨다(`apply` 한 번 = revision 하나): 자취의 열쇠를 잇고, 노트 선택을 비운다(밀린 노트를
    /// 가리키는 선택이 남지 않게).
    fn step_edited(&mut self, cx: &mut Context<Self>) {
        let after = self.document.read(cx).revision();
        self.step
            .rekey(self.current_track(), after.saturating_sub(1), after);
        if !self.pianoroll.selection().is_empty() || self.pianoroll.anchor().is_some() {
            self.pianoroll
                .set_selection(crate::pianoroll::Selection::default());
            self.pianoroll.set_anchor(None);
            self.sync_selection_mode(cx);
        }
    }

    /// 미리듣기(PRE-1 「Step 입력 중 음 키」). 실패는 창마다 한 번만 알린다.
    fn step_sound(&mut self, track: TrackId, pitch: Pitch, cx: &mut Context<Self>) {
        let Some(t) = self.document.read(cx).project().track(track).cloned() else {
            return;
        };
        let length = AppSettings::get(cx).preview.length();
        let result = self.sound_note(
            &t,
            pitch,
            t.default_velocity(),
            length,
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

    // ---------- 음 키 ----------

    fn step_key(&mut self, key: &str, chord: bool, half: bool, cx: &mut Context<Self>) {
        if !self.in_step() {
            return;
        }
        // 다음 음 키는 앞 조합을 확정한다. 화음은 열린 채 둔다(이 음이 닫거나 잇는다).
        self.step_commit(cx);
        let Some(track) = self.current_track() else {
            self.say("Step: 트랙이 없다", cx);
            return;
        };
        let Some(semitone) = semitone_of_key(self.step.layout, key) else {
            return;
        };
        let semitone = i16::from(semitone);
        let octave = self.step.octave;
        let Some(pitch) = pitch_of(octave, semitone) else {
            self.say("Step: 음높이가 0–127을 벗어난다", cx);
            return;
        };
        let triplet = std::mem::take(&mut self.step.triplet_next);
        self.step.generation += 1;
        let generation = self.step.generation;
        // 계이름형은 친 글자, 건반형은 그 키의 음이름을 보인다(키 글자는 음이름이 아니다).
        let shown = match self.step.layout {
            KeyLayout::Solfege => key.to_ascii_lowercase(),
            KeyLayout::Piano => semitone_name(semitone).to_owned(),
        };
        self.step.composing = Some(Composing {
            track,
            semitone,
            shown,
            octave,
            chord,
            half,
            triplet,
            sounded: Some(pitch),
            generation,
        });
        self.step_sound(track, pitch, cx);
        Self::step_wait(generation, cx);
        cx.notify();
    }

    /// 옥타브 숫자 대기(설정 `input.octave_wait_ms`). 만료되면 그 세대의 조합을 확정한다.
    fn step_wait(generation: u64, cx: &mut Context<Self>) {
        let wait = Duration::from_millis(u64::from(AppSettings::get(cx).input.octave_wait_ms));
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |this, cx| {
                if this
                    .step
                    .composing
                    .as_ref()
                    .is_some_and(|c| c.generation == generation)
                {
                    this.step_commit(cx);
                }
            });
        })
        .detach();
    }

    fn step_note(&mut self, a: &step::Note, _: &mut Window, cx: &mut Context<Self>) {
        self.step_key(&a.0, false, false, cx);
    }

    fn step_chord(&mut self, a: &step::Chord, _: &mut Window, cx: &mut Context<Self>) {
        self.step_key(&a.0, true, false, cx);
    }

    fn step_half_note(&mut self, a: &step::HalfNote, _: &mut Window, cx: &mut Context<Self>) {
        self.step_key(&a.0, false, true, cx);
    }

    fn step_set_octave(&mut self, a: &step::SetOctave, _: &mut Window, cx: &mut Context<Self>) {
        if !self.in_step() {
            return;
        }
        let Some(octave) = u8::try_from(a.0.0).ok().filter(|o| *o <= OCTAVE_MAX) else {
            return;
        };
        self.step.octave = octave;
        if let Some(c) = &mut self.step.composing {
            c.octave = octave;
        }
        self.step_commit(cx);
        cx.notify();
    }

    fn step_accidental(&mut self, a: &step::Accidental, _: &mut Window, cx: &mut Context<Self>) {
        if !self.in_step() {
            return;
        }
        let Some(c) = &mut self.step.composing else {
            self.say("변화표는 음이름 바로 뒤에 친다", cx);
            return;
        };
        let (delta, mark) = match a.0 {
            AccidentalKind::Sharp => (1, '#'),
            AccidentalKind::Flat => (-1, '-'),
        };
        c.semitone += delta;
        c.shown.push(mark);
        // 변화표 뒤에도 옥타브 숫자를 기다린다.
        self.step.generation += 1;
        c.generation = self.step.generation;
        let generation = c.generation;
        Self::step_wait(generation, cx);
        cx.notify();
    }

    fn step_commit_key(&mut self, _: &step::Commit, _: &mut Window, cx: &mut Context<Self>) {
        if !self.in_step() {
            return;
        }
        self.step_commit(cx);
        self.step.prefix.clear();
        cx.notify();
    }

    // ---------- 길이·옥타브 ----------

    fn step_set_length(&mut self, a: &step::SetLength, _: &mut Window, cx: &mut Context<Self>) {
        self.step_length(StepLength::plain(a.0), cx);
    }

    fn step_set_dotted(
        &mut self,
        a: &step::SetDottedLength,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_length(
            StepLength {
                code: a.0,
                dotted: true,
            },
            cx,
        );
    }

    fn step_reset_length(&mut self, _: &step::ResetLength, _: &mut Window, cx: &mut Context<Self>) {
        let code = AppSettings::get(cx).input.step_default_length;
        self.step_length(StepLength::plain(code), cx);
    }

    fn step_length(&mut self, length: StepLength, cx: &mut Context<Self>) {
        if !self.in_step() {
            return;
        }
        self.step_settle(cx);
        self.step.length = length;
        // 앞의 `n`(아직 쓰지 않은 셋잇단 접두)은 표시에 남긴다(리뷰 1 제안 6).
        self.step.prefix.retain(|ch| ch == 'n');
        self.step.prefix.push(code_digit(length.code));
        cx.notify();
    }

    fn step_triplet(&mut self, _: &step::Triplet, _: &mut Window, cx: &mut Context<Self>) {
        if !self.in_step() {
            return;
        }
        // 화음은 닫는다(결정 5절). 화음 안의 다른 옥타브는 음 뒤 숫자로 친다(리뷰 1 지적 3).
        self.step_settle(cx);
        // `n`을 거듭 쳐도 셋잇단은 한 번이다. 표시도 한 번만(S3-T4b 리뷰 3 제안 3)
        if !self.step.triplet_next {
            self.step.prefix.push('n');
        }
        self.step.triplet_next = true;
        cx.notify();
    }

    fn step_octave_by(&mut self, delta: i8, cx: &mut Context<Self>) {
        if !self.in_step() {
            return;
        }
        self.step_settle(cx);
        match self.step.octave.checked_add_signed(delta) {
            Some(o) if o <= OCTAVE_MAX => self.step.octave = o,
            _ => self.say(format!("옥타브는 0–{OCTAVE_MAX}이다"), cx),
        }
        cx.notify();
    }

    fn step_octave_down(&mut self, _: &step::OctaveDown, _: &mut Window, cx: &mut Context<Self>) {
        self.step_octave_by(-1, cx);
    }

    fn step_octave_up(&mut self, _: &step::OctaveUp, _: &mut Window, cx: &mut Context<Self>) {
        self.step_octave_by(1, cx);
    }

    // ---------- 쉼표·지우기·이동 ----------

    fn step_rest(&mut self, _: &step::Rest, _: &mut Window, cx: &mut Context<Self>) {
        self.step_rest_of(false, cx);
    }

    /// vim `Shift+Space`: 현재 길이 절반의 쉼표 하나(S3-T4b 결정 3절).
    fn step_half_rest(&mut self, _: &step::HalfRest, _: &mut Window, cx: &mut Context<Self>) {
        self.step_rest_of(true, cx);
    }

    fn step_rest_of(&mut self, half: bool, cx: &mut Context<Self>) {
        if !self.in_step() {
            return;
        }
        self.step_settle(cx);
        let triplet = std::mem::take(&mut self.step.triplet_next);
        self.step.prefix.clear();
        let len = step_ticks(self.step.length, triplet, half);
        let at = self.pianoroll.cursor().tick;
        // 커서가 든 클립(끝 = 커서 포함)이면 커서 뒤 노트를 밀고, 쉼표가 클립 끝을 넘으면 클립을 늘린다(REQ 5.10,
        // 리뷰 1 지적 2). 틈에서는 클립을 만들지 않는다.
        if !self.step_rest_room(at, u64::from(len), cx) {
            return;
        }
        self.step.last = None;
        let end = Tick::new(at.get() + u64::from(len));
        self.step.push_step(self.step_trail_key(cx), at, end);
        self.step_move_to(end, None, cx);
    }

    /// 쉼표의 자리: 커서가 든 클립에서 `at` 이상의 노트를 `len`만큼 밀고 `at + len`까지 클립을 늘린다. 틈이거나
    /// 바꿀 것이 없으면 편집 없이 참. 거부되면 알리고 거짓.
    fn step_rest_room(&mut self, at: Tick, len: u64, cx: &mut Context<Self>) -> bool {
        let Some(track) = self.current_track() else {
            return true;
        };
        let Some(Host::Clip { id, start }) = step_host(self.document.read(cx).project(), track, at)
        else {
            return true;
        };
        let rel = at.get() - start;
        // 쉼표가 덮을 끝은 다음 클립 시작에서 자른다. 쉼표는 노트가 아니라 다음 클립과 겹칠 일이 없다(리뷰 2 지적 2).
        // 밀린 노트가 다음 클립에 닿는 것은 여전히 거부다.
        let next = {
            let doc = self.document.read(cx);
            doc.project().track(track).and_then(|t| {
                t.clips()
                    .map(|(_, c)| c.start().get())
                    .filter(|&s| s > start)
                    .min()
            })
        };
        let reach = next.map_or(rel + len, |n| (rel + len).min(n - start));
        let s = if self.step.overwrite {
            Splice {
                at: rel,
                remove: starting_in(self.document.read(cx).project(), track, id, rel, rel + len),
                reach,
                ..Splice::default()
            }
        } else {
            Splice {
                at: rel,
                by: i64::try_from(len).unwrap_or(i64::MAX),
                reach,
                ..Splice::default()
            }
        };
        let planned = splice(self.document.read(cx).project(), track, id, &s);
        match planned {
            Ok(edits) if edits.is_empty() => true,
            Ok(edits) => {
                let ok = self.apply_edit("Step", edits, None, cx);
                if ok {
                    self.step_edited(cx);
                }
                ok
            }
            Err(e) => {
                self.say(format!("Step: 쉼표 자리를 만들지 못했다: {e}"), cx);
                false
            }
        }
    }

    fn step_back(&mut self, _: &step::Back, _: &mut Window, cx: &mut Context<Self>) {
        if !self.in_step() {
            return;
        }
        // 조합·MML 접두 대기 중이면 그것만 버린다.
        if self.step_discard(cx) {
            return;
        }
        self.step_close_chord(cx);
        self.step.last = None;
        let old = self.pianoroll.cursor().tick;
        let plain = self.plain_step();
        let new = self
            .step
            .step_back_from(self.step_trail_key(cx), old, plain);
        if self.step_delete_span(new.get(), old.get(), cx) {
            self.step_move_to(new, None, cx);
        }
    }

    /// vim `Shift+Backspace`: 조합을 버리고 「마디 처음」까지 지운다(S3-T4b 결정 3절).
    fn step_back_to_bar_start(
        &mut self,
        _: &step::BackToBarStart,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.in_step() {
            return;
        }
        self.step_discard(cx);
        self.step_close_chord(cx);
        self.step.last = None;
        let old = self.pianoroll.cursor().tick;
        let new = bar_back(self.document.read(cx).project().meter_map(), old);
        // 커서 뒤가 될 지나온 스텝은 지운 자리라 버린다. 그 앞의 스텝은 위치가 그대로다. 지우기가 거부되면 자취도
        // 그대로 둔다(리뷰 1 제안 7). 열쇠는 지우기 전 판으로 맞춰 둔다(지우기가 열쇠를 이어 간다).
        let key = self.step_trail_key(cx);
        self.step.check_trail(key);
        if self.step_delete_span(new.get(), old.get(), cx) {
            self.step.drop_after(self.step_trail_key(cx), new);
            self.step_move_to(new, None, cx);
        }
    }

    /// 조합·MML 접두 대기를 버린다(노트를 쓰지 않는다). 버린 것이 있으면 참.
    fn step_discard(&mut self, cx: &mut Context<Self>) -> bool {
        let composing = self.step.composing.take().is_some();
        let mml = self.step.mml.take().is_some();
        if composing {
            self.step.prefix.clear();
        } else if mml {
            // 버린 것은 MML 대기뿐이다. 아직 쓰지 않은 `n`은 다음 음에 남으니 표시에도 남긴다(리뷰 2 제안 3).
            self.step.prefix.retain(|ch| ch == 'n');
        }
        if composing || mml {
            cx.notify();
        }
        composing || mml
    }

    /// [`new`, `old`)(절대)에서 시작하는 노트를 지우고 뒤 노트를 그만큼 당긴다(덮어쓰기면 당기지 않는다). 지울 스텝은
    /// 커서 바로 앞 틱을 품은 클립 안이다(클립 시작에서 자른다). 거부되면 알리고 거짓.
    fn step_delete_span(&mut self, new: u64, old: u64, cx: &mut Context<Self>) -> bool {
        let host = self.current_track().and_then(|track| {
            let doc = self.document.read(cx);
            let t = doc.project().track(track)?;
            let (id, c) = t
                .clips()
                .find(|(_, c)| old > 0 && c.start().get() < old && old <= c.end())?;
            Some((track, id, c.start().get(), c.notes().to_vec()))
        });
        let Some((track, id, start, notes)) = host else {
            return true;
        };
        let from = new.max(start) - start;
        let to = old - start;
        let by = if self.step.overwrite {
            0
        } else {
            -i64::try_from(to - from).unwrap_or(0)
        };
        let s = Splice {
            at: to,
            by,
            remove: notes
                .into_iter()
                .filter(|n| (from..to).contains(&n.start().get()))
                .collect(),
            ..Splice::default()
        };
        let planned = splice(self.document.read(cx).project(), track, id, &s);
        match planned {
            Ok(edits) if edits.is_empty() => true,
            Ok(edits) => {
                let ok = self.apply_edit("Step", edits, None, cx);
                if ok {
                    self.step_edited(cx);
                }
                ok
            }
            Err(e) => {
                self.say(format!("Step: 지우지 못했다: {e}"), cx);
                false
            }
        }
    }

    fn step_prev(&mut self, _: &step::Prev, _: &mut Window, cx: &mut Context<Self>) {
        if !self.in_step() {
            return;
        }
        self.step_settle(cx);
        self.step.last = None;
        let at = self.pianoroll.cursor().tick;
        let plain = self.plain_step();
        let back = self.step.step_back_from(self.step_trail_key(cx), at, plain);
        self.step_move_to(back, None, cx);
    }

    fn step_confirm(&mut self, _: &step::Confirm, _: &mut Window, cx: &mut Context<Self>) {
        if !self.in_step() {
            return;
        }
        self.step_settle_mml(cx);
        self.step.prefix.clear();
        if self.step.composing.is_some() {
            self.step_commit(cx);
            // 조합이 화음 음이었으면 화음까지 확정하고 전진한다(5.11 화음 줄).
            self.step_close_chord(cx);
        } else if self.step.chord.is_some() {
            self.step_close_chord(cx);
        } else {
            self.step.last = None;
            let at = self.pianoroll.cursor().tick;
            let end = Tick::new(at.get() + self.plain_step());
            self.step.push_step(self.step_trail_key(cx), at, end);
            self.step_move_to(end, None, cx);
        }
    }

    // ---------- 타이 ----------

    fn step_tie(&mut self, _: &step::Tie, _: &mut Window, cx: &mut Context<Self>) {
        if !self.in_step() {
            return;
        }
        self.step_settle(cx);
        let cursor = self.pianoroll.cursor().tick;
        let Some(last) = self
            .step
            .last
            .clone()
            .filter(|l| l.end == cursor && Some(l.track) == self.current_track())
        else {
            self.say("타이: 바로 앞에 친 음이 없다", cx);
            return;
        };
        let len = self.plain_step();
        let Ok(add) = u32::try_from(len) else {
            return;
        };
        let start = {
            let doc = self.document.read(cx);
            doc.project()
                .track(last.track)
                .and_then(|t| t.clip(last.clip))
                .map(|c| c.start().get())
        };
        // 직전 스텝의 노트가 지금도 커서를 넘어 끝나지 않아야 한다. 레가토 뒤처럼 끝이 커서 뒤로 갔으면 타이 대상이
        // 아니다(리뷰 1 지적 1). 절반 음으로 닫은 화음처럼 커서 앞에서 끝나는 노트는 그대로 늘린다(리뷰 2 지적 1).
        let Some(start) = start else {
            self.say("타이: 바로 앞에 친 음이 없다", cx);
            return;
        };
        // 직전 스텝은 있지만 끝이 커서 뒤인 노트가 있으면 알림을 나눈다(리뷰 3 제안 1).
        if last.notes.iter().any(|n| start + n.end() > cursor.get()) {
            self.say("타이: 직전 스텝에 커서 뒤에서 끝나는 노트가 있다", cx);
            return;
        }
        let replace: Result<Vec<(Note, Note)>, _> = last
            .notes
            .iter()
            .map(|n| {
                n.length()
                    .checked_add(add)
                    .ok_or(keyscore_core::ModelError::TickOverflow)
                    .and_then(|l| n.with_length(l))
                    .map(|to| (n.clone(), to))
            })
            .collect();
        let overwrite = self.step.overwrite;
        let planned = replace.and_then(|replace| {
            let at = cursor.get() - start;
            let doc = self.document.read(cx);
            let project = doc.project();
            // 덮어쓰기는 밀지 않고 늘어난 자리에서 시작하는 노트를 지운다(S3-T4b 결정 2절).
            let (by, remove) = if overwrite {
                (0, starting_in(project, last.track, last.clip, at, at + len))
            } else {
                (i64::from(add), Vec::new())
            };
            let s = Splice {
                at,
                by,
                remove,
                replace: replace.clone(),
                ..Splice::default()
            };
            splice(project, last.track, last.clip, &s).map(|e| (e, replace))
        });
        let (edits, replace) = match planned {
            Ok(p) => p,
            Err(e) => {
                self.say(format!("타이: {e}"), cx);
                return;
            }
        };
        if !self.apply_edit("타이", edits, None, cx) {
            return;
        }
        self.step_edited(cx);
        let end = Tick::new(cursor.get() + len);
        self.step.extend_step(self.step_trail_key(cx), cursor, end);
        self.step.last = Some(LastStep {
            notes: replace.into_iter().map(|(_, to)| to).collect(),
            end,
            ..last
        });
        self.step_move_to(end, None, cx);
    }

    // ---------- vim Step 표의 나머지 ----------

    /// vim `{` `}`: 조합 중인 음 하나의 옥타브만 바꾼다(스티키 아님, S3-T4b 결정 3절).
    fn step_octave_once(&mut self, a: &step::OctaveOnce, _: &mut Window, cx: &mut Context<Self>) {
        if !self.in_step() {
            return;
        }
        // MML 대기는 다른 Step 동작처럼 먼저 확정한다(리뷰 1 제안 6).
        self.step_settle_mml(cx);
        let Some(c) = &mut self.step.composing else {
            self.say("옥타브 ±1: 입력 중인 음이 없다", cx);
            return;
        };
        let moved = i8::try_from(a.0.0)
            .ok()
            .and_then(|d| c.octave.checked_add_signed(d))
            .filter(|o| *o <= OCTAVE_MAX);
        let Some(octave) = moved else {
            self.say(format!("옥타브는 0–{OCTAVE_MAX}이다"), cx);
            return;
        };
        let mark = if a.0.0 > 0 { '\'' } else { ',' };
        for _ in 0..a.0.0.unsigned_abs() {
            c.shown.push(mark);
        }
        c.octave = octave;
        // 바꾼 뒤에도 옥타브 숫자를 기다린다(변화표와 같다). 확정 때 바뀐 음을 들려준다.
        self.step.generation += 1;
        c.generation = self.step.generation;
        let generation = c.generation;
        Self::step_wait(generation, cx);
        cx.notify();
    }

    /// 입력 중인 음을 레가토로: 확정한 뒤 직전 스텝의 노트 끝을 같은 클립의 다음 노트 시작에 붙인다(S3-T4b 결정 3절).
    fn step_tie_legato(&mut self, _: &step::TieLegato, _: &mut Window, cx: &mut Context<Self>) {
        if !self.in_step() {
            return;
        }
        self.step_settle(cx);
        let cursor = self.pianoroll.cursor().tick;
        let Some(last) = self
            .step
            .last
            .clone()
            .filter(|l| l.end == cursor && Some(l.track) == self.current_track())
        else {
            self.say("레가토: 바로 앞에 친 음이 없다", cx);
            return;
        };
        let planned = plan_legato(
            self.document.read(cx).project(),
            last.track,
            last.clip,
            &last.notes,
        );
        let changed = match planned {
            Ok(Some(changed)) => changed,
            Ok(None) => {
                self.say("레가토: 바뀌는 노트가 없다", cx);
                return;
            }
            Err(e) => {
                self.say(format!("레가토: {e}"), cx);
                return;
            }
        };
        if !self.apply_edit("레가토", changed.edits, None, cx) {
            return;
        }
        self.step_edited(cx);
        // 직전 스텝은 바뀐 노트로 이어 간다(다시 부르면 바뀔 것이 없다고 알린다).
        let notes = last
            .notes
            .iter()
            .map(|n| {
                changed
                    .moved
                    .iter()
                    .find(|(from, _)| from == n)
                    .map_or_else(|| n.clone(), |(_, to)| to.clone())
            })
            .collect();
        self.step.last = Some(LastStep { notes, ..last });
    }

    /// vim `Shift+Enter`: 입력을 마치고(Normal로) 커서가 든 마디의 처음부터 재생한다(S3-T4b 결정 3절).
    fn step_preview_from_bar(
        &mut self,
        _: &step::PreviewFromBar,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.in_step() {
            return;
        }
        self.step_settle(cx);
        let at = self.pianoroll.cursor().tick;
        let from = bar_back(self.document.read(cx).project().meter_map(), at);
        self.apply_mode_event(ModeEvent::ToNormal, window, cx);
        self.play_from(from, cx);
    }

    // ---------- MML 호환(계이름 레이아웃) ----------

    /// `o`·`l`: 숫자를 기다리는 MML 접두를 연다. 조합과 화음은 먼저 확정한다(S3-T4b 결정 4절).
    fn step_mml_open(&mut self, kind: MmlKind, cx: &mut Context<Self>) {
        if !self.in_step() {
            return;
        }
        // 건반형에는 MML 숫자 바인딩이 없다. 팔레트로 불러도 열지 않는다(리뷰 1 지적 2).
        if self.step.layout != KeyLayout::Solfege {
            self.say("MML(o·l)은 계이름 레이아웃에서만 쓴다", cx);
            return;
        }
        self.step_settle(cx);
        // 아직 쓰지 않은 셋잇단 접두 `n`은 표시에 남긴다(길이 코드와 같다, 리뷰 1 제안 5).
        self.step.prefix.retain(|ch| ch == 'n');
        self.step.mml = Some(MmlInput {
            kind,
            digits: String::new(),
            dotted: false,
        });
        cx.notify();
    }

    fn step_mml_octave(&mut self, _: &step::MmlOctave, _: &mut Window, cx: &mut Context<Self>) {
        self.step_mml_open(MmlKind::Octave, cx);
    }

    fn step_mml_length(&mut self, _: &step::MmlLength, _: &mut Window, cx: &mut Context<Self>) {
        self.step_mml_open(MmlKind::Length, cx);
    }

    fn step_mml_digit(&mut self, a: &step::MmlDigit, _: &mut Window, cx: &mut Context<Self>) {
        if !self.in_step() {
            return;
        }
        let Some(digit) = u8::try_from(a.0.0).ok().filter(|d| *d <= 9) else {
            return;
        };
        let Some(m) = &mut self.step.mml else {
            return;
        };
        match m.kind {
            // 옥타브는 한 자리라 곧바로 끝난다.
            MmlKind::Octave => {
                self.step.mml = None;
                self.step.octave = digit.min(OCTAVE_MAX);
            }
            // `l16`을 받으려고 숫자로는 끝내지 않는다. 세 자리를 넘는 값은 어차피 틀렸으니 더 쌓지 않는다.
            MmlKind::Length => {
                if m.digits.len() < 3 && !m.dotted {
                    m.digits.push(char::from(b'0' + digit));
                }
            }
        }
        cx.notify();
    }

    fn step_mml_dot(&mut self, _: &step::MmlDot, _: &mut Window, cx: &mut Context<Self>) {
        if !self.in_step() {
            return;
        }
        if let Some(m) = &mut self.step.mml
            && m.kind == MmlKind::Length
        {
            m.dotted = true;
            cx.notify();
        }
    }

    /// MML 접두 대기를 확정한다: `l`은 길이를 바꾸고, 숫자가 없거나 틀리면 알린다.
    fn step_settle_mml(&mut self, cx: &mut Context<Self>) {
        let Some(m) = self.step.mml.take() else {
            return;
        };
        cx.notify();
        match m.kind {
            MmlKind::Octave => self.say("MML: o 뒤에 옥타브 숫자(0–9)를 친다", cx),
            MmlKind::Length => match mml_length(&m.digits, m.dotted) {
                Some(length) => self.step.length = length,
                None => self.say(
                    format!(
                        "MML: l 뒤에는 1 2 4 8 16 32 64 중 하나(점음표는 뒤에 .)를 친다: {}",
                        m.shown()
                    ),
                    cx,
                ),
            },
        }
    }

    // ---------- 진입 위치(vim i a I A R) ----------

    /// 진입 위치로 커서를 옮기고 Step에 들어간다. FSM이 Step으로 가지 못하면 아무것도 하지 않는다. 이미 Step이면
    /// 조합을 확정하고 같은 규칙으로 옮긴 뒤 덮어쓰기 여부만 바꾼다(S3-T4b 결정 1절).
    fn step_enter(
        &mut self,
        entry: Entry,
        overwrite: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.mode_state().apply(ModeEvent::Enter(Mode::Step)).mode() != Mode::Step {
            return;
        }
        if self.in_step() {
            self.step_settle(cx);
        }
        let cursor = self.pianoroll.cursor();
        let tick = self.step_entry_tick(entry, cursor.tick, cx);
        if tick != cursor.tick {
            self.pianoroll.set_cursor(Cursor {
                tick,
                pitch: cursor.pitch,
            });
            self.pianoroll.ensure_cursor_visible();
        }
        self.apply_mode_event(ModeEvent::Enter(Mode::Step), window, cx);
        self.step.overwrite = overwrite;
        cx.notify();
    }

    fn step_entry_tick(&self, entry: Entry, tick: Tick, cx: &Context<Self>) -> Tick {
        let doc = self.document.read(cx);
        let meter = doc.project().meter_map();
        match entry {
            Entry::Cursor => tick,
            Entry::AfterNote => self
                .note_under_cursor(cx)
                .and_then(|(track, clip, note)| {
                    let start = doc.project().track(track)?.clip(clip)?.start().get();
                    Some(Tick::new(start + note.end()))
                })
                .unwrap_or(tick),
            Entry::BarStart => meter.bar_start(meter.position(tick).bar()).unwrap_or(tick),
            Entry::BarEnd => meter
                .bar_start(meter.position(tick).bar() + 1)
                .unwrap_or(tick),
        }
    }

    fn enter_step(&mut self, _: &mode::Step, window: &mut Window, cx: &mut Context<Self>) {
        self.step_enter(Entry::Cursor, false, window, cx);
    }

    fn enter_step_after_note(
        &mut self,
        _: &mode::StepAfterNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_enter(Entry::AfterNote, false, window, cx);
    }

    fn enter_step_at_bar_start(
        &mut self,
        _: &mode::StepAtBarStart,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_enter(Entry::BarStart, false, window, cx);
    }

    fn enter_step_at_bar_end(
        &mut self,
        _: &mode::StepAtBarEnd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_enter(Entry::BarEnd, false, window, cx);
    }

    fn enter_step_overwrite(
        &mut self,
        _: &mode::StepOverwrite,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_enter(Entry::Cursor, true, window, cx);
    }

    /// 처리기를 단다(`mode_handlers`에서).
    pub(crate) fn step_handlers(element: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        element
            .on_action(cx.listener(Self::step_note))
            .on_action(cx.listener(Self::step_chord))
            .on_action(cx.listener(Self::step_half_note))
            .on_action(cx.listener(Self::step_set_octave))
            .on_action(cx.listener(Self::step_accidental))
            .on_action(cx.listener(Self::step_commit_key))
            .on_action(cx.listener(Self::step_set_length))
            .on_action(cx.listener(Self::step_set_dotted))
            .on_action(cx.listener(Self::step_reset_length))
            .on_action(cx.listener(Self::step_triplet))
            .on_action(cx.listener(Self::step_octave_down))
            .on_action(cx.listener(Self::step_octave_up))
            .on_action(cx.listener(Self::step_rest))
            .on_action(cx.listener(Self::step_back))
            .on_action(cx.listener(Self::step_prev))
            .on_action(cx.listener(Self::step_confirm))
            .on_action(cx.listener(Self::step_tie))
            .on_action(cx.listener(Self::step_half_rest))
            .on_action(cx.listener(Self::step_back_to_bar_start))
            .on_action(cx.listener(Self::step_octave_once))
            .on_action(cx.listener(Self::step_tie_legato))
            .on_action(cx.listener(Self::step_preview_from_bar))
            .on_action(cx.listener(Self::step_mml_octave))
            .on_action(cx.listener(Self::step_mml_length))
            .on_action(cx.listener(Self::step_mml_digit))
            .on_action(cx.listener(Self::step_mml_dot))
            .on_action(cx.listener(Self::enter_step))
            .on_action(cx.listener(Self::enter_step_after_note))
            .on_action(cx.listener(Self::enter_step_at_bar_start))
            .on_action(cx.listener(Self::enter_step_at_bar_end))
            .on_action(cx.listener(Self::enter_step_overwrite))
    }
}
