# Task 계획: S4-T2d 배치 뷰 vim 클립 단위

- 브랜치: `s4/t2d-arrangement-vim`
- 관련 REQ: 5.8.1(오퍼레이터·텍스트 객체·비주얼·카운트), 5.10(배치 뷰 키), 5.7(카운트), KM-5
- 선행 Task: S4-T2c(병합 f037429), S3-T3c(피아노롤 vim)
- 관련 결정: `docs/decisions/2026-10-26-s3-t3c-vim-operators.md`(노트 단위), `docs/decisions/2026-12-11-s4-t2-clip-operations.md` 6절(이 Task의 에이전트 해석)
- 관련 스파이크: 없음

## 끝의 정의 (내 말로)

vim 프리셋의 배치 뷰에서 오퍼레이터(`d` `y` `c`)·텍스트 객체(`a c` `i b`)·비주얼(`v` `V` `Ctrl+v`)·이동 카운트가 클립 단위로 동작한다. 규칙은 결정 6절이다. 기본 프리셋의 동작은 바뀌지 않는다.

1. 카운트: `3 l`·`3 h`(클립 경계), `2 j`·`2 k`(트랙), `2 w`·`2 }`(클립 시작). 클립 경계 이동은 `Motion`의 새 변형(`PrevClipBoundary`, `NextClipBoundary`)이 되어 `run_motion`을 지난다. 트랙 이동은 카운트만큼 이웃 트랙으로(끝에서 멈춤).
2. 오퍼레이터 대기: 배치 뷰도 `Operator` 컨텍스트(`Normal > Arrangement > Operator`)와 상태줄 `NORMAL 3d`를 쓴다. 대기 중 허용 키·취소 규칙은 피아노롤과 같고 클립 경계 이동이 모션에 든다.
3. 오퍼레이터 + 모션·객체·겹침·선택: 결정 6절 2–5. 대상을 core `arrange::plan_delete`로 지우고(한 undo), `y`는 클립 클립보드(5절 4)에 담는다. `c`는 지운 뒤 Step 모드.
4. 비주얼: `ArrangementState`에 (종류, 기준 칸)을 두고 커서가 움직일 때마다 선택을 다시 계산한다. 컨텍스트 `Normal > Arrangement > Selection > Visual`, 상태줄 VISUAL / V-LINE / V-BLOCK. 빈 선택이어도 비주얼 중이면 FSM은 선택 중이다(`Esc`가 끝낸다).
5. `.`: 배치 뷰의 `d` `c`를 되풀이한다(`LastEdit::ClipOperator`). 뷰가 다른 오퍼레이터는 알리고 하지 않는다.
6. 키맵 `assets/keymaps/vim.json` `Normal > Arrangement`: `w` `b` → `cursor::NextClip/PrevClip`, `e` → `cursor::ClipEnd`, `shift-h` `<` → `clip::Shorten`, `shift-l` `>` → `clip::Lengthen`(결정 6절 7, S4-T2c 리뷰 1·3 관찰).

## 공개 인터페이스 초안

~~~rust
// crates/keyscore-app/src/arrangement/vim.rs (순수, GPUI 무관)
pub fn motion_clips(project: &Project, track: TrackId, from: Tick, to: Tick, reach: Reach) -> Vec<ClipRef>;
pub fn object_clips(project: &Project, track: TrackId, at: Tick, object: TextObject) -> Option<Vec<ClipRef>>; // i n → None
pub fn visual_clips(project: &Project, anchor: (usize, Tick), cursor: (usize, Tick), kind: VisualKind) -> ClipSelection;

// ArrangementState
pub fn visual(&self) -> Option<(VisualKind, Spot)>;
pub(crate) fn set_visual(&self, v: Option<(VisualKind, Spot)>);

// pianoroll::vim::Motion에 PrevClipBoundary, NextClipBoundary (Reach::Exclusive, 카운트 씀)
// vim::OperatorTarget는 그대로, note_ops::LastEdit에 ClipOperator { op, target }
~~~

## 테스트 목록

| # | 테스트 이름 | 종류 | 검사하는 것 |
| --- | --- | --- | --- |
| 1 | `motion_clips_exclusive_range_takes_overlapping_clips_on_track` 외 | 단위(`tests/arrangement_vim_pure.rs`) | [앞, 뒤)·[앞, 뒤] 겹침, 빈 구간, 다른 트랙 제외 |
| 2 | `object_clips_around_clip_is_cursor_clip`, `object_clips_inner_bar_takes_clips_overlapping_bar`, `object_clips_inner_note_is_none` | 단위 | 6절 5 |
| 3 | `visual_clips_char_line_block_follow_track_as_line_rule` | 단위 | 6절 6의 세 종류, 기준이 커서보다 뒤인 경우 |
| 4 | `visual_clips_char_is_subset_of_line_and_block_covers_band` | 속성(proptest) | v ⊆ V, 같은 트랙이면 v = Ctrl+v, 결과 클립은 모두 범위 트랙 안 |
| 5 | `count_moves_clip_boundaries_and_tracks` | UI(`tests/arrangement_vim.rs`) | `3 l`, `2 j`, `2 w` |
| 6 | `d_l_deletes_cursor_clip_and_d_b_deletes_previous` | UI | 모션 범위, 커서 앞으로 |
| 7 | `count_multiplies_operator_and_motion` | UI | `2 d 2 l` |
| 8 | `d_j_cancels_operator_without_moving` | UI | 6절 2 |
| 9 | `dd_and_yy_act_on_cursor_clip_or_selection` | UI | 6절 3, `y y`가 클립 클립보드에 |
| 10 | `d_a_c_deletes_clip_block_and_y_i_b_copies_bar_clips` | UI | 6절 5 |
| 11 | `d_i_n_cancels_with_message` | UI | 6절 5 |
| 12 | `c_w_deletes_and_enters_step` | UI | 6절 4 |
| 13 | `v_extends_over_tracks_as_text_lines`, `shift_v_selects_whole_tracks`, `ctrl_v_selects_rectangle` | UI | 6절 6, 상태줄 이름, 컨텍스트 |
| 14 | `visual_then_d_deletes_and_ends_visual`, `escape_and_same_key_end_visual` | UI | 6절 6 |
| 15 | `dot_repeats_clip_operator_and_refuses_other_view` | UI | 6절 4 |
| 16 | `vim_shift_h_l_trim_clip_end_and_shift_j_joins` | UI | 6절 7 |
| 17 | `default_preset_arrangement_unchanged` | UI | 기본 프리셋 `d`·`v`는 뷰 전환 등 그대로 |

## 불변식

- 문서 변경은 core `arrange` 계획(`plan_delete`)만 거친다. 실패하면 아무것도 바꾸지 않는다.
- 오퍼레이터 대기와 선택은 함께 있지 않다(S3-T3c 불변식을 배치 뷰에도).
- 피아노롤 vim의 기존 시험(`vim_operators.rs`, `vim_pure.rs`)은 그대로 통과한다.

## 범위 밖

결정 6절 8. 배치 뷰 오퍼레이터의 `p`·`P`는 S4-T2c의 붙여넣기 그대로. 마우스(S4-T4).

## 리스크·결정 요청

- 결정 6절은 에이전트 해석(사람 확인 대기). 특히 「트랙 = 줄」 비주얼과 `d j` 없음.
- `vim.rs`의 키 가로채기는 피아노롤 전용 경로 상수를 비교한다. 배치 뷰 경로를 넣을 때 붙든 경로(`held`) 비교를 함께 고친다.
