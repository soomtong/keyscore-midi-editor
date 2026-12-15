# 적대적 리뷰: S4-T4a 배치 뷰 마우스 선택 (리뷰 4회차, 좁은 확인)

- 리뷰어 세션: 구현자와 다른 세션(적대적 리뷰 전용 서브 에이전트, 구현 맥락과 1–3회차 리뷰 세션을 물려받지 않음)
- 대상 커밋: `1090b31`(브랜치 `s4/t4a-clip-mouse-select` HEAD). 3회차 이후 제품 변경은 `d94ca98`, `e838f09`뿐(`git diff 2312562..HEAD -- crates/`: `arrangement/mod.rs` +4, `arrangement_mouse.rs` +14, `window.rs` +2, 리뷰 3 시험 파일)
- 깨뜨리기 시험 파일: `crates/keyscore-app/tests/review_s4_t4a_r4.rs`
- 범위: 결정 `docs/decisions/2026-12-15-s4-t4a-review-limit.md` A에 따른 좁은 확인 리뷰다. 3회차 지적 둘의 수정이 지적을 고쳤는지와, 두 수정이 새 결함을 만들었는지만 본다. 범위 밖의 관찰은 「제안」으로만 적는다.

## 1. 코드만 읽고 적은 「내가 검사할 것」

`git show d94ca98 e838f09`와 그 코드가 닿는 `ProjectDocument::revision`·`apply`·`undo`·`redo`(`document.rs`), `cancel_arrangement_gesture`·`arrangement_press`·`arrangement_view_changed`(`arrangement_mouse.rs`), `set_current_track`·`set_clip_selection`·`document_changed`(`window.rs`), `cursor_moved_quietly`·`selection_document_changed`(`selection.rs`), `clip_nudge`·`clip_move_track`(`arrangement_edit.rs`)만 읽고 적었다. 3회차 시험 파일은 도우미 복사용으로만 열었다.

1. 판이 같은 값으로 돌아가는가: `revision`은 `apply`·`apply_coalesced`에서 `+= 1`, `undo`·`redo`에서 `+= done`이다. 단조 증가라 undo로 누름 때의 값에 되돌아가지 않는다. 창의 `document` 엔티티를 바꿔 끼우는 길(판이 0부터 다시 시작)이 있는가.
2. 거짓 취소: 문서를 바꾸지 않는 길(`seal`, 빈 편집, 실패한 편집, 커서 이동, 트랙 바꾸기)이 판을 올려 살아 있는 러버밴드를 취소하는가.
3. 누름 안의 편집: `mark_gesture_revision`은 누름 처음(`set_clip_gesture(None)` 바로 뒤)이다. 같은 누름 안의 더블클릭 생성(`create_clip_at`)이 판을 올린 뒤에는 조작이 `None`이라 영향이 없는가. 다음 누름의 러버밴드는 새 판을 기억해 취소되지 않는가.
4. 3회차 지적 1의 같은 모양(`clip_move_track`: 편집 → `set_clip_selection` → `select_track_at` → `set_current_track` → 이제 `arrangement_view_changed`)이 옮긴 선택을 덮지 않는가. undo·redo·새 트랙(`cmd-t`, 현재 트랙도 바뀜)도.
5. `set_current_track`이 누름 처리 중에 불릴 때(`arrangement_move_to_cell` → `select_track_at`): 조작은 `None`으로 비워져 있어 러버밴드를 되살리거나 선택을 덮지 않는가. `update_clip_band` → `set_clip_selection`이 다시 `set_current_track`을 부르는 재귀는 없는가.
6. `keep_current_track`(문서 관찰자 안, 현재 트랙이 사라진 undo)이 `set_current_track` → `update_clip_band`를 부를 때: 판 어긋남으로 취소(`restore` 거짓)만 하고, 이어지는 `selection_document_changed`의 취소와 겹쳐도 문제가 없는가.
7. 취소 뒤 끌기·뗌: `Cancelled`는 끌기에서 무시되고 뗌은 `_ => return`이라 선택을 바꾸지 않는가.

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 판 단조·엔티티 교체 | 없음 | 코드 확인: `self.document =` 대입 없음, `revision: 0`은 생성자뿐 |
| 2 문서를 바꾸지 않는 키 뒤 러버밴드 유지 | 부분 | r3 `tab_scroll_during_band_recomputes_selection`은 뗌만 본다. 키 뒤 이어지는 끌기는 없다 |
| 3 더블클릭 생성 뒤 다음 러버밴드 | 없음 | |
| 4 `alt-k`·undo·redo·`cmd-t` 중 러버밴드 | 없음 | r3 `nudge_during_band_keeps_nudged_clip_selected`는 `alt-l`만 |
| 5 누름 중 `set_current_track` | 부분 | r1–r3 누름 시험이 간접으로 지난다 |
| 6 `keep_current_track` 경로 | 없음 | 코드로만 확인(아래 4절) |
| 7 취소 뒤 끌기·뗌 | 부분 | r3 시도 1은 뗌만 |

## 3. 깨뜨리기 시도

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | 러버밴드로 D 선택 뒤 누른 채 `right tab`(문서 그대로), 이어 행 1까지 끌기 | 못 깨뜨림: 러버밴드 살아 있음, C·D로 다시 계산, 뗀 뒤 같음 | `non_edit_keys_during_band_keep_band_live` |
| 2 | T1 빈 곳 더블클릭으로 클립 생성(판 증가) 뒤 새 러버밴드로 그 클립, 이어 D까지 | 못 깨뜨림: 새 누름이 새 판을 기억해 취소되지 않음 | `band_after_double_click_create_is_not_cancelled` |
| 3 | D를 민 뒤 러버밴드로 D, 누른 채 `cmd-z`, 이어 끌기·뗌. 그 뒤 `cmd-shift-z`와 새 러버밴드 | 못 깨뜨림: 취소, 선택 D 유지, 끌기·뗌 무시. 새 러버밴드는 정상 다시 계산 | `undo_during_band_cancels_and_later_band_works` |
| 4 | 러버밴드 중 `cmd-shift-z`(redo) | 못 깨뜨림: 취소, 민 D 선택 유지 | `redo_during_band_cancels_and_keeps_selection` |
| 5 | 러버밴드로 D, `right`, `alt-k`(D를 T1으로, `set_current_track` 경유) | 못 깨뜨림: 옮긴 D 선택 유지, 현재 트랙 1, 재귀·패닉 없음 | `move_track_during_band_keeps_moved_clip_selected` |
| 6 | 대조: 러버밴드 없이 같은 `alt-k` | 같은 선택 | `obs_move_track_without_band_keeps_selection` |
| 7 | 러버밴드 중 `cmd-t`(새 트랙, 현재 트랙 바뀜) | 못 깨뜨림: 취소, 이후 끌기·뗌이 선택을 바꾸지 않음 | `new_track_during_band_cancels` |
| 8 | 러버밴드 뒤 다른 행 클립 클릭·`Cmd+클릭`, 다시 다른 행 빈 곳 누름 → 끌기 | 못 깨뜨림: 누름 중 `set_current_track`이 앞 러버밴드를 되살리거나 선택을 덮지 않음 | `press_on_other_track_does_not_revive_or_overwrite` |

실행: `CARGO_TARGET_DIR=target/review cargo test -p keyscore-app --test review_s4_t4a_r4` → 8 통과. 같은 대상으로 `review_s4_t4a_r3`(10)·`review_s4_t4a_r2`(11)·`review_s4_t4a_r1`(13)·`arrangement_mouse_select`(17)·`arrangement_mouse_pure`(6)·`arrangement`(23)·`arrangement_clip_keys`(14)·`track_management`(14) 모두 통과. 3회차 실패 3건(`nudge_during_band_keeps_nudged_clip_selected`, `last_track_key_during_band_recomputes_selection`, `tab_scroll_during_band_recomputes_selection`)이 이제 통과한다. 시험 파일은 `cargo clippy -p keyscore-app --test review_s4_t4a_r4 -- -D warnings`와 `cargo fmt --all -- --check`를 통과한다.

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 문서가 바뀌면 러버밴드 취소, 선택은 바뀐 문서에 맞춘 그대로(결정 3절 5) | 못 깨뜨림 | 시도 3·4·5·7, r3 시도 1. `update_clip_band`가 판을 먼저 보므로 관찰자보다 먼저 오는 커서·트랙 따라가기도 취소만 한다(`arrangement_mouse.rs:299-305`) |
| 문서가 그대로면 러버밴드는 취소되지 않음 | 못 깨뜨림 | 시도 1·2·8. 판은 `apply`·`apply_coalesced`(빈 편집·실패 제외)·`undo`·`redo`(실제로 한 경우)에서만 오르고 단조다(`document.rs:126-179`). 문서 엔티티는 바뀌지 않는다 |
| 끄는 동안 선택 = 그린 직사각형 안의 클립(MS-1) | 못 깨뜨림 | r3 `last_track_…`·`tab_scroll_…` 통과, 시도 1 |
| `set_current_track`의 다시 계산이 재귀·선택 덮어쓰기를 하지 않음 | 못 깨뜨림 | 누름 중에는 조작이 `None`(`arrangement_mouse.rs:86-87`), `set_clip_selection`은 트랙을 바꾸지 않는다(`window.rs:437-449`). 시도 5·8. `keep_current_track` 경로는 판 어긋남으로 `cancel(false)`만 하고 뒤따르는 `selection_document_changed`의 취소는 `Cancelled`라 아무것도 안 한다(코드 확인) |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| 7.4 「마우스 선택은 `v` 비주얼과 같은 선택 상태」, 「키 조작과 같은 Action, 선택 상태 공유」 | 충족 | `crates/keyscore-app/src/arrangement_mouse.rs:299-305`, r3 시도 1 시험, 시도 3–7 |
| MS-1 러버밴드 미리보기 | 충족 | `crates/keyscore-app/src/window.rs:504-507`, r3 `last_track_…`·`tab_scroll_…` 통과 |
| 7.4 나머지 행(클릭·`Cmd`·`Shift`·러버밴드·더블클릭·`Esc`) | 범위 밖(3회차 충족, 이번 변경이 닿지 않음) | r1–r3 시험 통과 |

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음(변경은 UI 스레드 코드만)
- 제품 코드의 `unwrap`/`expect`: 없음(두 커밋 전부)
- 에러가 삼켜지는 곳: 없음

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 제안 | `arrangement_view_changed`의 문서 주석이 아직 「휠·핀치로 뷰포트가 바뀐 뒤」다. 이제 커서 따라가기·트랙 바꾸기·줌 키에서도 불리고, 판이 바뀌었으면 다시 계산 대신 취소한다는 점을 적으면 다음 수정자가 덜 헷갈린다 | `crates/keyscore-app/src/arrangement_mouse.rs:276` |

3회차 지적 확인: 지적 1은 고쳐졌다(r3 `nudge_during_band_keeps_nudged_clip_selected` 통과, 같은 모양의 `alt-k`·undo·redo·`cmd-t`도 시도 3–7에서 취소만 한다). 지적 2는 고쳐졌다(r3 `last_track_…`·`tab_scroll_…` 통과). 두 수정이 만든 새 결함(거짓 취소, 판 되돌아감, 누름 중 재귀·덮어쓰기)은 찾지 못했다.

## 8. 판정

- [x] 병합 가능
- [ ] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다(3회차 시험 파일은 도우미 복사용으로만 열었다)
- [x] 깨뜨리는 테스트를 실제로 실행했다
- [x] REQ ID를 하나씩 대조했다(좁은 확인 범위의 행만)
- [x] `git diff`에 Task 범위 밖의 변경이 없다(3회차 이후 제품 변경은 두 커밋 20줄)
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다
- [x] 새 의존성이 있으면 라이선스를 확인했다(새 의존성 없음)
- [x] 스타일 지적을 적지 않았다(제안 1은 주석 내용의 정확성)
