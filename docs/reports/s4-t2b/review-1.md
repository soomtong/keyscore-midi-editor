# 적대적 리뷰: S4-T2b 배치 계획 함수 (리뷰 1회차)

- 리뷰어 세션: 구현자와 다른 새 서브 에이전트 세션. 구현 맥락을 물려받지 않았고 계획·보고서·결정·코드만 읽었다
- 대상 커밋: `77523a3593026231ef6bf4349d5d8161772851e4`(브랜치 `s4/t2b-arrange-planners`, diff `git diff main...HEAD`)
- 리뷰 시험: `crates/keyscore-core/tests/review_s4_t2b.rs`(12개: `brk_` 1, `obs_` 5, `rev_` 6)
- 실행 환경: macOS(Darwin 27.0.0), `CARGO_TARGET_DIR=target/review`, core 개별 시험 바이너리만 실행

## 1. 코드만 읽고 적은 「내가 검사할 것」

1. `next_bar_line`·`prev_bar_line`이 마디 중간 박자표 변화(짧은 마디), 마디선 위, 틱 0, u64 끝에서 맞는가. `position(t).bar()`와 `bar_start`가 같은 마디 번호 체계를 쓰는가
2. `plan_nudge`의 편집 순서가 서로 지나가는 대상·여러 트랙에서 중간 상태 겹침으로 거짓 거부를 내지 않는가. 같은 차이가 박자표 변화에서 마디선을 벗어나는가
3. `plan_move_track`의 순서(아래로는 아래 트랙부터)가 여러 트랙에 쌓인 대상에서 성립하는가, `TrackChange` 중복·누락
4. 트림이 결정 4절 1 「같은 양」과 4절 2 「클립 끝이 든 마디 경계 기준」 가운데 어느 것을 따르는가. 마디선이 아닌 끝·시작, `TooShort`·`BeforeStart` 경계
5. `plan_join`의 묶음(한 트랙에 하나만 고른 대상), 「하나면 다음 클립」
6. `plan_place`의 기준 자리 루프 종료, 기준 앞에서 시작한 기존 클립이 놓인 클립과 겹쳐 남을 수 있는가, 밀기 양, 기준보다 늦게 시작하는 항목이 있는 트랙
7. `duplicate_offset`의 B 규칙이 짧은 마디·박자표 변화를 걸치는 선택에서 결정 글(「선택 시작이 든 마디의 길이」)과 맞는가
8. `checked`가 「Ok면 적용 성공」을 구조로 보장하는 대신 속성 11이 사실상 동어반복이 되는가(완전성, 즉 「유효한데 Err」를 아무 시험도 안 잡는가). 사본 비용
9. u64 끝에서 패닉 없이 오류가 나는가(뺄셈·덧셈 모두)

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 마디선 경계 | 있음(`bar_lines_follow_meter_changes_and_tick_edges`) | 마디 중간 박자표 변화(짧은 마디)는 없음 |
| 2 밀기 순서 | 있음(단위 + 속성 11의 같은 차이) | 박자표 변화에서 마디선 이탈은 없음(보고서 한계로만) |
| 3 트랙 옮기기 순서 | 있음(단위) | 속성 11의 Ok 사례가 512 가운데 9로 적다 |
| 4 트림 「같은 양」 | 없음 | 대상마다 자기 마디선으로 가는 동작만 시험 |
| 5 합치기 | 있음(단위) | 트랙마다 하나씩 고른 경우 없음 |
| 6 놓기 | 있음(단위 + 속성 12) | 기준보다 늦게 시작하는 항목 앞 클립의 순서 변화 없음 |
| 7 B와 박자표 | 부분(속성 13은 `signature_at` 기준 그대로를 검사) | 짧은 마디·변화 걸침 없음 |
| 8 완전성 | 없음 | 속성 11·12는 Ok일 때만 검사해 「항상 Err」인 구현도 통과 |
| 9 u64 끝 | 부분(`next_bar_line`만) | 계획 함수 쪽 없음 |

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | 마디 중간(1920)에서 3/4로 바뀌어 마디 0이 1920틱인 곳에서 폭 2000의 복제 간격 | 깨짐(2000, 결정 글대로면 3840) | `brk_duplicate_offset_uses_actual_length_of_truncated_bar` |
| 2 | 4/4 → 3/4를 걸치는 두 마디 선택의 복제 위치 | 결정 글과는 맞으나 사본이 마디선 밖(5BAR) | `obs_duplicate_across_meter_change_lands_off_bar_line` |
| 3 | 끝이 마디선인 대상과 아닌 대상을 함께 끝 트림 | 대상마다 양이 다름(+3840, +2880). 결정 4절 1 「같은 양」과 어긋남 | `obs_trim_end_moves_targets_by_different_amounts` |
| 4 | 박자표 변화를 사이에 둔 두 대상 밀기 | 같은 차이 유지, 기준 밖 대상은 마디선 이탈(보고서 한계와 같음) | `obs_nudge_keeps_same_delta_across_meter_change` |
| 5 | 기준보다 늦게 시작하는 항목이 있는 트랙의 빈 자리 클립 | 겹치지 않는 기존 클립이 항목 뒤로 밀려 순서가 바뀜(결정 글과는 맞음) | `obs_place_pushes_untouched_clip_behind_later_item` |
| 6 | 트랙마다 하나씩 고른 두 대상 합치기 | `NothingToJoin`(결정 4절 7 글과 맞음) | `obs_join_one_target_per_track_is_nothing_to_join` |
| 7 | 참조 모델(결정·「끝의 정의」를 글 그대로 옮기고 마디선은 `bar_start`만으로 셈) 대 밀기·트랙 옮기기·끝·시작 트림, 박자표 넷(마디 중간 변화 포함), 2048 사례 | 못 깨뜨림. Ok 1143 / Err 905, 모든 사례에서 Ok 여부와 결과 배치가 일치 | `rev_plans_agree_with_reference_model` |
| 8 | 트랙마다 하나인(서로 안 겹치는) 항목 놓기가 항상 계획되는가, 기준 앞 클립 불변, 1024 사례 | 못 깨뜨림 | `rev_place_with_disjoint_items_always_plans` |
| 9 | u64 끝 클립의 밀기·끝 트림·시작 트림·복제, 기존 클립을 u64 너머로 미는 놓기 | 못 깨뜨림(모두 Err, 패닉 없음, `TickOverflow`) | `rev_u64_edges_return_errors_without_panic` |
| 10 | 같은 트랙의 두 대상을 포트만 다른 트랙으로: `TrackChange` 중복 | 못 깨뜨림(한 번) | `rev_move_track_reports_port_change_once_per_pair` |
| 11 | 같은 시각으로 쌓인 두 트랙 대상을 위·아래로(대상 순서를 뒤집어 줌) | 못 깨뜨림 | `rev_move_track_stacked_targets_in_both_directions` |
| 12 | 노트 10만 개 프로젝트에서 `checked` 포함 `plan_nudge` 한 번 | 못 깨뜨림(디버그 빌드 2.7 ms) | `rev_checked_cost_on_large_project` |

실패 출력(시도 1):

~~~
---- brk_duplicate_offset_uses_actual_length_of_truncated_bar stdout ----
thread 'brk_duplicate_offset_uses_actual_length_of_truncated_bar' panicked at crates/keyscore-core/tests/review_s4_t2b.rs:96:5:
assertion `left == right` failed
  left: 2000
 right: 3840
~~~

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 계획이 Ok면 적용도 Ok | 아니오 | `checked`(arrange.rs:92-96)가 사본에 적용해 본다. `plan_delete`만 예외지만 대상 확인으로 충분 |
| 같은 트랙 클립 겹침 없음 | 아니오 | 모델 편집이 지킴, 시도 7·8 |
| 계획 함수는 프로젝트를 바꾸지 않음 | 아니오 | `&Project` |
| 유효한 계획을 거짓 거부하지 않음(완전성) | 못 찾음 | 시도 7·8(밀기·옮기기·트림·놓기). 합치기·분할·복제는 단위 시험만 |
| 패닉 없음 | 못 찾음 | 뺄셈은 모두 앞선 비교로 보호(arrange.rs:119·134·142·389·412), 시도 9 |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 5.10 `Alt+h/l` 한 마디 앞당김/미룸 | 충족(계획 함수 범위) | arrange.rs:105-147, 시도 7 |
| 5.10 `Alt+j/k` 트랙 옮김, 채널 경고 | 충족 | arrange.rs:160-203, 시도 10·11 |
| 5.10 `Alt+Shift`·`Alt+Ctrl` 비파괴 트림 | 충족(REQ 기준). 결정 4절 1 「같은 양」과는 해석 차(지적 2) | arrange.rs:210-269 |
| 5.10 `/` 분할, `Cmd+J` 합치기 | 충족 | arrange.rs:289-344 |
| 5.10 `r`, 7.5 `Cmd+D` 선택 길이만큼 뒤(결정 B) | 부분 충족(짧은 마디에서 결정 글과 어긋남, 지적 1) | arrange.rs:439-447 |
| 7.5 `Cmd+V` 클립은 겹치면 뒤로 밀기 | 충족 | arrange.rs:356-434, 시도 8 |
| SEQ-2 | 충족(모델 편집만 씀) | arrange.rs 전체 |

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음(core 계획 함수, UI 스레드에서 부름)
- 제품 코드의 `unwrap`/`expect`: 없음. `unwrap_or`(arrange.rs:401·469)는 값이 없는 경우의 기본값으로 정당. `tracks[from]`·`tracks[to]` 색인(188-191)은 `track_index`와 범위 검사로 보장
- 에러가 삼켜지는 곳: 없음. 다만 `plan_trim_start(later)`에서 다음 마디선이 u64를 넘는 경우(`next_bar_line`이 `None`)도 `TooShort`로 나온다(제안 6)

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 수정 | `duplicate_offset`이 「선택 시작이 든 마디의 길이」(결정 4절 5)로 박자표의 명목 길이(`signature_at(start).bar_ticks()`)를 쓴다. 박자표가 마디 중간에서 바뀌어 생긴 짧은 마디(`MeterMap::rebuild`가 한 마디로 셈, SMF 가져오기에서 생김)에서는 실제 마디 길이와 달라 B 규칙의 「한 스텝 이상이면 배수」가 적용되지 않는다. 실제 마디 길이(`next_bar_line(bar_start) - bar_start`)를 쓰거나, 명목 길이로 둔다면 결정에 적는다. 재현 `brk_duplicate_offset_uses_actual_length_of_truncated_bar` | crates/keyscore-core/src/arrange.rs:441 |
| 2 | 수정 | 결정 4절 1은 밀기·트랙 옮기기·트림에 「선택 클립 전부에 같은 양」을 적용한다고 적는데, 트림은 대상마다 자기 끝(시작)의 마디선으로 가서 양이 다르다. 밀기는 4절 1(같은 양)을 우선하고 트림은 4절 2(클립 경계 기준)를 우선해 두 키의 해석이 서로 반대인데, 계획 「리스크」와 보고서 「알려진 한계」는 밀기 쪽만 적었다. CLAUDE.md 규칙대로 결정 문서(4절 1·2)에 트림의 해석을 보완해 적는다(코드 변경은 필요 없을 수 있음). 재현 `obs_trim_end_moves_targets_by_different_amounts` | crates/keyscore-core/src/arrange.rs:210-269, docs/decisions/2026-12-11-s4-t2-clip-operations.md 4절 1·2 |
| 3 | 제안 | 선택이 박자표 변화를 걸치면 「시작 마디 길이의 배수」로 올린 사본이 마디선 밖에 놓인다(B의 취지 「격자를 지킨다」가 깨짐). 결정 글과는 맞으므로 선택: 마디 수를 박자표 맵으로 세어 「선택 끝 이후 첫 마디선 − 시작」(시작이 마디선일 때)으로 올리는 안을 결정에 올린다. 재현 `obs_duplicate_across_meter_change_lands_off_bar_line` | arrange.rs:439-447 |
| 4 | 제안 | 속성 11·12는 계획이 Ok일 때만 검사해, `checked` 때문에 「Ok면 적용 성공·겹침 없음」은 구조상 늘 참이다. 완전성(유효한데 Err)을 잡는 시험이 없어 「항상 Err」인 구현도 통과한다. 참조 모델 차등 시험(이 리뷰의 `rev_plans_agree_with_reference_model` 같은 것)을 제품 시험에 넣고, 합치기·복제의 내용 보존(숨긴 노트, 합치기는 안쪽 제외)도 속성 11에서 검사한다. 원 시험의 MoveTrack Ok 9/512처럼 사례가 적은 종류는 클립 수를 줄인 생성기로 보강한다(이 리뷰 생성기로 MoveTrack Ok 202/530) | crates/keyscore-core/tests/arrange_proptest.rs:181-205 |
| 5 | 제안 | 놓기에서 기준보다 늦게 시작하는 항목이 있는 트랙은, 그 항목 앞 빈 자리에 있어 아무것과도 겹치지 않는 기존 클립까지 항목 뒤로 밀려 순서가 바뀐다. 결정 4절 4 글과는 맞고 보고서 한계 3에도 있다. 상태줄·T2c 시험에서 사용자가 예상하는 동작인지 확인을 권한다. 재현 `obs_place_pushes_untouched_clip_behind_later_item` | arrange.rs:395-421 |
| 6 | 제안 | `plan_trim_start(later)`의 다음 마디선이 u64를 넘으면 `TooShort`가 나온다(`TickOverflow`가 더 정확). 계획 「불변식」은 대상 중복을 `Model(UnknownClip)`로 거부한다고 적었으나 코드는 `DuplicateClipId`다(시험은 코드를 따름). 둘 다 문구 문제 | arrange.rs:256-258, 76-77, plan.md 「불변식」 |
| 7 | 제안 | `checked`는 앱이 같은 편집을 다시 적용하므로 일이 두 번이다. 노트 10만 개에서 디버그 2.7 ms라 지금은 문제없다. 필요해지면 적용한 사본을 돌려주는 길을 둔다 | arrange.rs:92-96 |

범위 밖 관찰

- `Placement`는 (트랙, 시작)만 돌려주고 새 `ClipId`는 적용 때 정해진다. T2c가 「붙인 클립이 선택이 된다」(결정 4절 4)를 하려면 적용 뒤 (트랙, 시작)으로 찾아야 한다(겹침이 없어 유일하므로 가능). T2c 계획에 적어 두기를 권한다.
- 트랙마다 하나씩 고른 대상의 합치기는 `NothingToJoin`이다(`obs_join_one_target_per_track_is_nothing_to_join`). 결정 4절 7 글과 맞지만 T2c 상태줄 문구가 이 경우를 설명해야 한다.
- 결정 1절의 「붙여넣기 밀기·복제 간격 계획 함수(core `transform`)」는 실제 모듈 `arrange`와 이름이 다르다. 이 Task가 더한 「다시 나눔」 줄은 의미를 바꾸지 않는다.

## 8. 판정

- [ ] 병합 가능
- [x] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

지적 1(코드 또는 결정 보완)과 지적 2(결정 보완)를 해결한 뒤 재리뷰한다. 시도 7·8의 차등 시험에서는 밀기·트랙 옮기기·트림·놓기의 동작 결함을 찾지 못했다.

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다
- [x] 깨뜨리는 테스트를 실제로 실행했다
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다(결정 1절과 단계 파일의 「다시 나눔」 한 줄씩은 이 Task의 나눔 기록)
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음)
- [x] 스타일 지적을 적지 않았다
