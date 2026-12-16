//! 배치 뷰 클립 조작의 계획 함수(S4-T2b, REQ 5.10·7.5).
//!
//! 키 하나가 낼 편집 묶음을 프로젝트와 대상 클립만으로 계획한다. 프로젝트는 바꾸지 않는다. 규칙은 결정
//! `docs/decisions/2026-12-11-s4-t2-clip-operations.md` 4절.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::{
    Clip, ClipId, ClipMove, Document, Edit, MeterMap, ModelError, Project, Tick, Track, TrackId,
};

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

/// `tick` 뒤(초과)의 첫 마디 시작. u64를 넘으면 `None`.
#[must_use]
pub fn next_bar_line(meter: &MeterMap, tick: Tick) -> Option<Tick> {
    let bar = meter.position(tick).bar();
    meter.bar_start(bar.checked_add(1)?)
}

/// `tick` 앞(미만)의 마지막 마디 시작. 틱 0이면 `None`.
#[must_use]
pub fn prev_bar_line(meter: &MeterMap, tick: Tick) -> Option<Tick> {
    let bar = meter.position(tick).bar();
    match meter.bar_start(bar) {
        Some(start) if start < tick => Some(start),
        _ => meter.bar_start(bar.checked_sub(1)?),
    }
}

/// 대상 클립을 찾는다. 비었으면 [`ArrangeError::NoClips`], 같은 클립이 두 번이면 `DuplicateClipId`,
/// 없는 트랙·클립이면 그 오류. 조용히 건너뛰지 않는다.
fn lookup<'p>(
    project: &'p Project,
    targets: &[ClipRef],
) -> Result<Vec<(ClipRef, &'p Clip)>, ArrangeError> {
    if targets.is_empty() {
        return Err(ArrangeError::NoClips);
    }
    let mut seen = HashSet::new();
    targets
        .iter()
        .map(|&(track, id)| {
            if !seen.insert(id) {
                return Err(ModelError::DuplicateClipId.into());
            }
            let clip = project
                .track(track)
                .ok_or(ModelError::UnknownTrack)?
                .clip(id)
                .ok_or(ModelError::UnknownClip)?;
            Ok(((track, id), clip))
        })
        .collect()
}

/// 계획한 편집을 프로젝트 사본에 적용해 본다. 계획 함수가 Ok를 돌려주면 적용도 성공한다는 약속을 여기서
/// 지킨다(겹침·넘침 같은 모델 검사를 계획 쪽에서 다시 구현하지 않는다). 키 한 번에 한 번이라 사본 비용은
/// 문제가 되지 않는다.
fn checked(project: &Project, edits: Vec<Edit>) -> Result<Vec<Edit>, ArrangeError> {
    let mut scratch = Document::new(project.clone(), usize::MAX)?;
    scratch.apply(edits.clone(), None)?;
    Ok(edits)
}

/// 클립 밀기(`Alt+h/l`, 결정 4절 1·2). 대상 가운데 가장 이른 시작을 다음(앞) 마디선으로 옮기는 차이를 모든
/// 대상에 똑같이 더한다(상대 위치 유지). 마디 중간에서 시작한 기준은 먼저 마디선으로 붙는다.
///
/// # Errors
///
/// 대상이 없거나 잘못되면 그 오류, 0 앞이면 [`ArrangeError::BeforeStart`], 대상 밖 클립과 겹치면
/// `Model(ClipOverlap)`, 넘치면 `Model(TickOverflow)`.
pub fn plan_nudge(
    project: &Project,
    targets: &[ClipRef],
    later: bool,
) -> Result<Vec<Edit>, ArrangeError> {
    let mut clips = lookup(project, targets)?;
    let anchor = clips
        .iter()
        .map(|(_, c)| c.start())
        .min()
        .ok_or(ArrangeError::NoClips)?;
    let meter = project.meter_map();
    let edits = if later {
        let to = next_bar_line(meter, anchor).ok_or(ModelError::TickOverflow)?;
        let delta = to.get() - anchor.get();
        // 뒤로 밀 때는 늦은 클립부터 옮겨야 대상끼리 지나가며 겹치지 않는다.
        clips.sort_by_key(|(_, c)| std::cmp::Reverse(c.start()));
        clips
            .iter()
            .map(|(r, c)| {
                Ok(Edit::MoveClip {
                    track: r.0,
                    id: r.1,
                    to: c.start().checked_add(delta)?,
                })
            })
            .collect::<Result<Vec<_>, ModelError>>()?
    } else {
        let to = prev_bar_line(meter, anchor).ok_or(ArrangeError::BeforeStart)?;
        let delta = anchor.get() - to.get();
        clips.sort_by_key(|(_, c)| c.start());
        clips
            .iter()
            .map(|(r, c)| Edit::MoveClip {
                track: r.0,
                id: r.1,
                // 기준이 가장 이르므로 모든 대상의 시작 ≥ delta다.
                to: Tick::new(c.start().get() - delta),
            })
            .collect()
    };
    checked(project, edits)
}

/// 출력(채널·포트)이 다른가.
fn output_differs(a: &Track, b: &Track) -> bool {
    a.channel() != b.channel() || a.port() != b.port()
}

/// 트랙 옮기기(`Alt+j/k`). 대상마다 바로 아래(위) 트랙의 같은 시작으로, id 그대로. 출력이 달라지는 (출발,
/// 도착) 쌍을 돌려준다(결정 4절 3, 거부하지 않고 경고).
///
/// # Errors
///
/// 맨 아래(위)를 넘으면 [`ArrangeError::NoTrack`], 목적지에서 겹치면 `Model(ClipOverlap)`.
pub fn plan_move_track(
    project: &Project,
    targets: &[ClipRef],
    down: bool,
) -> Result<(Vec<Edit>, Vec<TrackChange>), ArrangeError> {
    let clips = lookup(project, targets)?;
    let tracks = project.tracks();
    let mut moves = Vec::with_capacity(clips.len());
    for ((track, id), clip) in clips {
        let index = project.track_index(track).ok_or(ModelError::UnknownTrack)?;
        let to = if down {
            index.checked_add(1).filter(|i| *i < tracks.len())
        } else {
            index.checked_sub(1)
        }
        .ok_or(ArrangeError::NoTrack)?;
        moves.push((index, to, id, clip.start()));
    }
    // 아래로 옮길 때는 아래 트랙의 대상부터 비켜야 위 트랙의 대상이 들어갈 수 있다(위로는 반대).
    moves.sort_by_key(|m| m.0);
    if down {
        moves.reverse();
    }
    let mut changes: Vec<TrackChange> = Vec::new();
    let edits = moves
        .iter()
        .map(|&(from, to, id, start)| {
            let change = TrackChange {
                from: tracks[from].id(),
                to: tracks[to].id(),
            };
            if output_differs(&tracks[from], &tracks[to]) && !changes.contains(&change) {
                changes.push(change);
            }
            Edit::MoveClipToTrack {
                from: change.from,
                id,
                to: change.to,
                start,
            }
        })
        .collect();
    Ok((checked(project, edits)?, changes))
}

/// 끝 트림(`Alt+Shift+h/l`). 대상마다 끝을 다음(앞) 마디선으로. 줄인 끝이 시작 이하이면 거부.
///
/// # Errors
///
/// 짧아지면 [`ArrangeError::TooShort`], 겹치면 `Model(ClipOverlap)`, 넘치면 `Model(TickOverflow)`.
pub fn plan_trim_end(
    project: &Project,
    targets: &[ClipRef],
    longer: bool,
) -> Result<Vec<Edit>, ArrangeError> {
    let meter = project.meter_map();
    let edits = lookup(project, targets)?
        .into_iter()
        .map(|((track, id), clip)| {
            let end = Tick::new(clip.end());
            let new_end = if longer {
                next_bar_line(meter, end).ok_or(ModelError::TickOverflow)?
            } else {
                prev_bar_line(meter, end)
                    .filter(|e| *e > clip.start())
                    .ok_or(ArrangeError::TooShort)?
            };
            Ok(Edit::SetClipBounds {
                track,
                id,
                start: clip.start(),
                length: new_end.get() - clip.start().get(),
            })
        })
        .collect::<Result<Vec<_>, ArrangeError>>()?;
    checked(project, edits)
}

/// 시작 트림(`Alt+Ctrl+h/l`). 대상마다 시작을 앞(다음) 마디선으로. 끝은 그대로다.
///
/// # Errors
///
/// 0 앞이면 [`ArrangeError::BeforeStart`], 끝 이상이 되면 [`ArrangeError::TooShort`], 겹치면
/// `Model(ClipOverlap)`. 다음 마디선이 u64를 넘으면(u64 끝의 마지막 마디) `Model(TickOverflow)`.
pub fn plan_trim_start(
    project: &Project,
    targets: &[ClipRef],
    earlier: bool,
) -> Result<Vec<Edit>, ArrangeError> {
    let meter = project.meter_map();
    let edits = lookup(project, targets)?
        .into_iter()
        .map(|((track, id), clip)| {
            let new_start = if earlier {
                prev_bar_line(meter, clip.start()).ok_or(ArrangeError::BeforeStart)?
            } else {
                Some(next_bar_line(meter, clip.start()).ok_or(ModelError::TickOverflow)?)
                    .filter(|s| s.get() < clip.end())
                    .ok_or(ArrangeError::TooShort)?
            };
            Ok(Edit::SetClipBounds {
                track,
                id,
                start: new_start,
                length: clip.end() - new_start.get(),
            })
        })
        .collect::<Result<Vec<_>, ArrangeError>>()?;
    checked(project, edits)
}

/// 지우기(`Delete`·`x`·`Cmd+X`). 뒤 클립을 당기지 않는다(결정 4절 8).
///
/// # Errors
///
/// 대상이 없거나 잘못되면 그 오류.
pub fn plan_delete(project: &Project, targets: &[ClipRef]) -> Result<Vec<Edit>, ArrangeError> {
    let edits = lookup(project, targets)?
        .into_iter()
        .map(|((track, id), _)| Edit::RemoveClip { track, id })
        .collect();
    Ok(edits)
}

/// 분할(`/`). 트랙에서 `at`을 품은 클립을 `at`에서 나눈다(결정 4절 6).
///
/// # Errors
///
/// `at`이 어느 클립의 안쪽(시작·끝이 아닌 곳)도 아니면 [`ArrangeError::NotInsideClip`].
pub fn plan_split(project: &Project, track: TrackId, at: Tick) -> Result<Vec<Edit>, ArrangeError> {
    let t = project.track(track).ok_or(ModelError::UnknownTrack)?;
    let (id, _) = t
        .clips_ending_after(at.get())
        .next()
        .filter(|(_, c)| c.start() < at)
        .ok_or(ArrangeError::NotInsideClip)?;
    checked(project, vec![Edit::SplitClip { track, id, at }])
}

/// 합치기(`Cmd+J`, 결정 4절 7). 대상이 둘 이상이면 트랙마다 바로 이웃한(사이에 다른 클립이 없는) 대상의
/// 연속 구간을 하나로. 하나면 그 클립과 다음 클립.
///
/// # Errors
///
/// 합칠 것이 없으면 [`ArrangeError::NothingToJoin`].
pub fn plan_join(project: &Project, targets: &[ClipRef]) -> Result<Vec<Edit>, ArrangeError> {
    let clips = lookup(project, targets)?;
    let mut edits = Vec::new();
    if clips.len() == 1 {
        let ((track, left), _) = clips[0];
        let right = project
            .track(track)
            .and_then(|t| t.next_clip(left))
            .ok_or(ArrangeError::NothingToJoin)?;
        edits.push(Edit::JoinClips { track, left, right });
    } else {
        let mut by_track: BTreeMap<TrackId, BTreeSet<ClipId>> = BTreeMap::new();
        for ((track, id), _) in &clips {
            by_track.entry(*track).or_default().insert(*id);
        }
        for (track, chosen) in by_track {
            let t = project.track(track).ok_or(ModelError::UnknownTrack)?;
            let mut left: Option<ClipId> = None;
            for (id, _) in t.clips() {
                if !chosen.contains(&id) {
                    left = None;
                    continue;
                }
                match left {
                    // 앞 대상에 합친다. 합친 클립은 왼쪽 id를 지키므로 구간의 첫 클립이 계속 왼쪽이다.
                    Some(l) => edits.push(Edit::JoinClips {
                        track,
                        left: l,
                        right: id,
                    }),
                    None => left = Some(id),
                }
            }
        }
        if edits.is_empty() {
            return Err(ArrangeError::NothingToJoin);
        }
    }
    checked(project, edits)
}

/// 놓기(붙여넣기·복제의 공통, 결정 4절 4). `items`는 놓을 사본과 목적지 트랙이며 시작은 놓고 싶은 절대
/// 자리다. 기준 자리(가장 이른 시작)가 어느 목적지 트랙에서 클립 한가운데이면 그 클립 끝으로 옮기고(다시
/// 걸리지 않을 때까지) 모든 항목을 같은 양만큼 민다. 그다음 트랙마다 놓을 클립의 가장 늦은 끝이 기준 자리
/// 뒤 첫 기존 클립의 시작을 넘으면, 그 트랙의 기준 자리 뒤 기존 클립 전부를 넘는 만큼 함께 민다(간격 유지).
/// 놓인 자리를 `items` 순서로 돌려준다.
///
/// # Errors
///
/// 항목이 없으면 [`ArrangeError::NoClips`], 없는 트랙이면 `Model(UnknownTrack)`, 항목끼리 겹치거나
/// 넘치면 그 모델 오류.
pub fn plan_place(
    project: &Project,
    items: Vec<(TrackId, Clip)>,
) -> Result<(Vec<Edit>, Vec<Placement>), ArrangeError> {
    let first = items
        .iter()
        .map(|(_, c)| c.start())
        .min()
        .ok_or(ArrangeError::NoClips)?;
    let mut dests: Vec<&Track> = Vec::new();
    for (track, _) in &items {
        let t = project.track(*track).ok_or(ModelError::UnknownTrack)?;
        if !dests.iter().any(|d| d.id() == t.id()) {
            dests.push(t);
        }
    }
    // 기준 자리를 클립 한가운데에서 빼낸다. 옮길 때마다 기준이 늘어나고 클립 수는 유한하므로 끝난다.
    let mut anchor = first.get();
    loop {
        let straddled = dests
            .iter()
            .filter_map(|t| {
                t.clips_ending_after(anchor)
                    .next()
                    .filter(|(_, c)| c.start().get() < anchor)
                    .map(|(_, c)| c.end())
            })
            .max();
        match straddled {
            Some(end) => anchor = end,
            None => break,
        }
    }
    let shift = anchor - first.get();
    let placed: Vec<(TrackId, Clip)> = items
        .into_iter()
        .map(|(track, c)| Ok((track, c.relocated(c.start().checked_add(shift)?)?)))
        .collect::<Result<_, ModelError>>()?;
    let mut edits = Vec::new();
    for t in &dests {
        let latest_end = placed
            .iter()
            .filter(|(track, _)| *track == t.id())
            .map(|(_, c)| c.end())
            .max()
            .unwrap_or(anchor);
        let later: Vec<(ClipId, &Clip)> = t
            .clips_ending_after(anchor)
            .filter(|(_, c)| c.start().get() >= anchor)
            .collect();
        let Some(first_later) = later.first().map(|(_, c)| c.start().get()) else {
            continue;
        };
        if latest_end <= first_later {
            continue;
        }
        let push = latest_end - first_later;
        // 늦은 클립부터 옮겨야 서로 지나가며 겹치지 않는다.
        for (id, c) in later.iter().rev() {
            edits.push(Edit::MoveClip {
                track: t.id(),
                id: *id,
                to: c.start().checked_add(push)?,
            });
        }
    }
    let placements = placed
        .iter()
        .map(|(track, c)| Placement {
            track: *track,
            start: c.start(),
        })
        .collect();
    edits.extend(placed.into_iter().map(|(track, c)| Edit::InsertClip {
        track,
        clip: Box::new(c),
    }));
    Ok((checked(project, edits)?, placements))
}

/// 클립 드래그 본체 이동의 계획(S4-T4b).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DragPlan {
    /// 적용할 편집(하나의 [`Edit::MoveClips`]).
    pub edits: Vec<Edit>,
    /// 옮긴 대상의 새 자리(트랙, id), 대상 순서대로.
    pub moved: Vec<ClipRef>,
    /// 출력(채널·포트)이 달라지는 (출발, 도착) 쌍(경고용).
    pub changes: Vec<TrackChange>,
}

/// 클립 드래그 본체 이동(결정 `2026-12-15-s4-t4-clip-mouse.md` 5절 7).
///
/// 기준 자리는 모든 대상의 가장 이른 새 시작 하나다(붙여넣기와 같다). 그래서 어느 목적지 트랙에서 기준 자리가
/// 대상 밖 클립 한가운데이면, 겹치지 않는 대상까지 모두 그 클립 끝으로 더 간다. `dt`·`dtrack`이 모두 0이어도
/// 같은 규칙으로 계획한다(앱은 Δ 0이면 부르지 않는다).
///
/// # Errors
///
/// 대상이 잘못되면 그 오류, 0 앞이면 [`ArrangeError::BeforeStart`], 트랙 범위 밖이면 [`ArrangeError::NoTrack`].
pub fn plan_drag_move(
    project: &Project,
    targets: &[ClipRef],
    dt: i64,
    dtrack: i64,
) -> Result<DragPlan, ArrangeError> {
    let clips = lookup(project, targets)?;
    let shifted = shifted(project, &clips, dt, dtrack)?;
    let moving: HashSet<ClipId> = targets.iter().map(|r| r.1).collect();
    let mut dests: Vec<&Track> = Vec::new();
    for (to, _) in &shifted {
        let t = project.track(*to).ok_or(ModelError::UnknownTrack)?;
        if !dests.iter().any(|d| d.id() == t.id()) {
            dests.push(t);
        }
    }
    // 대상 밖 클립만 본다(대상은 자기 옛 자리를 막지 않는다, 5절 7)
    let others = |t: &'_ Track, from: u64| -> Vec<(ClipId, Tick, u64)> {
        t.clips_ending_after(from)
            .filter(|(id, _)| !moving.contains(id))
            .map(|(id, c)| (id, c.start(), c.end()))
            .collect()
    };
    let first = shifted
        .iter()
        .map(|(_, s)| s.get())
        .min()
        .ok_or(ArrangeError::NoClips)?;
    let anchor = straddle_free(&dests, first, |t, at| {
        others(t, at)
            .first()
            .filter(|(_, s, _)| s.get() < at)
            .map(|(_, _, e)| *e)
    });
    let shift = anchor - first;
    let mut moves = Vec::with_capacity(clips.len());
    let mut refs = Vec::with_capacity(clips.len());
    let mut changes: Vec<TrackChange> = Vec::new();
    for (((from, id), clip), (to, start)) in clips.iter().zip(&shifted) {
        let start = start.checked_add(shift)?;
        // 숨김 꼬리까지 u64 안인지(적용 검사와 같은 오류를 계획에서 낸다)
        start.checked_add(clip.extent())?;
        moves.push(ClipMove {
            from: *from,
            id: *id,
            to: *to,
            start,
        });
        refs.push((*to, *id));
        let change = TrackChange {
            from: *from,
            to: *to,
        };
        let (a, b) = (
            project.track(*from).ok_or(ModelError::UnknownTrack)?,
            project.track(*to).ok_or(ModelError::UnknownTrack)?,
        );
        if output_differs(a, b) && !changes.contains(&change) {
            changes.push(change);
        }
    }
    for t in &dests {
        let latest_end = moves
            .iter()
            .zip(&clips)
            .filter(|(m, _)| m.to == t.id())
            .map(|(m, (_, c))| m.start.get().saturating_add(c.length()))
            .max()
            .unwrap_or(anchor);
        let later: Vec<(ClipId, Tick, u64)> = others(t, anchor)
            .into_iter()
            .filter(|(_, s, _)| s.get() >= anchor)
            .collect();
        let Some(first_later) = later.first().map(|(_, s, _)| s.get()) else {
            continue;
        };
        if latest_end <= first_later {
            continue;
        }
        let push = latest_end - first_later;
        for (id, s, _) in later {
            moves.push(ClipMove {
                from: t.id(),
                id,
                to: t.id(),
                start: s.checked_add(push)?,
            });
        }
    }
    let edits = checked(project, vec![Edit::MoveClips { moves }])?;
    Ok(DragPlan {
        edits,
        moved: refs,
        changes,
    })
}

/// 대상마다 (목적지 트랙, 시작 + `dt`). 0 앞이면 [`ArrangeError::BeforeStart`], 트랙 범위 밖이면
/// [`ArrangeError::NoTrack`].
fn shifted(
    project: &Project,
    clips: &[(ClipRef, &Clip)],
    dt: i64,
    dtrack: i64,
) -> Result<Vec<(TrackId, Tick)>, ArrangeError> {
    let tracks = project.tracks();
    clips
        .iter()
        .map(|((track, _), clip)| {
            let index = project
                .track_index(*track)
                .ok_or(ModelError::UnknownTrack)?;
            let to = i64::try_from(index)
                .ok()
                .and_then(|i| i.checked_add(dtrack))
                .and_then(|i| usize::try_from(i).ok())
                .filter(|i| *i < tracks.len())
                .ok_or(ArrangeError::NoTrack)?;
            let start = i128::from(clip.start().get()) + i128::from(dt);
            if start < 0 {
                return Err(ArrangeError::BeforeStart);
            }
            let start = u64::try_from(start).map_err(|_| ModelError::TickOverflow)?;
            Ok((tracks[to].id(), Tick::new(start)))
        })
        .collect()
}

/// 기준 자리 `from`이 어느 목적지 트랙에서 클립 한가운데이면 그 클립 끝으로 옮긴다(다시 걸리지 않을 때까지,
/// 결정 4절 4). `straddled(트랙, 자리)`는 그 자리를 품은(시작 < 자리 < 끝) 클립의 끝이다. 옮길 때마다 기준이
/// 늘어나고 클립 수는 유한하므로 끝난다.
fn straddle_free(
    dests: &[&Track],
    from: u64,
    straddled: impl Fn(&Track, u64) -> Option<u64>,
) -> u64 {
    let mut anchor = from;
    while let Some(end) = dests.iter().filter_map(|t| straddled(t, anchor)).max() {
        anchor = end;
    }
    anchor
}

/// 클립 드래그 `Alt` 복제의 계획(S4-T4b).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyPlan {
    pub edits: Vec<Edit>,
    /// 사본이 놓인 자리, 대상 순서대로.
    pub placed: Vec<Placement>,
    /// 출력(채널·포트)이 다른 트랙에 놓는 (출발, 도착) 쌍(경고용).
    pub changes: Vec<TrackChange>,
}

/// 클립 드래그 `Alt` 복제(5절 9).
///
/// # Errors
///
/// [`plan_drag_move`]와 같다.
pub fn plan_drag_copy(
    project: &Project,
    targets: &[ClipRef],
    dt: i64,
    dtrack: i64,
) -> Result<CopyPlan, ArrangeError> {
    let clips = lookup(project, targets)?;
    let shifted = shifted(project, &clips, dt, dtrack)?;
    let mut changes: Vec<TrackChange> = Vec::new();
    let mut items = Vec::with_capacity(clips.len());
    for (((from, _), clip), (to, start)) in clips.iter().zip(shifted) {
        let change = TrackChange { from: *from, to };
        let (a, b) = (
            project.track(*from).ok_or(ModelError::UnknownTrack)?,
            project.track(to).ok_or(ModelError::UnknownTrack)?,
        );
        if output_differs(a, b) && !changes.contains(&change) {
            changes.push(change);
        }
        // 숨긴 노트까지 독립 사본이다(붙여넣기와 같다)
        items.push((to, clip.relocated(start)?));
    }
    let (edits, placed) = plan_place(project, items)?;
    Ok(CopyPlan {
        edits,
        placed,
        changes,
    })
}

/// 클립 드래그 끝(시작) 조절(5절 8).
///
/// # Errors
///
/// 0 앞이면 [`ArrangeError::BeforeStart`], 겹치면 `Model(ClipOverlap)`.
pub fn plan_drag_trim(
    project: &Project,
    targets: &[ClipRef],
    delta: i64,
    start_side: bool,
) -> Result<Vec<Edit>, ArrangeError> {
    let mut edits = Vec::new();
    for ((track, id), clip) in lookup(project, targets)? {
        let (start, end) = (i128::from(clip.start().get()), i128::from(clip.end()));
        let (new_start, new_end) = if start_side {
            (start + i128::from(delta), end)
        } else {
            (start, end + i128::from(delta))
        };
        if new_start < 0 {
            return Err(ArrangeError::BeforeStart);
        }
        // 1틱 미만이 되는 대상은 그대로 둔다(피아노롤 6절 7과 같다)
        if new_end <= new_start || (new_start, new_end) == (start, end) {
            continue;
        }
        let start = u64::try_from(new_start).map_err(|_| ModelError::TickOverflow)?;
        let length = u64::try_from(new_end - new_start).map_err(|_| ModelError::TickOverflow)?;
        edits.push(Edit::SetClipBounds {
            track,
            id,
            start: Tick::new(start),
            length,
        });
    }
    checked(project, edits)
}

/// 복제 간격(결정 `2026-10-26-duplicate-offset-grid.md` B, 배치 뷰의 한 스텝 = `start`가 든 마디). 폭
/// `end - start`가 한 마디 이상이면 마디 길이의 배수로 올리고, 짧으면 폭 그대로. 마디 길이는 실제 길이다
/// (박자표가 마디 중간에서 바뀌면 그 마디는 명목 길이보다 짧다, S4-T2b 리뷰 1 지적 1).
#[must_use]
pub fn duplicate_offset(meter: &MeterMap, start: Tick, end: u64) -> u64 {
    let span = end.saturating_sub(start.get()).max(1);
    let index = meter.position(start).bar();
    let bar = index
        .checked_add(1)
        .and_then(|next| Some(meter.bar_start(next)?.get() - meter.bar_start(index)?.get()))
        .unwrap_or_else(|| meter.signature_at(start).bar_ticks());
    if span >= bar {
        span.div_ceil(bar).saturating_mul(bar)
    } else {
        span
    }
}

/// 복제(`Cmd+D`)·반복(`r`). 대상 범위(가장 이른 시작 ~ 가장 늦은 끝) 뒤 [`duplicate_offset`]만큼에 독립
/// 사본(숨긴 노트 포함)을 같은 트랙에 놓는다([`plan_place`]: 겹치면 뒤로 민다).
///
/// # Errors
///
/// 대상이 잘못되거나 넘치면 그 오류.
pub fn plan_duplicate(
    project: &Project,
    targets: &[ClipRef],
) -> Result<(Vec<Edit>, Vec<Placement>), ArrangeError> {
    let clips = lookup(project, targets)?;
    let start = clips
        .iter()
        .map(|(_, c)| c.start())
        .min()
        .ok_or(ArrangeError::NoClips)?;
    let end = clips
        .iter()
        .map(|(_, c)| c.end())
        .max()
        .unwrap_or(start.get());
    let offset = duplicate_offset(project.meter_map(), start, end);
    let items = clips
        .iter()
        .map(|((track, _), c)| Ok((*track, c.relocated(c.start().checked_add(offset)?)?)))
        .collect::<Result<Vec<_>, ModelError>>()?;
    plan_place(project, items)
}
