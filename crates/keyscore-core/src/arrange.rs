//! 배치 뷰 클립 조작의 계획 함수(S4-T2b, REQ 5.10·7.5).
//!
//! 키 하나가 낼 편집 묶음을 프로젝트와 대상 클립만으로 계획한다. 프로젝트는 바꾸지 않는다. 규칙은 결정
//! `docs/decisions/2026-12-11-s4-t2-clip-operations.md` 4절.

use crate::{Clip, ClipId, Edit, MeterMap, ModelError, Project, Tick, TrackId};

/// 대상 클립(트랙, 클립).
pub type ClipRef = (TrackId, ClipId);

/// 계획을 세울 수 없는 이유.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ArrangeError {
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error("대상 클립이 없다")]
    NoClips,
    #[error("곡 처음 앞으로는 옮길 수 없다")]
    BeforeStart,
    #[error("그쪽에 트랙이 없다")]
    NoTrack,
    #[error("클립이 한 마디보다 짧아진다")]
    TooShort,
    #[error("커서가 클립 안쪽(시작·끝이 아닌 곳)에 있어야 한다")]
    NotInsideClip,
    #[error("합칠 이웃 클립이 없다")]
    NothingToJoin,
}

/// 채널이나 포트가 달라지는 트랙 옮기기(경고용).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackChange {
    pub from: TrackId,
    pub to: TrackId,
}

/// 놓기가 클립을 둔 자리.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub track: TrackId,
    pub start: Tick,
}

#[must_use]
pub fn next_bar_line(meter: &MeterMap, tick: Tick) -> Option<Tick> {
    todo!("{meter:?} {tick:?}")
}

#[must_use]
pub fn prev_bar_line(meter: &MeterMap, tick: Tick) -> Option<Tick> {
    todo!("{meter:?} {tick:?}")
}

/// # Errors
///
/// 계획할 수 없으면 [`ArrangeError`].
pub fn plan_nudge(
    project: &Project,
    targets: &[ClipRef],
    later: bool,
) -> Result<Vec<Edit>, ArrangeError> {
    todo!("{project:?} {targets:?} {later}")
}

/// # Errors
///
/// 계획할 수 없으면 [`ArrangeError`].
pub fn plan_move_track(
    project: &Project,
    targets: &[ClipRef],
    down: bool,
) -> Result<(Vec<Edit>, Vec<TrackChange>), ArrangeError> {
    todo!("{project:?} {targets:?} {down}")
}

/// # Errors
///
/// 계획할 수 없으면 [`ArrangeError`].
pub fn plan_trim_end(
    project: &Project,
    targets: &[ClipRef],
    longer: bool,
) -> Result<Vec<Edit>, ArrangeError> {
    todo!("{project:?} {targets:?} {longer}")
}

/// # Errors
///
/// 계획할 수 없으면 [`ArrangeError`].
pub fn plan_trim_start(
    project: &Project,
    targets: &[ClipRef],
    earlier: bool,
) -> Result<Vec<Edit>, ArrangeError> {
    todo!("{project:?} {targets:?} {earlier}")
}

/// # Errors
///
/// 계획할 수 없으면 [`ArrangeError`].
pub fn plan_delete(project: &Project, targets: &[ClipRef]) -> Result<Vec<Edit>, ArrangeError> {
    todo!("{project:?} {targets:?}")
}

/// # Errors
///
/// 계획할 수 없으면 [`ArrangeError`].
pub fn plan_split(project: &Project, track: TrackId, at: Tick) -> Result<Vec<Edit>, ArrangeError> {
    todo!("{project:?} {track:?} {at:?}")
}

/// # Errors
///
/// 계획할 수 없으면 [`ArrangeError`].
pub fn plan_join(project: &Project, targets: &[ClipRef]) -> Result<Vec<Edit>, ArrangeError> {
    todo!("{project:?} {targets:?}")
}

/// # Errors
///
/// 계획할 수 없으면 [`ArrangeError`].
pub fn plan_place(
    project: &Project,
    items: Vec<(TrackId, Clip)>,
) -> Result<(Vec<Edit>, Vec<Placement>), ArrangeError> {
    todo!("{project:?} {items:?}")
}

#[must_use]
pub fn duplicate_offset(meter: &MeterMap, start: Tick, end: u64) -> u64 {
    todo!("{meter:?} {start:?} {end}")
}

/// # Errors
///
/// 계획할 수 없으면 [`ArrangeError`].
pub fn plan_duplicate(
    project: &Project,
    targets: &[ClipRef],
) -> Result<(Vec<Edit>, Vec<Placement>), ArrangeError> {
    todo!("{project:?} {targets:?}")
}
