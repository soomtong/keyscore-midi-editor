# 적대적 리뷰: S4-T2d 배치 뷰 vim 클립 단위 (리뷰 1회차)

- 리뷰어 세션: 구현자와 다른 세션(적대적 리뷰 서브 에이전트). 구현 맥락을 물려받지 않았고 `git diff main...HEAD`와 저장소 문서만 읽었다.
- 대상 커밋: `e24db2e`(브랜치 `s4/t2d-arrangement-vim`)
- 리뷰 시험: `crates/keyscore-app/tests/review_s4_t2d.rs`(15개, `brk_` 4 실패 / `rev_` 11 통과)

## 1. 코드만 읽고 적은 「내가 검사할 것」

목록은 제품 코드 diff(`src/`, `assets/keymaps/vim.json`)만 읽고 정했다. 시험 파일(`arrangement_vim.rs`)은 그 뒤에 도우미를 본뜨려고 열었다.

1. 비주얼 선택은 커서 이동 때만 다시 계산된다(`cursor_moved_quietly`, `set_current_track`). 문서가 바뀌는 길(undo, `track::MoveUp/MoveDown`, `track::Delete`)은 `selection_document_changed`·`keep_current_track`을 지나는데 거기에는 다시 계산이 없다. 트랙 순서가 바뀌면 행 기준 규칙(트랙 = 줄)이 낡는다.
2. 기준 트랙이 사라진 비주얼에서 `d`: `has_selection`이 비주얼만으로 참이 되고, 선택이 비면 `clip_targets`가 커서 클립으로 떨어진다. 고르지 않은 클립을 지울 수 있다.
3. 오퍼레이터 대기의 끝은 키 관찰(`vim_after_keystroke`)과 선택 생김(`sync_selection_mode`)만 본다. 메뉴·팔레트로 실행한 클립 편집 뒤에 대기가 남는지.
4. `.`의 배치 뷰 갈래(`note_repeat_last`)는 `edit_allowed`를 건너뛰고 모드를 보지 않는다. Step 모드(배치 뷰 `c` 뒤)에서 메뉴 `.`이 클립을 지우는지. 뷰 구분(피아노롤 `LastEdit::Operator`를 배치 뷰가 거절)은 되는지.
5. 붙든 대기 입력(`held`)이 배치 뷰 경로(`ARRANGEMENT_OPERATOR_PATH`·`ARRANGEMENT_VISUAL_PATH`)에서 붙고, 키 밖에서 뷰가 바뀌면 `i` 접두가 피아노롤 Normal에서 Step으로 재생되지 않는지.
6. `in_vim_normal`이 뷰를 보지 않게 넓어졌다. 기본 프리셋 배치 뷰의 키(`l`, `down`, `d`)와 피아노롤 vim(`v`, `d`의 경로)이 그대로인지.
7. 카운트: `move_track_counted`가 큰 카운트에서 멈추는지, 카운트가 다음 키에 남지 않는지.
8. 모션 경계: 마지막 클립의 `d w`(다음 클립이 없음), 빈 자리 비주얼의 `d`.

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 문서 변경 뒤 비주얼 다시 계산 | 없음 | 구현자 보고가 「가장 깨지기 쉬운 곳」으로 꼽았으나 시험은 없다 |
| 2 기준 트랙 삭제 뒤 `d` | 없음 | |
| 3 대기 중 메뉴 편집 | 없음 | 피아노롤에도 없다 |
| 4 `.` 뷰 구분 / Step 모드 | 부분(`dot_repeats_clip_operator_and_refuses_other_view`는 배치 → 피아노롤 방향만) | Step 모드는 없음 |
| 5 배치 뷰 `held` | 없음(피아노롤 `review_s3_t3c_r2~r4`만) | |
| 6 기본 프리셋·피아노롤 퇴행 | 부분(`default_preset_arrangement_unchanged`, `vim_operators.rs`) | |
| 7 카운트 멈춤·누수 | 부분(`count_moves_clip_boundaries_and_tracks`의 `5 k`) | |
| 8 모션 경계 | 부분(`d h` 빈 범위) | 마지막 클립 `d w` 없음 |

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | `v j` 뒤 `track::MoveUp`(메뉴): 행이 바뀌었는데 선택이 그대로. `l h`로 같은 칸에 돌아오면 선택이 달라진다(`[(0,0),(1,0),(1,3840),(1,11520)]` → `[(0,0),(1,0)]`) | 깨짐 | `brk_visual_selection_stale_after_track_reorder` |
| 2 | B를 `d d`로 지운 뒤 `v l`(A 선택), `u`로 B가 범위 [0, 1마디] 안에 되살아남. 선택은 `[(0,0)]`에 머문다(규칙은 A, B) | 깨짐 | `brk_visual_selection_stale_after_undo` |
| 3 | `d` 대기 중 메뉴로 `clip::Lengthen`: 편집은 되고 대기가 남는다. 다음 `l`이 C를 지운다 | 깨짐 | `brk_pending_operator_survives_menu_clip_action` |
| 4 | `c a c` 뒤 Step 모드에서 메뉴 `edit::RepeatLast`: Step 중에 `c a c`가 다시 돌아 B를 지운다 | 깨짐 | `brk_menu_repeat_last_runs_clip_operator_in_step_mode` |
| 5 | `v` 뒤 `track::Delete`(기준 = 현재 트랙), 이어서 `d` | 못 깨뜨림(D 남음) | `rev_visual_anchor_track_delete_then_d_keeps_unselected_clip` |
| 6 | `shift-v )` `(`: 커서 이동 없는 트랙 바꾸기에서 비주얼 다시 계산 | 못 깨뜨림 | `rev_visual_follows_track_switch_without_cursor_motion` |
| 7 | `d i` 붙든 채 메뉴 `view::Toggle`, 이어서 `l` | 못 깨뜨림(Step 진입 없음, 경로 `Normal > PianoRoll`) | `rev_held_arrangement_prefix_flushed_on_view_change` |
| 8 | `v i` 붙든 채 메뉴 `view::Toggle`, 이어서 `l` | 못 깨뜨림 | `rev_held_arrangement_visual_prefix_flushed_on_view_change` |
| 9 | `d )`(대기 중 트랙 바꾸기) 뒤 `l` | 못 깨뜨림(대기 끝, 문서 그대로) | `rev_pending_cleared_by_track_switch` |
| 10 | 피아노롤 `d a c` 뒤 배치 뷰 `.` | 못 깨뜨림(거절·알림) | `rev_dot_in_arrangement_refuses_piano_roll_operator` |
| 11 | 마지막 클립 C에서 `d w` | 못 깨뜨림(아무것도 안 지움, 대기 끝). vim과 다름은 지적 5 | `rev_d_w_on_last_clip_does_nothing` |
| 12 | `9 9 j` 멈춤, 뒤 `l`·`3 escape l` 카운트 누수 | 못 깨뜨림 | `rev_large_track_count_clamps_and_does_not_leak` |
| 13 | 빈 자리 비주얼 `v d` | 못 깨뜨림 | `rev_visual_empty_selection_d_in_gap` |
| 14 | 기본 프리셋 `l l`, `down`×3, `d l` | 못 깨뜨림 | `rev_default_preset_keys_unchanged` |
| 15 | 피아노롤 vim `v`(피아노롤 비주얼, 경로 `PianoRoll`), `d` 경로 | 못 깨뜨림 | `rev_piano_roll_vim_unchanged` |

시도 3·4는 리뷰 중 임시 비교 시험으로 피아노롤도 같은 동작임을 확인했다(대기 중 메뉴 `note::Lengthen` 뒤 대기가 남음, 피아노롤 Step에서 메뉴 `.`이 `d a c`를 되풀이해 노트를 지움). 비교 시험은 판정 근거로만 쓰고 파일에 남기지 않았다.

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 문서 변경은 core `arrange::plan_delete`만 거치고 실패하면 아무것도 안 바뀜 | 아니오 | `arrangement_vim.rs` `apply_clip_operator` → `apply_plan` |
| 같은 트랙 클립 겹침 없음, 채널 1–16 | 아니오(이 Task는 지우기·복사만) | core 계획 |
| 오퍼레이터 대기와 선택은 함께 있지 않다 | 아니오(시도한 길에서는) | `sync_selection_mode` |
| 비주얼 선택 = 기준 칸 ↔ 커서 칸의 `visual_clips`(결정 6절 6) | 예 | 비주얼 중 undo·트랙 순서 바꾸기(시도 1·2) |
| 오퍼레이터 대기는 키로 시작한 다음 모션·객체에만 걸린다 | 예 | 대기 중 메뉴 편집(시도 3) |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 5.8.1 오퍼레이터 `d` `y` `c`(배치 뷰 클립판, 결정 6절 2–4) | 부분 충족 | `src/arrangement_vim.rs:86`. 대기가 메뉴 편집을 넘어 남는다(시도 3) |
| 5.8.1 텍스트 객체 `a c` `i b` / `i n` 거절 | 충족 | `src/arrangement/vim.rs:44`, `src/arrangement_vim.rs:67` |
| 5.8.1 비주얼 `v` `V` `Ctrl+v`(트랙 = 줄) | 부분 충족 | `src/arrangement_vim.rs:194`. 문서 변경 뒤 선택이 규칙과 어긋난다(시도 1·2) |
| 5.8.1 `.` 마지막 편집 반복(뷰 구분) | 충족(Normal에서) | `src/note_ops.rs:426`. Step 모드 메뉴 길은 지적 4 |
| 5.8.1 `Shift`가 길이(클립 끝 트림), `J` 합치기 | 충족 | `assets/keymaps/vim.json:223` |
| 5.7 / KM-5 카운트(`3 l`, `2 j`, `2 w`) | 충족 | `src/arrangement_window.rs:99`, `:135` |
| 5.10 배치 뷰 키(`h` `l` 경계, `j` `k` 트랙) 기본 프리셋 그대로 | 충족 | `rev_default_preset_keys_unchanged` |

「부분 충족」 둘은 미충족으로 센다.

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음(이 Task는 UI 스레드만 바꾼다).
- 제품 코드의 `unwrap`/`expect`: `src/arrangement_vim.rs:72`의 `unreachable!`. 바로 위 `if`에서 `Selection`을 돌려주므로 닿지 않는다. 정당.
- 에러가 삼켜지는 곳: 없음. `apply_plan` 실패는 알리고 거짓을 돌린다. `recompute_arrangement_visual`은 기준 트랙이 없으면 비주얼을 조용히 끝낸다(의도).

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 수정 | 비주얼 중 트랙 순서 바꾸기(`track::MoveUp/MoveDown`)가 선택을 다시 계산하지 않는다. 트랙 = 줄 규칙은 행 순서에 기대므로 바꾼 직후의 선택(과 `d`의 대상)이 같은 칸의 규칙과 다르고, 커서를 한 번 옮겼다 돌아오면 선택이 바뀐다. 재현 `brk_visual_selection_stale_after_track_reorder` | `src/window.rs:508`(`keep_current_track`), `src/track_list.rs:162` |
| 2 | 수정 | 비주얼 중 undo·redo로 범위 안 클립이 나타나도 선택에 들지 않는다(`selection_document_changed`는 없어진 클립만 뺀다). 문서 변경 뒤 `recompute_arrangement_visual`을 부르면 1과 함께 풀린다. 재현 `brk_visual_selection_stale_after_undo` | `src/selection.rs:182` |
| 3 | 수정 | 배치 뷰 오퍼레이터 대기가 메뉴·팔레트로 실행한 클립 편집 뒤에도 남는다. 상태줄은 `NORMAL d`인 채이고 다음 `l`이 클립을 지운다. 대기의 끝을 키 관찰(`vim_after_keystroke`)에만 맡겼다. 피아노롤도 같은 길이 있으나(임시 비교로 확인) 이 Task가 대기를 배치 뷰로 넓혔으므로 여기서 막아야 한다(예: 문서 변경이나 대기 밖 Action에서 `clear_operator`). 재현 `brk_pending_operator_survives_menu_clip_action` | `src/vim.rs:504` |
| 4 | 제안 | 배치 뷰 `.` 갈래가 모드를 보지 않는다. Step 모드에서 메뉴 `edit::RepeatLast`가 조합 확정(`step_settle`) 없이 클립을 지우고 Step에 다시 든다. S4-T2c까지는 배치 뷰 `.`이 아예 거절됐으므로 새로 열린 길이다. 피아노롤 Step의 메뉴 `.`도 노트 오퍼레이터를 되풀이한다(기존). Normal에서만 되풀이하거나 결정에 Step 중 `.`의 뜻을 적기를 권한다. 재현 `brk_menu_repeat_last_runs_clip_operator_in_step_mode` | `src/note_ops.rs:426` |
| 5 | 제안 | 마지막 클립에서 `d w`가 아무것도 지우지 않는다(다음 클립 시작이 없어 목적지 없음). vim의 `dw`는 줄 끝까지 지운다. 결정 6절 2의 「커서 클립부터 다음 클립 앞까지」에 마지막 클립의 경우를 적어 두기를 권한다(피아노롤 마지막 노트 `d w`와 같은 태도면 그대로 두어도 된다). 고정 `rev_d_w_on_last_clip_does_nothing` | `src/arrangement_vim.rs:52` |

## 8. 판정

- [ ] 병합 가능
- [x] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

지적 1·2·3(수정)을 고치고 `brk_` 시험 셋(`brk_visual_selection_stale_after_track_reorder`, `brk_visual_selection_stale_after_undo`, `brk_pending_operator_survives_menu_clip_action`)이 통과해야 한다. 지적 4를 거절하면 `brk_menu_repeat_last_runs_clip_operator_in_step_mode`의 처리(기대값을 바꾸는 근거)를 보고서에 적는다.

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다(목록은 제품 코드만 읽고 정했고, 문서로 옮긴 것은 시험 도우미를 본 뒤다)
- [x] 깨뜨리는 테스트를 실제로 실행했다(`CARGO_TARGET_DIR=target/review cargo test -p keyscore-app --test review_s4_t2d`: 11 통과, 4 실패)
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다(`commands/mod.rs`의 메뉴 경로 추가, `const` → `static`은 이 Task의 경로 추가에 딸린다)
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다(`vim_operators.rs`의 시험 하나는 기대값을 바꾸고 이름을 바꿨다. 보고서에 근거가 있다)
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음)
- [x] 스타일 지적을 적지 않았다
