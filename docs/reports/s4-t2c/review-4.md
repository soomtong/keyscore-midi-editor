# 적대적 리뷰: S4-T2c 배치 뷰 클립 키 (리뷰 4회차)

좁은 확인(결정 2026-12-11-s4-t2c-review-limit.md A). 범위는 3회차 지적 1의 수정 커밋 `9e41a71`(`extend_selection`의 기준 트랙 확인)뿐이다.

- 리뷰어 세션: 구현자와 다른 새 서브 에이전트 세션. 구현 맥락을 물려받지 않았고 결정·리뷰 3·보고서·`git show 9e41a71`·관련 코드만 읽었다
- 대상 커밋: `4c7730f270544f8bcb0958abad7dac7db4d1eb64`(브랜치 `s4/t2c-arrangement-clip-keys` HEAD. 제품 코드 변경은 `9e41a71`의 `arrangement_edit.rs` 조건 하나)
- 리뷰 시험: `crates/keyscore-app/tests/review_s4_t2c_r4.rs`(9개: `rev_` 9 통과, `brk_` 없음)
- 실행 환경: macOS(Darwin 27.0.0), rustc 1.100.1, `CARGO_TARGET_DIR=target/review`, app 개별 시험 바이너리만 실행(`review_s4_t2c_r4`, `review_s4_t2c_r3`, `review_s4_t2c_r2`, `review_s4_t2c`, `arrangement_clip_keys`). 전체·MIDI·재생 시험은 돌리지 않았다

## 1. 코드만 읽고 적은 「내가 검사할 것」

1. 3회차 재현 `brk_undo_removing_anchor_track_*` 둘이 통과하는가
2. 확인은 지금 문서에서 기준 트랙 id를 찾는다(`self.project_snapshot(cx).track(anchor.0)`). 기준 트랙이 undo로 사라졌다가 넓히기 없이 redo·undo로 돌아오면 옛 기준을 다시 쓴다. 기준 칸을 끊은 사건(수식키 없는 이동·`Cmd+A`)이 없으므로 결정 5절 1과 맞는가
3. 기준 트랙이 사라진 동안 넓혔다면 새 기준이 잡히고(`set_extend(Some((here, now)))`), 트랙이 돌아와도 옛 기준이 되살아나지 않는가
4. 트랙 삭제(`track::Delete`)는 현재 트랙만 지우고 `select_track_at` → `set_current_track`을 지나 기준 칸을 끊는다. 기준이 현재 트랙에 있을 때와 다른 트랙에 있을 때 모두 다음 넓히기가 지금 칸에서 시작하는가
5. 트랙 순서 바꾸기(`track::MoveUp/MoveDown`)는 `RemoveTrack` + `InsertTrack`으로 id를 지킨다. 확인을 지나 기준 칸이 남고, 사각형은 지금 행으로 계산된다. 기준 트랙 자신의 행이 바뀌어도 같은가
6. 수정이 보통 넓히기(여러 축 왕복)와 기준이 아닌 트랙만 사라진 경우를 끊지 않는가(확인이 너무 넓지 않은가)
7. 기준 트랙이 사라진 뒤 첫 걸음이 제자리 `Shift+j`(끝 트랙)여도 새 기준을 잡는가

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 3회차 재현 | 있음(`review_s4_t2c_r3.rs`) | 5/5 통과 |
| 2·3 사라졌다 돌아온 기준 트랙 | 없음 | 이번에 추가 |
| 4 트랙 삭제 | 없음(배치 뷰 넓히기와 함께는) | 이번에 추가 |
| 5 트랙 순서 바꾸기 | 없음 | 이번에 추가 |
| 6 보통 넓히기 | 부분(`arrangement_clip_keys`, 리뷰 2 `rev_shift_extend_mixed_axes_keeps_first_anchor`) | 세 트랙 왕복, 다른 트랙 undo를 추가 |
| 7 제자리 트랙 걸음 | 없음 | 이번에 추가 |

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | 3회차 재현 다시 실행 | 못 깨뜨림: `review_s4_t2c_r3` 5/5 | (기존 시험) |
| 2 | 기준 (T1, 0)을 잡고 redo로 T1을 없앤 뒤 undo로 돌려놓고 `shift-l` | 못 깨뜨림: 선택 `[(0,0),(1,0)]`(돌아온 기준 ↔ (T0, BAR)). 기준을 끊는 사건이 없었으므로 5절 1과 맞다 | `rev_anchor_track_back_by_undo_keeps_anchor` |
| 3 | 같은 길에서 T1이 없는 동안 `shift-l`, 그 뒤 undo로 T1을 돌려놓고 `shift-l` | 못 깨뜨림: 첫 걸음은 (T0, 0)에서 다시 시작해 `[(0,0)]`, 둘째는 새 기준을 이어 `[(0,0),(0,BAR)]`. 옛 기준이 되살아나지 않음 | `rev_extend_while_anchor_track_gone_then_back_keeps_new_anchor` |
| 4 | 기준 (T1, 0), 현재 T0에서 `track::Delete` 뒤 `shift-l` | 못 깨뜨림: 현재 트랙이 바뀌며 기준이 끊기고 `[(0,0)]` | `rev_track_delete_of_current_restarts_extend` |
| 5 | 세 트랙, 기준 = 현재 (T1, 0)에서 한 걸음 넓힌 뒤 `track::Delete`, `shift-l` | 못 깨뜨림: (T2, BAR)에서 다시 시작해 `[(1,BAR)]` | `rev_track_delete_of_anchor_track_restarts_extend` |
| 6 | 기준 (T0, 0), 커서 (T1, 0)에서 `track::MoveDown`(행 T0, T2, T1) 뒤 `shift-l` | 못 깨뜨림: 기준 id 유지, 사각형이 행 0–2라 `[(0,0),(1,0),(2,0)]` | `rev_track_reorder_keeps_anchor_by_id` |
| 7 | 기준 트랙 자신(T0)을 `track::MoveDown`으로 행 1로 옮긴 뒤 `shift-l` | 못 깨뜨림: 기준 유지, `[(1,0),(1,BAR)]` | `rev_track_reorder_of_anchor_track_keeps_anchor` |
| 8 | 세 트랙 `shift-l shift-j shift-l shift-j` 뒤 `shift-k shift-h` | 못 깨뜨림: 여섯 클립 → `[(0,0),(1,0)]` | `rev_plain_extend_unchanged` |
| 9 | 기준 (T0, 0)을 잡은 뒤 undo로 다른 트랙(T1)만 없애고 `shift-l` | 못 깨뜨림: 기준 유지, `[(0,0),(0,BAR)]` | `rev_undo_removing_other_track_keeps_anchor` |
| 10 | 3회차 재현의 undo 뒤 첫 걸음을 제자리 `shift-j`로, 이어 `shift-l shift-l` | 못 깨뜨림: 새 기준 (T0, BAR)을 잡고 `[(0,BAR),(0,2·BAR)]` | `rev_undo_removing_anchor_track_then_track_step` |
| 11 | 앞 회차·본 시험 재실행 | 못 깨뜨림: `review_s4_t2c` 13/13, `review_s4_t2c_r2` 5/5, `arrangement_clip_keys` 14/14 | (기존 시험) |

시도 10은 처음에 기대값을 잘못 적어(`[BAR, 2·BAR)` 사각형에 두 클립을 기대) 한 번 실패했다. 사각형 정의상 제품 동작이 맞아 시험의 걸음을 하나 늘려 고쳤다. 결함이 아니다.

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 같은 트랙 클립 겹침 없음 | 아니오 | 9e41a71은 편집 계획을 바꾸지 않았다 |
| 노트는 클립 안 | 아니오 | 같음 |
| 선택은 존재하는 클립만 | 아니오 | 선택은 `rubber_band`가 지금 문서로 만든다. 시도 2–10 모두 존재하는 클립만 |
| 넓히기 선택 = 기준 칸 ↔ 커서 칸 사각형(결정 5절 1) | 아니오 | 시도 1–10. 기준 트랙이 없을 때 지금 칸을 기준으로 삼으므로 `track_index(anchor)`가 `None`인 조기 반환(`arrangement_edit.rs:353`)에는 이제 닿지 않는다 |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 5.10 `Shift` 선택 넓히기 「러버밴드와 같은 선택」 | 충족 | `arrangement_edit.rs:338`–`345`. 3회차 재현 통과, 이웃 사례(redo·삭제·순서 바꾸기) 시도 2–7 |

범위 밖 REQ(클립 편집 나머지)는 좁은 확인 범위가 아니어서 대조하지 않았다.

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음(UI 스레드의 기준 칸 확인만)
- 제품 코드의 `unwrap`/`expect`: 9e41a71에 새로 들어온 것 없음
- 에러가 삼켜지는 곳: `extend_selection`의 `track_index` 조기 반환(`arrangement_edit.rs:353`–`355`)은 남아 있으나, 기준 트랙은 바로 앞에서 확인했고 `now`는 현재 트랙이므로 닿는 길을 찾지 못했다

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| - | - | 없음 | - |

## 8. 판정

- [x] 병합 가능
- [ ] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

9e41a71은 3회차 지적 1을 고친다. 같은 원인의 이웃 사례(기준 트랙이 redo·undo로 사라졌다 돌아옴, 트랙 삭제, 트랙 순서 바꾸기)에서 결정 5절 1을 어기는 길을 찾지 못했고, 보통 넓히기와 기준이 아닌 트랙의 변경도 깨지지 않았다.

## 범위 밖 관찰

- 결정 5절 1은 문서 변경(undo/redo, 트랙 순서 바꾸기)이 기준 칸을 끊는지 정하지 않는다. 지금 동작은 「기준 트랙이 지금 문서에 있으면 유지」다. 그래서 순서 바꾸기로 커서 행과 기준 행 사이에 다른 트랙이 끼면 다음 넓히기가 그 트랙의 클립도 고른다(시도 6). 사각형을 지금 행으로 읽으면 결정과 맞으므로 결함으로 보지 않았다. 사람이 「문서 변경은 기준 칸을 끊는다」로 정하면 문서 관찰자에서 지우는 쪽으로 맞출 수 있다
- 사라졌던 기준 트랙이 넓히기 없이 돌아오면 옛 기준이 다시 쓰인다(시도 2). 위와 같은 이유로 결정 위반은 아니다
- 리뷰 3의 범위 밖 관찰(제자리 이동의 키별 처리, vim 프리셋 `shift-h/l/k`는 S4-T2d)은 그대로다

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다
- [x] 깨뜨리는 테스트를 실제로 실행했다
- [x] REQ ID를 하나씩 대조했다(좁은 범위의 5.10 넓히기)
- [x] `git diff`에 Task 범위 밖의 변경이 없다(9e41a71은 `arrangement_edit.rs` 조건 하나, 결정·보고서)
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음)
- [x] 스타일 지적을 적지 않았다
