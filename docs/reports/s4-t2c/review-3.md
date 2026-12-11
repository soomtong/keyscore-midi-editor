# 적대적 리뷰: S4-T2c 배치 뷰 클립 키 (리뷰 3회차)

- 리뷰어 세션: 구현자와 다른 새 서브 에이전트 세션. 구현 맥락을 물려받지 않았고 계획·보고서·리뷰 1·2·결정·코드만 읽었다
- 대상 커밋: `a00f08876b401bcfb38bc925aea6aab23fa147c7`(브랜치 `s4/t2c-arrangement-clip-keys`, 리뷰 2 대응 diff `git show a00f088`)
- 리뷰 시험: `crates/keyscore-app/tests/review_s4_t2c_r3.rs`(5개: `brk_` 2 실패, `rev_` 3 통과)
- 실행 환경: macOS(Darwin 27.0.0), rustc 1.100.1, `CARGO_TARGET_DIR=target/review`, app 개별 시험 바이너리만 실행(`review_s4_t2c_r3`, `review_s4_t2c_r2`, `review_s4_t2c`, `arrangement_clip_keys`). 전체·MIDI·재생 시험은 돌리지 않았다

## 1. 코드만 읽고 적은 「내가 검사할 것」

1. `set_current_track`이 트랙이 바뀔 때 기준 칸을 지운다. `Shift+j/k`(`extend_selection` → `move_track` → `select_track_at` → `set_current_track`)가 이 지우기를 지나도 기준 칸을 이동 전에 읽고 이동 뒤 다시 두는가. 내려갔다 올라오는 왕복
2. 트랙이 바뀌지 않는 `Shift+j/k`(끝 트랙)는 `set_current_track`이 아무것도 하지 않는다. 이때도 넓히기가 이어지는가
3. `set_current_track`을 부르는 다른 길(`Alt+j/k` 클립 트랙 옮기기의 현재 트랙 따라가기, `cmd-t` 새 트랙, 마크 점프·검색)이 기준 칸을 지워 선택 자체를 망가뜨리지 않는가
4. 현재 트랙을 `set_current_track` 없이 바꾸는 길: `keep_current_track`(undo/redo·트랙 삭제 뒤 문서 관찰자). 기준 칸을 지우지 않는다
5. 기준 칸의 트랙만 사라지고 현재 트랙은 그대로인 경우(기준 칸을 새 트랙에 둔 뒤 그 트랙 만들기를 undo). `extend_selection`은 `at == here`라 옛 기준을 쓰고 `track_index(anchor)`가 `None`이면 선택을 갱신하지 않고 돌아간다. 그 사이 걸음은 커서를 옮기고 기준 칸을 지운다
6. 수식키 없는 「제자리 이동」: `j`는 끝 트랙에서도 `arrangement_cursor_moved`를 불러 기준 칸을 지우지만 `ctrl-j`·`tab`은 트랙이 그대로면 지우지 않는다
7. 리뷰 1·2의 `brk_` 여섯이 모두 통과하는가

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 `Shift+j/k` 왕복 | 부분(리뷰 2 `rev_shift_extend_mixed_axes_keeps_first_anchor`) | a00f088 뒤 다시 돌려 통과. 왕복 뒤 이어 넓히기는 없음 |
| 2 끝 트랙 `Shift+j` | 없음 | |
| 3 `Alt+j` 뒤 선택 | 있음(`arrangement_clip_keys` `shift-l alt-j`) | 기준 칸 끊김 뒤 이어 넓히기는 없음 |
| 4·5 undo로 기준 트랙이 사라짐 | 없음 | 리뷰 2가 6절에 「선택을 갱신하지 않고 돌아가는 것은 그대로」로 적었으나 시험·분류하지 않음 |
| 6 제자리 이동 | 없음 | 코드 읽기만(범위 밖 관찰) |
| 7 앞 회차 `brk_` | 있음 | 모두 통과 |

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | 두 트랙에서 `shift-l shift-j shift-k shift-l` | 못 깨뜨림: 기준 (T0, 0) 유지, 선택 `[(0,0),(0,BAR)]` | `rev_shift_j_k_round_trip_keeps_anchor` |
| 2 | 한 트랙에서 `shift-l shift-j`(트랙 안 바뀜) 뒤 `shift-l` | 못 깨뜨림: 이어서 넓힘 | `rev_shift_j_on_last_track_keeps_anchor` |
| 3 | `l shift-h alt-j` 뒤 `shift-l` | 못 깨뜨림: 옮긴 클립이 선택에 남고 현재 트랙이 따라가며, 다음 넓히기는 (T1, 0)에서 새로 시작 | `rev_alt_j_keeps_selection_after_anchor_drop` |
| 4 | `l cmd-t shift-k`(기준 (T1,BAR), 선택 `[(0,BAR)]`) 뒤 `cmd-z`로 T1을 없애고 `shift-h` | 깨짐: 커서는 0으로 갔는데 선택은 `[(0,BAR)]`에 남음. 기대 `[(0,0)]` | `brk_undo_removing_anchor_track_freezes_next_extend` |
| 5 | `cmd-t shift-k`(기준 (T1,0)) 뒤 `cmd-z`, `shift-l shift-l` | 깨짐: 첫 걸음이 버려지고 둘째가 새 기준 (T0,BAR)에서 시작해 선택 `[(0,BAR)]`. 기대 `[(0,0),(0,BAR)]` | `brk_undo_removing_anchor_track_drops_first_extend_step` |
| 6 | 리뷰 2 `brk_` 둘, 리뷰 1 `brk_` 넷, 본 시험 재실행 | 못 깨뜨림: `review_s4_t2c_r2` 5/5, `review_s4_t2c` 13/13, `arrangement_clip_keys` 14/14 | (기존 시험) |

깨진 시험의 실패 출력(요지):

~~~
---- brk_undo_removing_anchor_track_drops_first_extend_step ----
assertion `left == right` failed: (T0, 0)에서 두 번 넓혔으니 앞 두 클립
  left: [(0, 3840)]
 right: [(0, 0), (0, 3840)]

---- brk_undo_removing_anchor_track_freezes_next_extend ----
assertion `left == right` failed: 선택은 (T0, BAR) ↔ (T0, 0) 사각형이어야 한다. 사라진 기준 칸 때문에 옛 선택이 남으면 안 된다
  left: [(0, 3840)]
 right: [(0, 0)]

test result: FAILED. 3 passed; 2 failed; 0 ignored
~~~

원인(코드 읽기): `extend_selection`(`arrangement_edit.rs:338`–`351`)은 `at == here`이면 저장된 기준 칸을 쓰고, 걸음(`step`) 뒤 `project.track_index(anchor.0)`가 `None`이면 선택도 기준 칸도 갱신하지 않고 돌아간다. 걸음이 이미 `cursor_moved_quietly(false)`로 기준 칸을 지웠으므로 그 한 걸음은 선택에 반영되지 않고 다음 걸음은 새 기준에서 시작한다. undo는 커서·현재 트랙을 그대로 두므로(`keep_current_track`은 현재 트랙이 사라질 때만 바꾼다) `at == here`가 참인 채 남는다.

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 같은 트랙 클립 겹침 없음 | 아니오 | a00f088은 편집 계획을 바꾸지 않았다 |
| 노트는 클립 안 | 아니오 | 같음 |
| 선택은 존재하는 클립만 | 아니오 | 시도 4·5에서도 남은 선택 `[(0,BAR)]`은 존재하는 클립이다. 사라진 트랙의 클립은 `selection_document_changed`가 뺀다 |
| 실패한 계획은 문서를 바꾸지 않음 | 아니오 | 같음 |
| undo 한 단위와 선택 | 아니오(문서) / 예(선택 사각형) | 문서는 undo가 맞게 되돌린다. 기준 칸만 낡아 다음 넓히기 선택이 결정 5절 1의 사각형과 다르다(시도 4·5) |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 5.10 `Shift` 선택 넓히기 「러버밴드와 같은 선택」 | 부분 충족 | 리뷰 2 지적 1은 고쳐졌다(`window.rs:480`–`482`, 리뷰 2 `brk_` 둘 통과). 남은 길: undo가 기준 칸의 트랙을 없애면 다음 `Shift+이동` 한 걸음이 선택에 반영되지 않는다(`arrangement_edit.rs:338`–`351`, 시도 4·5) |
| 5.10 나머지(`Alt` 조작, `Delete`·`Cmd+X/C/V/D`, `r`, `/`, `Cmd+J`) | 충족 | 리뷰 1·2에서 확인, a00f088은 `set_current_track`에 한 줄만 더했다. `Alt+j`의 현재 트랙 따라가기와 선택 유지는 시도 3으로 확인 |
| 7.5 `Cmd+X/C/V/D`(배치 뷰 클립) | 충족 | 리뷰 1과 같음 |

「부분 충족」은 미충족으로 센다: 5.10 `Shift` 선택 넓히기 1건.

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음(UI 스레드의 기준 칸만 바뀜)
- 제품 코드의 `unwrap`/`expect`: a00f088에 새로 들어온 것 없음
- 에러가 삼켜지는 곳: `extend_selection`의 기준 트랙 못 찾음(`arrangement_edit.rs:348`–`350`). 리뷰 2는 「옛 기준이 남지 않음」으로 보았으나, 걸음은 커서를 옮기고 선택은 그대로 두어 한 걸음이 사라진다(지적 1)

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 수정 | undo(또는 기준 트랙만 사라지는 문서 변경)가 `Shift+이동` 기준 칸의 트랙을 없애도 기준 칸이 남는다. 현재 트랙·커서는 그대로라 `at == here`가 참이고, 다음 `Shift+이동`은 커서만 옮기고 선택을 갱신하지 않는다(그 사이 기준 칸은 지워져 다음 걸음은 새 기준에서 시작). 결정 5절 1 「커서가 움직일 때마다 선택은 기준 칸 ↔ 커서 칸 사각형」 위반. 고치는 길 둘 중 하나: `extend_selection`에서 기준 트랙을 못 찾으면 `here`를 기준으로 삼거나, 문서 관찰자(`document_changed`/`selection_document_changed`)에서 기준 칸의 트랙이 사라지면 기준 칸을 지운다. 재현 `brk_undo_removing_anchor_track_freezes_next_extend`, `brk_undo_removing_anchor_track_drops_first_extend_step` | `arrangement_edit.rs:338`–`351`, `window.rs:495`–`514`, `selection.rs:175`–`201` |

a00f088 자체(리뷰 2 지적 1·제안 2)는 맞다. `Shift+j/k` 왕복(시도 1), 트랙이 안 바뀌는 `Shift+j`(시도 2), `Alt+j` 따라가기(시도 3)는 깨지지 않았고 앞 회차 `brk_` 여섯은 모두 통과한다. 결정 5절 7 문구는 코드(같은 문구 한 번)와 맞다.

## 8. 판정

- [ ] 병합 가능
- [x] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

지적 1(수정)을 고치고 `brk_` 둘이 통과하면 재리뷰한다. 이번이 프로토콜상 마지막 재리뷰 회차이므로(`plan/01-protocol.md` [8] 「3회 재리뷰에도 판정이 안 나면 결정 요청으로 전환」) 다음 처리는 주 세션이 프로토콜에 따라 정한다. 지적 1은 리뷰 1·2와 같은 「기준 칸이 낡는 길」의 마지막 갈래로, 수정 범위는 한두 줄이다.

## 범위 밖 관찰

- 수식키 없는 제자리 이동의 기준 칸 처리가 키마다 다르다(코드 읽기, 시험하지 않음). 마지막 트랙에서 `j`는 `move_track`이 `arrangement_cursor_moved`를 늘 불러 기준 칸을 지우지만, `ctrl-j`·`tab`은 트랙이 그대로면 `set_current_track`이 아무것도 하지 않아 기준 칸이 남고, 경계가 없을 때 `l`(`jump_to_boundary`)도 그대로 돌아간다. 커서가 실제로 움직이지 않았으므로 결정 5절 1을 어긴다고 보지는 않는다. 사람이 「제자리 이동도 끊는다」로 정하면 맞춘다
- `set_current_track`은 이제 피아노롤 뷰에서도 배치 뷰 기준 칸을 지운다. 뷰 전환이 이미 기준 칸을 끊으므로(리뷰 1 지적 2 수정) 관찰되는 차이는 없다
- 리뷰 1 범위 밖 관찰(vim 프리셋 `Normal > Arrangement`의 `shift-h/l/k`)은 그대로이며 S4-T2d 몫이다

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다
- [x] 깨뜨리는 테스트를 실제로 실행했다
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다(a00f088은 `window.rs` 세 줄, 결정·보고서)
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음)
- [x] 스타일 지적을 적지 않았다
