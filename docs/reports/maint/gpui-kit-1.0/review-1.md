# 적대적 리뷰: 정비 gpui-kit 1.0(공식 GPUI 0.3)으로 올리기 (리뷰 1회차)

- 리뷰어 세션: 구현자와 다른 세션(구현 컨텍스트를 물려받지 않은 새 에이전트)
- 대상 커밋: `56fd98e`(브랜치 `maint/gpui-kit-1.0`, main 대비 7커밋)
- 리뷰 시험: `crates/keyscore-app/tests/review_maint_gpui_r1.rs`(4개, 2개 실패 = 지적 1·2)

## 1. 코드만 읽고 적은 「내가 검사할 것」

보고서와 시험을 열기 전에 `git diff main...HEAD -- crates/keyscore-app/src deny.toml NOTICE`만 읽고 적었다.

1. 여는 중(창이 아직 없음)인 경로를 같은 경로·링크·하드 링크·대소문자·`..`·옮긴 이름으로 다시 열면 창이 하나인가.
2. 예약(`Reservation`)이 `release` 없이 drop되는 경로(요청 취소, `autosave::recover`의 창 열기 실패 `continue`) 뒤에 그 경로가 「여는 중」으로 남지 않는가. `PendingOpens::find`·`reserve`는 `Shared::peek()`으로 끝남을 가리는데, `peek`은 누가 poll해야 완료를 기록한다.
3. 여는 중인 경로로 다른 창이 다른 이름으로 저장·내보내기하면 거부되는가(`save_as_named`, `import_export.rs:458`).
4. 복구와 파일 열기 교차: 파일을 여는 중에 그 파일의 저장본을 [복구]하면 복구 창은 경로 없이 열리는가. 반대 순서도.
5. 복구에서 창 열기가 실패하면 잠금(`claim`)이 풀리는가, 예약이 남지 않는가. `remove_dead_locks`가 잠금이 창으로 넘어간 뒤에 도는가. 호스트 창 닫기가 호스트가 이미 닫힌 경우를 견디는가.
6. `open_paths`: 원래 창 닫기 판단이 요청이 끝난 시점의 상태(손대지 않음, 흐름 없음, 아직 열림)로 되는가. 실패 시트 호스트가 없을 때 새 창을 기다리는가.
7. 설정 창 `open_then`: 여는 중 두 번 부르면 창 하나, 콜백 각 한 번, 마지막 구역. 열린 뒤 부르면 바로 한 번. 실패하면 불리지 않음(그리고 `opening` 표시가 풀림).
8. 포커스: 입력란 포커스 상태에서 겹 바깥 버튼의 오른/가운데 누름은 문서로, 입력란 안의 오른/가운데 누름은 입력란에 남는가. `field_press`가 남아 다음 누름을 잘못 판정할 수 있는가.
9. 시험 치환: `open_now`가 `run_until_parked`로 중간 상태를 지나쳐 단언이 약해진 곳.
10. `deny.toml` 예외가 `xxhash-rust` 하나로 좁은가, `NOTICE`의 판·crate 목록이 `Cargo.lock`과 맞는가, `gpui-pre*`가 트리에서 정말 사라졌는가.

## 2. 실제 테스트와의 차이

| 내가 검사하려던 것 | 실제 테스트 존재 여부 | 비고 |
| --- | --- | --- |
| 1 여는 중 같은 파일 다른 모양 경로 | 부분 | `maint_gpui_open_window`가 같은 경로·심볼릭 링크·`.` 경로를 본다. 하드 링크·옮긴 이름은 없다. 옮긴 이름은 깨진다(지적 2) |
| 2 drop된 예약 잔존 | 없음 | 보고서는 「끝남 신호가 이미 끝나 `find`가 건너뛴다」고 적었으나 사실이 아니다(지적 1) |
| 3 여는 중 다른 이름 저장·내보내기 | 없음 | 코드상 `is_opening`을 본다. 시험 플랫폼에서 대화상자 답과 창 열기의 순서를 고정할 수 없어 리뷰 시험도 쓰지 않았다 |
| 4 복구·열기 교차 | 부분 | 복구끼리(`recover_같은_파일의_저장본_둘이면…`)만 있다. 리뷰 시험으로 「열기 먼저, 복구 뒤」를 더했다(통과) |
| 5 복구 창 열기 실패 | 없음 | 계획 시험 4를 쓰지 않았다(보고서: 실패시킬 방법이 없다). 바로 그 경로에 지적 1이 있다 |
| 6 `open_paths` 원래 창 닫기 | 기존 시험만 | 비동기 사이 원래 창이 닫히거나 바뀌는 경우는 없다. 코드상 끝난 시점에 다시 본다 |
| 7 `open_then` | 부분 | `open` 세 번(구역)만 있다. 콜백 횟수·순서는 리뷰 시험으로 더했다(통과) |
| 8 포커스 판정 | 기존 시험 | `review_s2_t5c_r3`·`r4`의 오른/가운데 누름 시험이 그대로 통과한다 |
| 9 시험 치환 | 해당 없음 | 아래 3절 끝 |
| 10 deny·NOTICE | 게이트 | `cargo deny check licenses bans sources` ok. `gpui-pre-macros`가 남아 있다(지적 4) |

## 3. 깨뜨리기 시도

실행: `CARGO_TARGET_DIR=target/review cargo test -p keyscore-app --test review_maint_gpui_r1` → 2 통과, 2 실패.

| # | 시도 | 결과(깨짐/못 깨뜨림) | 추가한 테스트 |
| --- | --- | --- | --- |
| 1 | `open_path` 요청을 놓은(drop) 뒤, 그 경로를 문서로 가진 창이 없는 상태에서 다른 창이 그 경로로 다른 이름으로 저장 | 깨짐. 「다른 창이 이미 이 파일을 열고 있다」로 거부된다. 예약 항목이 「여는 중」으로 남았다 | `review_open_path_놓은_요청의_예약이_남아_다른_이름으로_저장을_막지_않는다` |
| 2 | `open_path(P)`를 요청하고 같은 틱에 P를 Q로 옮긴 뒤 `open_path(Q)` | 깨짐. 같은 파일이 창 둘(WindowId 1, 2)에 열린다 | `review_open_path_여는_중_옮긴_파일을_새_이름으로_열어도_창이_하나다` |
| 3 | 파일 P 열기를 요청(예약)하고 같은 틱에 P의 저장본 복구 시트에 [복구] | 못 깨뜨림. 복구 창은 경로 없이, 경로는 파일 창 하나에만 | `review_recover_파일을_여는_중이면_복구_창은_경로_없이_열린다` |
| 4 | 설정 창이 열리기 전 `open_then` 두 번(구역 None, Input), 열린 뒤 한 번 더 | 못 깨뜨림. 창 하나, 콜백 1·2가 그 창으로 각 한 번(열리기 전에는 불리지 않음), 구역 Input, 셋째는 바로 한 번 | `review_settings_open_then_여는_중_두_번_부르면_콜백이_각각_한_번` |

시험 치환(검사 9): main과의 차이에서 `open_now`·`mod support` 줄과 `Keystroke`·`ScrollEvent` 기계 수정을 뺀 나머지를 모두 읽었다. 단언이 바뀐 곳은 없고, 더해진 것은 설정 창 전달 시험 한 곳의 `run_until_parked`(창이 다음 틱에 열리므로 필요)뿐이다. `open_now`는 창이 열린 뒤 `run_until_parked`를 한 번 더 돌지만 시계는 움직이지 않으므로(자동 저장 타이머 등은 그대로) 이전에 창을 연 직후 보던 상태가 지나가 버리는 단언은 찾지 못했다. 다만 이전 동기 열기에서 「같은 틱」이라 성립하던 성질(예: 지적 2의 정체 기억)은 치환된 시험이 더 이상 보지 않는다. 그 몫은 새 시험이 맡아야 하는데 빠져 있다.

## 4. 불변식 점검

| 불변식 | 공개 API로 깨뜨릴 수 있는가 | 경로 |
| --- | --- | --- |
| 모델 불변식(겹침, 노트는 클립 안, 채널) | 아니오 | `core`·`text`·`midi`·`ai` 변경 없음(`git diff --stat` 확인) |
| 같은 파일 두 창 금지(S2-T7a, IO-1 Task) | 예(경합) | 지적 2: `files::open_path` 요청 → 파일 옮김 → 새 이름으로 `open_path`. 한 틱 안의 경합이라 실사용 빈도는 낮으나 이전에는 성립했다 |
| 저장본 한 번만 복구(잠금) | 아니오 | `claim`은 창 요청 전에 동기로 잡히고 실패 시 drop으로 풀린다. `remove_dead_locks`는 잠금이 창으로 넘어간 뒤 돈다 |
| 경로 예약은 창이 열리면 풀린다 | 예 | 지적 1: 예약이 `release` 없이 drop되면 영구히 「여는 중」 |

## 5. REQ 대조

| 요구사항 ID | 충족 / 부분 충족 / 미충족 | 근거(파일:줄) |
| --- | --- | --- |
| IO-1(파일 열기·저장, S2-T7a의 같은 파일 두 창 금지) | 부분 충족 | `files.rs:118`–`170`. 지적 1(잘못된 「다른 창이 연 파일」 거부), 지적 2(옮긴 파일 두 창) |
| IO-5(자동 저장·복구) | 충족 | `autosave.rs:632`–`730`. 잠금·예약·창 뒤 처리 순서. 단 실패 경로에 지적 1의 예약 잔존 |
| 9.1(UI 프레임워크) | 충족(결정 기준) | REQ 본문은 아직 `gpui-pre` 스냅샷이나 결정 `2026-12-15-gpui-official-0.3.md`가 사람 결정으로 대체했고, 본문 수정은 사람 몫으로 남겼다. `gpui-pre-macros`가 남은 점은 지적 4 |
| 8.4(라이선스·NOTICE) | 충족 | `deny.toml` 예외가 `xxhash-rust` 하나, `cargo deny check licenses bans sources` ok. `NOTICE` 판이 `Cargo.lock`과 맞다 |
| 7.6(설정 창 하나) | 충족 | `settings_window.rs:144`–`197`, 리뷰 시험 4 |

「부분 충족」은 미충족으로 센다.

## 6. 실시간·에러 경로

- 스케줄러 경로의 할당·락·로그: 없음. `keyscore-midi`·`core` 변경 없음.
- 제품 코드의 `unwrap`/`expect`: 이 diff로 더해진 것 없음. (gpui-kit 1.0 `open_window`의 `expect("open_window ran its build closure")`는 외부 crate.)
- 에러가 삼켜지는 곳:
  - `autosave.rs:682` 복구 창 열기 실패를 `continue`로 버린다(이전과 같음). 그러나 이제 같은 자리에서 예약이 `release` 없이 drop된다(지적 1).
  - `settings_window.rs:181` 설정 창 열기 실패 시 `after` 콜백을 조용히 버린다(문서화됨). `RemoveVirtualPort`의 안내 문구가 사라지나 창이 없으니 띄울 곳도 없다. 지적하지 않는다.
  - `files.rs`의 `open_paths` 호스트 창도 열지 못하면 `eprintln!`(이전과 같음).

## 7. 지적 사항

| # | 심각도(차단/수정/제안) | 내용 | 파일:줄 |
| --- | --- | --- | --- |
| 1 | 수정 | `Reservation`이 `release` 없이 drop되면 등록부 항목이 「여는 중」으로 영구히 남는다. `futures::future::Shared::peek()`은 어떤 복제본이 poll해 완료를 기록하기 전에는 `None`이므로, `find`의 「취소돼 지우지 못한 항목은 신호가 이미 끝나 있어 건너뛴다」와 `reserve`의 청소(`retain(peek().is_none())`) 둘 다 동작하지 않는다(보고서 「리뷰어에게」 둘째 항목도 사실과 다르다). 그동안 `is_opening`·`is_open_anywhere`가 참이라, 그 경로로 다른 이름 저장·내보내기가 「다른 창이 연 파일」로 거부되고 복구는 그 파일의 경로를 떼고 연다. 누가 같은 경로를 `open_path`로 다시 열어 그 신호를 기다려야 풀린다. 제품 경로: `autosave::recover`에서 창 열기가 실패하면(`OpenError::Model`, 앱 종료 중 `app is quitting`, 플랫폼 실패) `continue`로 예약이 drop된다. 재현: `review_open_path_놓은_요청의_예약이_남아_다른_이름으로_저장을_막지_않는다`(요청 drop으로 같은 drop 경로를 탄다). 계획 시험 4를 쓰지 않은 바로 그 경로다 | `crates/keyscore-app/src/files.rs:185`–`191`, `:215`–`221`, `crates/keyscore-app/src/autosave.rs:682`–`684` |
| 2 | 차단 | 여는 중인 파일을 그 틱 안에 옮기고 새 이름으로 열면 같은 파일이 두 창에 열린다. `PendingOpens`는 경로(`same_file`: 정규 경로 또는 둘 다 있는 inode)만 보는데 옛 경로는 이미 없다. 또 `set_file`이 정체(`FileId::of`)를 창이 열린 뒤에 잡으므로 첫 창도 옮긴 파일의 정체를 잃는다(옛 경로가 없으면 `None`, 그 자리에 다른 파일이 오면 그 파일의 정체). 이전 동기 열기에서는 `moved_file_still_matches_remembered_identity`·`review_r2_open_renamed_file_activates_existing_window`가 지키던 성질이다. 보고서 「알려진 한계」에 적혀 있으나 결정 없이 동작을 바꾼 것이다. 읽은 시점(요청 시)의 정체를 예약과 `set_file`에 함께 넘기면 닫힐 틈으로 보인다. 재현: `review_open_path_여는_중_옮긴_파일을_새_이름으로_열어도_창이_하나다` | `crates/keyscore-app/src/files.rs:135`–`160`, `:185`–`191` |
| 3 | 수정 | 계획 시험 4(`recover_창을_열지_못하면_잡은_저장본을_다른_실행이_가져갈_수_있다`)와 3(창 열기 뒤 복구 표시·첫 자동 저장)이 없다. 4는 보고서가 「시험 플랫폼에서 실패시킬 방법이 없다」고 했으나 `open_project_window`는 문서 생성 실패(`OpenError::Model`)를 `Task::ready(Err)`로 돌려주므로 실패 주입 경로가 있다(예: 복구가 쓰는 히스토리 상한을 시험에서 낮출 수 있게 하거나, 지적 1처럼 실패 경로를 함수로 떼어 시험). 지적 1이 바로 이 빠진 시험의 자리에서 나왔다 | `docs/reports/maint/gpui-kit-1.0/plan.md` 테스트 목록 3·4, `crates/keyscore-app/tests/maint_gpui_open_window.rs` |
| 4 | 제안 | 계획 「끝의 정의」의 「`gpui-pre`가 `cargo tree -p keyscore-app`에 없다」와 보고서의 같은 문장은 엄밀히 맞지 않는다. Zed 스냅샷의 proc-macro `gpui-pre-macros 0.3.16`(Apache-2.0)이 `gpui-base`·`gpui-component`·`gpui-kit` 아래 남아 있다(`cargo tree -i gpui-pre-macros`). 빌드 시점 매크로라 바이너리 고지 대상은 아니지만, 보고서·NOTICE 주석에 「gpui-kit 1.0이 아직 `gpui-pre-macros`를 쓴다」를 적어 두어야 다음 정비에서 헷갈리지 않는다 | `docs/reports/maint/gpui-kit-1.0/report.md` 구현 요약 첫 줄, `NOTICE` |
| 5 | 제안 | `CLAUDE.md`·`plan/00-conventions.md`의 라이선스 허용 목록 문장에 `xxhash-rust`(BSL-1.0) crate 예외가 빠져 있다. 결정 1 B는 REQ 8.4 문구에 예외를 덧붙이자고 제안했으니, 에이전트가 읽는 두 문서도 같은 예외를 적어야 다음 Task가 BSL crate를 보고 결정 요청을 다시 쓰지 않는다 | `CLAUDE.md` 핵심 코딩 규칙, `plan/00-conventions.md:39` |

차단: 불변식 위반, REQ 미충족, 실시간 규율 위반, 데이터 손실 가능성.
수정: 버그, 누락 테스트, 잘못된 에러 처리.
제안: 구현자가 거절할 수 있음. 거절 이유를 보고서에 적는다.

지적 1은 저장을 막을 뿐 데이터를 잃지 않아 수정으로 둔다. 지적 2는 같은 파일이 두 창에 열려 두 창이 번갈아 저장하면 나중 저장이 앞 저장을 덮으므로 「데이터 손실 가능성」에 들어 차단으로 둔다. 한 틱 안에 바깥에서 파일을 옮겨야 하는 좁은 경합이라, 고치지 않고 받아들이려면 결정 요청으로 사람이 정해야 한다.

## 8. 판정

- [ ] 병합 가능
- [x] 수정 후 재리뷰
- [ ] 범위 재정의 (이유: )

## 체크리스트 (판정 전에 전부 확인)

- [x] 테스트를 읽기 전에 1번을 썼다
- [x] 깨뜨리는 테스트를 실제로 실행했다
- [x] REQ ID를 하나씩 대조했다
- [x] `git diff`에 Task 범위 밖의 변경이 없다(`core`·`text`·`midi`·`ai` 변경 없음, REQ 본문 변경 없음)
- [x] 기존 테스트가 지워지거나 `#[ignore]`되지 않았다
- [x] 새 의존성이 있으면 라이선스를 확인했다(`futures`는 MIT/Apache-2.0, `xxhash-rust` BSL-1.0 예외, `gpui-pre-macros` Apache-2.0)
- [x] 스타일 지적을 적지 않았다
