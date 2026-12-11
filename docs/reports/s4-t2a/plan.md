# Task 계획: S4-T2a 클립 모델 연산

- 브랜치: `s4/t2a-clip-model`
- 관련 REQ: 5.10(클립 규칙: 비파괴 트림, 분할·합치기), SEQ-2, IO-1, CTL-7(해당 없음 기록)
- 선행 Task: S4-T1(병합 32b85e6), S0-T2·S0-T4·S0-T6(모델·undo·`.ksq`)
- 관련 결정: `docs/decisions/2026-12-11-s4-t2-clip-operations.md` 1–3절(에이전트 해석), `2026-10-12-clip-split-and-velocity.md` Q1
- 관련 스파이크: 없음

## 끝의 정의 (내 말로)

1. 클립은 보이는 창 밖의 노트를 지우지 않고 숨긴다. 끝 뒤(`hidden_after`, 클립 기준 시작 ≥ 길이)와 시작 앞(`hidden_before`, 클립 시작에서 거꾸로 잰 거리 ≥ 1)의 두 목록이다. `notes()`는 지금처럼 시작이 창 안인 노트(숨김 꼬리 포함)만 돌려주므로 재생·내보내기·피아노롤은 바뀌지 않는다.
2. 창을 바꾸는 모든 길은 한 규칙(결정 2절 3)으로 노트를 다시 가른다: 새 편집 `SetClipBounds`(끝·시작을 늘리거나 줄임), 기존 `ExtendClip`, `ReplaceNotes`의 늘리기, 그 undo의 줄이기. 트림한 뒤 원래 창으로 돌리면 원본 클립과 같다.
3. 분할은 `hidden_after`를 오른쪽에, `hidden_before`를 왼쪽에 준다. 새 편집 `JoinClips`는 같은 트랙의 바로 다음 클립을 합치고(사이 빈 자리 허용) 바깥쪽 숨긴 노트만 남긴다. 분할 → 합치기 = 원본(S0-T2 결정 Q1 이월).
4. 새 편집 `MoveClipToTrack`은 클립을 id 그대로 다른 트랙의 주어진 시작으로 옮긴다.
5. 공개 `Clip::relocated(start)`는 숨긴 노트까지 담은 독립 사본을 다른 시작으로 만든다(복제·붙여넣기용, T2b).
6. 위 셋의 새 편집은 모두 undo·redo되고 히스토리 크기 계산(`approx_bytes`)에 들어간다.
7. `.ksq`는 클립의 `hidden_after`·`hidden_before`를 노트와 같은 압축 배열로 저장한다. 비어 있으면 쓰지 않아 기존 스냅샷과 같다. 잘못된 숨긴 노트(창 안의 `hidden_after`, 거리 0의 `hidden_before`, 넘침)는 경로를 담은 오류로 거부한다.
8. 단계 파일의 proptest 게이트를 core 시험으로 진다: 임의 클립 조작 수열 뒤 겹침 없음·불변식 유지, 트림 후 복원 = 원본, 분할 → 합치기 = 원본, 수열 전체 undo = 처음, 합치기가 없는 수열에서 노트의 절대 위치 다중집합 보존.

단계 파일과 다른 점: 단계 파일의 「레인 데이터 경계 보간(CTL-7 준비)」은 클립에 레인이 아직 없어 하지 않는다(결정 2절 7, S6-T3). 키·UI 시험은 T2b다.

## 공개 인터페이스 초안

~~~rust
impl Clip {
    /// 끝 뒤에 숨긴 노트(클립 기준 시작 ≥ 길이). 전체 순서로 정렬.
    pub fn hidden_after(&self) -> &[Note];
    /// 시작 앞에 숨긴 노트. `start()`는 클립 시작에서 거꾸로 잰 거리(≥ 1)다. 전체 순서로 정렬.
    pub fn hidden_before(&self) -> &[Note];
    /// 같은 내용(숨긴 노트, 이름·색·모르는 키 포함)을 `start`에 둔 독립 사본.
    pub fn relocated(&self, start: Tick) -> Result<Clip, ModelError>;
    pub(crate) fn set_bounds(&mut self, start: Tick, length: u64) -> Result<(), ModelError>;
    pub(crate) fn joined(&self, right: &Clip) -> Result<Clip, ModelError>;
}

impl Track {
    /// 클립의 창을 바꾼다(비파괴 트림). 겹치면 거부.
    pub fn set_clip_bounds(&mut self, id: ClipId, start: Tick, length: u64) -> Result<(), ModelError>;
    /// `right`가 `left` 바로 다음 클립일 때 하나로 합친다. 결과는 `left` id.
    pub fn join_clips(&mut self, left: ClipId, right: ClipId) -> Result<(), ModelError>;
    /// `id` 바로 다음(시작 순) 클립.
    pub fn next_clip(&self, id: ClipId) -> Option<ClipId>;
}

pub enum Edit {
    // ...기존
    SetClipBounds { track: TrackId, id: ClipId, start: Tick, length: u64 },
    JoinClips { track: TrackId, left: ClipId, right: ClipId },
    MoveClipToTrack { from: TrackId, id: ClipId, to: TrackId, start: Tick },
}

pub enum ModelError {
    // ...기존
    /// 합칠 두 클립이 같은 트랙에서 이웃이 아니다.
    ClipsNotAdjacent,
}

// 내부 Op: SetClipBounds(역은 옛 창), JoinClips(역은 UnjoinClips: 두 원본 클립을 id로 되돌림),
// UnjoinClips(역은 JoinClips), MoveClipToTrack(역은 반대 방향).
~~~

## 테스트 목록

| # | 테스트 이름 | 종류 | 검사하는 것 |
| --- | --- | --- | --- |
| 1 | `clip_trim_end_hides_notes_and_extend_reveals_them` | 단위 | 끝을 줄이면 시작 ≥ 새 길이인 노트가 `hidden_after`로, 다시 늘리면 돌아오고 원본과 같다. 걸친 노트는 숨김 꼬리 |
| 2 | `clip_trim_start_hides_head_notes_and_keeps_absolute_positions` | 단위 | 시작을 뒤로 옮기면 앞 노트가 `hidden_before`(거리), 남은 노트의 트랙 위 절대 위치는 그대로, 시작을 되돌리면 원본 |
| 3 | `clip_trim_start_through_note_hides_the_whole_note` | 단위 | 시작이 노트 중간을 지나면 그 노트는 `hidden_before`(울리지 않음) |
| 4 | `track_set_clip_bounds_rejects_overlap_zero_and_overflow_unchanged` | 단위 | 겹침·길이 0·u64 넘침(숨긴 노트 끝 포함) 거부, 실패 시 트랙 불변 |
| 5 | `extend_clip_edit_reveals_trimmed_notes_and_undo_hides_them` | 단위(Document) | `ExtendClip`이 숨긴 노트를 되살리고 undo가 다시 숨김 |
| 6 | `replace_notes_lengthening_reveals_hidden_and_undo_rehides` | 단위(Document) | `ReplaceNotes` 늘리기도 같은 규칙, undo = 원본 |
| 7 | `split_gives_hidden_after_to_right_and_hidden_before_to_left` | 단위 | 분할의 숨긴 노트 나눔 |
| 8 | `join_adjacent_and_gapped_clips_keeps_outer_hidden_only` | 단위 | 맞닿은·떨어진 이웃 합치기, 안쪽 숨긴 노트 버림, 이름·색·모르는 키는 왼쪽 것 |
| 9 | `join_rejects_non_neighbours_and_other_tracks` | 단위 | 이웃이 아니거나(사이 클립), 순서가 거꾸로, 같은 id, 없는 클립이면 거부·불변 |
| 10 | `join_undo_restores_both_clips_with_ids_and_redo_rejoins` | 단위(Document) | undo가 두 클립을 원래 id로, redo가 같은 결과 |
| 11 | `move_clip_to_track_keeps_id_and_rejects_overlap` | 단위(Document) | 다른 트랙으로 id 유지, 목적지 겹침·없는 트랙 거부, undo |
| 12 | `relocated_copy_keeps_hidden_notes_and_checks_overflow` | 단위 | 사본이 숨긴 노트까지 같고 시작만 다름, 넘침 거부 |
| 13 | `edit_approx_bytes_counts_new_clip_ops` | 단위 | 새 Op의 크기 계산(합치기 역은 두 클립 크기) |
| 14 | `ksq_hidden_notes_round_trip` | 단위 | 숨긴 노트가 있는 클립의 쓰기 → 읽기 → 쓰기 동일 |
| 15 | `ksq_rejects_invalid_hidden_notes_with_path` | 단위 | `hidden_after` 시작 < 길이, `hidden_before` 거리 0, 넘침 → 경로 담은 오류 |
| 16 | `ksq_snapshot_format`(기존) | 스냅샷 | 숨긴 노트 없는 파일의 모양 불변 |
| 17 | `clip_ops_random_sequence_preserve_invariants` | 속성 | 임의 수열(삽입·지우기·이동·트림·분할·합치기·트랙 옮기기·노트 넣기·늘리기) 뒤 겹침 없음, 정렬, 숨긴 목록의 범위, 실패한 연산은 상태 불변 |
| 18 | `clip_trim_then_restore_bounds_is_identity` | 속성 | 임의 창 수열 뒤 원래 창으로 = 원본 |
| 19 | `clip_split_then_join_is_identity` | 속성 | 숨긴 노트·꼬리가 있는 클립도 분할 → 합치기 = 원본 |
| 20 | `clip_ops_undo_all_restores_project_and_redo_all_replays` | 속성 | Document 위 임의 수열의 전체 undo = 처음, 전체 redo = 끝 |
| 21 | `clip_ops_without_join_preserve_absolute_note_content` | 속성 | 합치기·지우기가 없는 수열에서 (보이는 + 숨긴) 노트의 절대 위치 다중집합 보존 |

## 불변식

- 클립: 길이 ≥ 1, `start + extent`가 u64 안(`extent`는 길이, 보이는 노트 끝, `hidden_after` 끝 중 최대). 보이는 노트 시작 `< 길이`, `hidden_after` 시작 `≥ 길이`, `hidden_before` 거리 `≥ 1`. 세 목록 모두 전체 순서로 정렬.
- 숨김 꼬리는 분할·트림(창 바꾸기)·undo로만 생긴다. `insert_note`는 끝까지 창 안만 받는다.
- 트랙: 클립 구간 `[start, end)`는 겹치지 않는다. 숨긴 노트는 겹침에 들어가지 않는다.
- 숨긴 노트를 만들거나 바꾸는 공개 경로는 `Track::set_clip_bounds`·`join_clips`·`split_clip`과 편집뿐이며, 셋 다 위 불변식을 검사한 뒤 바꾼다(실패 시 불변). `Clip`에 `pub` 필드 없음.
- 핫 경로(재생 스케줄 빌드)는 `notes()`만 보므로 바뀌지 않는다.

## 범위 밖

- 배치 뷰 키·클립보드·밀어 넣기 계획 함수·복제 간격·채널 경고(T2b), vim 클립 단위(T2c), 마우스(S4-T4).
- 숨긴 노트의 화면 표시(배치 뷰·피아노롤에 흐리게 등). REQ가 요구하지 않는다.
- 레인 보간(CTL-7, S6-T3). 텍스트(KeyScore Text)·SMF 내보내기에 숨긴 노트를 담는 것(들리지 않는 내용이라 내보내지 않는다).

## 리스크·결정 요청

- 결정 `2026-12-11-s4-t2-clip-operations.md`(에이전트 해석). 사람이 다르게 보면 고친다.
- `ExtendClip`이 숨긴 노트를 되살리므로 Step 입력이 트림한 클립 끝에서 이어 쓰면 숨겨 둔 노트가 함께 돌아온다. REQ 「다시 늘리면 돌아온다」 그대로이며, Step 고스트(S4-T1)는 범위만 그린다.
- `.ksq` 키 이름 `hidden_after`·`hidden_before`는 REQ에 없는 이름이다(형식 버전은 그대로, 옛 판은 모르는 키로 보존).
