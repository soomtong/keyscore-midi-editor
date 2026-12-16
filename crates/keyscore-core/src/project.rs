use crate::{Channel, Key, MeterMap, ModelError, TempoMap, Track, TrackColor, TrackId};

/// 곡 하나(REQ SEQ-1): 템포 맵 + 박자표 맵 + 트랙 목록, 그리고 전역 조성.
///
/// `new`는 120 BPM, 4/4, 조성 없음의 빈 프로젝트다(가져오기·읽기의 시작). 트랙 둘까지 갖춘 REQ 2
/// 「새 프로젝트 기본값」은 [`Project::starter`].
///
/// 트랙 수에 제한을 두지 않는다(SEQ-1, 실용 상한 64는 UI의 몫).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Project {
    tempo_map: TempoMap,
    meter_map: MeterMap,
    key: Key,
    tracks: Vec<Track>,
    /// `.ksq` 최상위 객체의 모르는 키. 다시 쓸 때 보존한다(REQ IO-1).
    extra: serde_json::Map<String, serde_json::Value>,
    /// `.ksq` `key` 객체의 모르는 키. 조성이 「없음」이면 쓸 자리가 없어 쓰지 않는다.
    key_extra: serde_json::Map<String, serde_json::Value>,
}

impl Project {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 새 프로젝트 기본값(REQ 2 「새 프로젝트 기본값」): Lead 채널 1, Drums 채널 10, 120 BPM, 4/4, 조성 없음,
    /// 클립 없음. 색은 트랙 추가와 같은 팔레트 차례다(결정 `2026-12-16-s4-t5-new-project-and-clipboard.md` 2절).
    #[must_use]
    pub fn starter() -> Self {
        let mut project = Self::new();
        project.tracks = vec![
            Track::new("Lead", Channel::ONE, TrackColor::FIRST),
            Track::new("Drums", Channel::DRUMS, TrackColor::SECOND),
        ];
        project
    }

    pub(crate) fn extra(&self) -> &serde_json::Map<String, serde_json::Value> {
        &self.extra
    }

    pub(crate) fn set_extra(&mut self, extra: serde_json::Map<String, serde_json::Value>) {
        self.extra = extra;
    }

    pub(crate) fn key_extra(&self) -> &serde_json::Map<String, serde_json::Value> {
        &self.key_extra
    }

    pub(crate) fn set_key_extra(&mut self, extra: serde_json::Map<String, serde_json::Value>) {
        self.key_extra = extra;
    }

    #[must_use]
    pub fn tempo_map(&self) -> &TempoMap {
        &self.tempo_map
    }

    /// 템포 맵은 스스로 불변식(틱 0 항목, 정렬, 캐시)을 지키므로 `&mut`를 내줘도 된다.
    pub fn tempo_map_mut(&mut self) -> &mut TempoMap {
        &mut self.tempo_map
    }

    #[must_use]
    pub fn meter_map(&self) -> &MeterMap {
        &self.meter_map
    }

    pub fn meter_map_mut(&mut self) -> &mut MeterMap {
        &mut self.meter_map
    }

    #[must_use]
    pub const fn key(&self) -> Key {
        self.key
    }

    pub fn set_key(&mut self, key: Key) {
        self.key = key;
    }

    #[must_use]
    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    /// 트랙은 자기 불변식을 스스로 지키므로 `&mut Track`을 내줘도 된다. 다만 트랙을 통째로
    /// 바꾸면(복제본 대입) 프로젝트 안에서 `TrackId`가 겹칠 수 있다. `Project`는 파일 읽기 등의
    /// 구성 단계용이고, 편집은 [`crate::Document`]로 한다. `Document::new`가 중복을 거부한다.
    pub fn track_mut(&mut self, index: usize) -> Option<&mut Track> {
        self.tracks.get_mut(index)
    }

    /// 맨 뒤에 트랙을 넣는다.
    ///
    /// # Errors
    ///
    /// 같은 [`TrackId`]의 트랙이 이미 있으면 [`ModelError::DuplicateTrackId`].
    pub fn push_track(&mut self, track: Track) -> Result<(), ModelError> {
        self.insert_track(self.tracks.len(), track)
    }

    #[must_use]
    pub fn track(&self, id: TrackId) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id() == id)
    }

    pub fn track_by_id_mut(&mut self, id: TrackId) -> Option<&mut Track> {
        self.tracks.iter_mut().find(|t| t.id() == id)
    }

    #[must_use]
    pub fn track_index(&self, id: TrackId) -> Option<usize> {
        self.tracks.iter().position(|t| t.id() == id)
    }

    /// `index` 자리에 트랙을 넣는다. `index == 트랙 수`이면 맨 뒤에 넣는다.
    ///
    /// 트랙 id가 프로젝트 안에서 유일해야, 트랙을 id로 가리키는 편집·undo가 한 트랙만 가리킨다.
    ///
    /// # Errors
    ///
    /// `index`가 트랙 수보다 크면 [`ModelError::TrackIndexOutOfRange`], 같은 [`TrackId`]의 트랙이
    /// 이미 있으면 [`ModelError::DuplicateTrackId`].
    pub fn insert_track(&mut self, index: usize, track: Track) -> Result<(), ModelError> {
        if index > self.tracks.len() {
            return Err(ModelError::TrackIndexOutOfRange {
                index,
                len: self.tracks.len(),
            });
        }
        if self.track_index(track.id()).is_some() {
            return Err(ModelError::DuplicateTrackId);
        }
        self.tracks.insert(index, track);
        Ok(())
    }

    pub fn remove_track(&mut self, index: usize) -> Option<Track> {
        (index < self.tracks.len()).then(|| self.tracks.remove(index))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Tempo, Tick, TimeSignature};

    fn track(name: &str) -> Track {
        Track::new(
            name,
            crate::Channel::new(1).unwrap(),
            crate::TrackColor::new(0).unwrap(),
        )
    }

    #[test]
    fn project_tracks_are_found_by_id_after_reorder() {
        let mut p = Project::new();
        let (a, b) = (track("A"), track("B"));
        let (ia, ib) = (a.id(), b.id());
        assert_ne!(ia, ib);
        p.push_track(a).unwrap();
        p.push_track(b).unwrap();
        assert_eq!(p.track_index(ib), Some(1));
        let moved = p.remove_track(0).unwrap();
        p.push_track(moved).unwrap();
        assert_eq!(p.track_index(ia), Some(1));
        assert_eq!(p.track(ia).map(Track::name), Some("A"));
        p.track_by_id_mut(ib).unwrap().set_name("B2");
        assert_eq!(p.tracks()[0].name(), "B2");
    }

    #[test]
    fn project_rejects_clone_of_existing_track() {
        let mut p = Project::new();
        let a = track("A");
        p.push_track(a.clone()).unwrap();
        let before = p.clone();
        assert_eq!(p.push_track(a.clone()), Err(ModelError::DuplicateTrackId));
        assert_eq!(p.insert_track(0, a), Err(ModelError::DuplicateTrackId));
        assert_eq!(p, before);
    }

    #[test]
    fn project_new_has_default_tempo_and_meter() {
        let p = Project::new();
        let tempos: Vec<_> = p.tempo_map().changes().collect();
        assert_eq!(tempos, vec![(Tick::ZERO, Tempo::DEFAULT)]);
        assert_eq!(Tempo::DEFAULT.micros_per_quarter(), 500_000);
        let meters: Vec<_> = p.meter_map().changes().collect();
        assert_eq!(meters, vec![(Tick::ZERO, TimeSignature::COMMON)]);
        assert_eq!(p.key(), Key::None);
        assert_eq!(p.tracks(), []);
    }

    #[test]
    fn starter_has_lead_and_drums_tracks() {
        let p = Project::starter();
        let tracks = p.tracks();
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].name(), "Lead");
        assert_eq!(tracks[0].channel(), crate::Channel::new(1).unwrap());
        assert_eq!(tracks[0].color(), crate::TrackColor::new(0).unwrap());
        assert_eq!(tracks[1].name(), "Drums");
        assert_eq!(tracks[1].channel(), crate::Channel::DRUMS);
        assert_eq!(tracks[1].color(), crate::TrackColor::new(1).unwrap());
        for t in tracks {
            assert_eq!(t.port(), &crate::OutputPort::Virtual);
            assert_eq!(t.clips().count(), 0);
        }
        assert_ne!(tracks[0].id(), tracks[1].id());
        // 부를 때마다 새 트랙 id다(두 창의 트랙이 같은 id를 쓰지 않는다).
        assert_ne!(Project::starter().tracks()[0].id(), tracks[0].id());
    }

    #[test]
    fn starter_has_default_tempo_meter_and_no_key() {
        let p = Project::starter();
        let tempos: Vec<_> = p.tempo_map().changes().collect();
        assert_eq!(tempos, vec![(Tick::ZERO, Tempo::DEFAULT)]);
        let meters: Vec<_> = p.meter_map().changes().collect();
        assert_eq!(meters, vec![(Tick::ZERO, TimeSignature::COMMON)]);
        assert_eq!(p.key(), Key::None);
    }

    #[test]
    fn starter_round_trips_through_ksq() {
        let p = Project::starter();
        let text = crate::ksq::to_string(&p);
        let (back, warnings) = crate::ksq::from_str(&text).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        // 트랙 id는 파일에 쓰지 않는다(읽을 때 새로 받는다). 다시 쓴 글로 견준다.
        assert_eq!(crate::ksq::to_string(&back), text);
        assert_eq!(back.tracks().len(), 2);
    }
}
