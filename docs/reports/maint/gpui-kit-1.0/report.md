# Task 보고: 정비 gpui-kit 1.0(공식 GPUI 0.3)으로 올리기

- PR: 로컬 브랜치 `maint/gpui-kit-1.0`
- 계획 파일: `docs/reports/maint/gpui-kit-1.0/plan.md`
- 결정: `docs/decisions/2026-12-15-gpui-official-0.3.md`(결정됨: 이전, BSL-1.0 B, Ely A)
- 계획 대비 달라진 점:
  - 설정 창에 `open_then`을 더했다. 설정 창을 열고 그 창에 알리거나 Action을 넘기던 세 곳(보정, 키맵 내보내기·가져오기 전달, 포트 지우기 안내)이 창이 즉시 생긴다고 가정했다. 계획에 없던 회귀라 전체 시험이 드러냈다.
  - 겹 바깥 포커스 처리기(`focus_document_on_press`)를 고쳤다. gpui-component 1.0의 `Button`이 왼쪽뿐 아니라 모든 마우스 버튼에서 `prevent_default`를 하게 바뀌어, 「막혔고 입력란에 포커스가 있으면 입력란 안을 누른 것」이라는 판정이 오른쪽·가운데 누름에서 틀렸다.
  - 계획의 시험 4(창 열기 실패 시 잠금 처리)와 5(`run`의 순서)는 쓰지 않았다(아래 「쓰지 않은 시험」).
  - 계획 파일의 인터페이스 블록을 구현에 맞게 고쳤다.

## 구현 요약

- `Cargo.toml`: `gpui-kit =1.0.0`, `futures 0.3.34`(이미 gpui의 전이 의존, `Shared`·`oneshot`). `cargo tree -p keyscore-app`에 `gpui-pre`·`gpui-fast`가 없다.
- `deny.toml`·`NOTICE`: 사라진 권고 무시 5건 삭제, `xxhash-rust`만 BSL-1.0 예외, GPUI 0.3.0·gpui-kit 1.0.0 고지, Ely 항목 삭제.
- `src/lib.rs`: `open_project_window`·`open_project_window_with_history_limit`가 `OpenWindowTask`를 돌려준다. `New`는 `detach`, `run`은 첫 창이 열린 뒤 `offer_recovery`.
- `src/files.rs`: `open_path`가 `OpenPathTask`. 경로 예약 `PendingOpens`·`reserve`·`Reservation::release`·`is_opening`. 여는 중인 같은 파일 요청은 앞 요청을 기다렸다 다시 열어 같은 창을 받는다. `is_open_anywhere`와 다른 이름으로 저장의 「다른 창이 연 파일」 검사가 여는 중인 경로도 본다. `open_paths`(열기 대화상자·최근 파일)는 요청을 모두 낸 뒤 결과를 모아 원래 창 닫기·실패 시트를 정한다(`settle_opened`).
- `src/autosave.rs`: `offer_recovery`는 띄울 창이 없으면 창을 연 뒤 묻는다(`ask_recovery`). `recover`는 저장본 잠금과 경로 예약을 창 요청 전에 동기로 잡고, 창이 열린 뒤 복구 표시·키 이전·첫 자동 저장·포트 매핑을 한다.
- `src/import_export.rs`: SMF 가져오기가 창 열기를 기다린다.
- `src/settings_window.rs`: 여는 중 다시 부르면 창을 하나 더 열지 않고 마지막 구역을 기억한다. `open_then`.
- `src/window.rs`·`transport_bar.rs`·`inspector.rs`·`search_bar.rs`: 입력란 감싸개가 누름 위치를 남기고(`mark_field_press`), 겹 바깥 처리기는 왼쪽 누름이거나 같은 위치의 누름일 때만 입력란 포커스를 둔다.
- 기계적 수정: Element의 `IntoElement` 자동 구현·`paint_layer` 인수, `ScrollEvent`, `Keystroke::parse_with_os`·`unparse(os)`·`KeyContext::new_with_defaults(os)`(`keymap::KEY_TEXT_OS = Mac`), `KeyBinding::load(…, cx)`.
- 시험: `tests/support/mod.rs`의 `OpenNow::open_now`(요청 → `run_until_parked` → 결과). 238곳을 `.update(|cx| open_…(` → `.open_now(|cx| open_…(`로 기계 치환했다. 단언은 바꾸지 않았다. 새 시험 `tests/maint_gpui_open_window.rs`.

## 테스트 결과

~~~
cargo test --workspace --no-fail-fast(9db2e2d 직전, 샌드박스 밖): 3093 passed, 25 failed
  실패 25 = CoreMIDI -304(MIDIClientCreate) 바이너리 + 시간 시험 + 아래 두 회귀(이후 고침)
  -304 바이너리를 따로 다시 돌림: port_mapping 20/20, review_s2_t5c_r2 15/15, transport_bar 6/6,
    keyscore-midi review_s1_t2_r2 9/9 통과
  keyscore-midi(이 Task가 건드리지 않음)는 main worktree에서도 같은 -304로 9개 실패했다(환경)
  review_s3_t8_r3 pause_just_before_loop_end_can_return_loop_end: main에서도 실패, 3회 중 1회 통과(알려진 시간 시험, HANDOFF)
고친 회귀 두 바이너리: review_s2_t5c_r4 8/8, review_s2_t6a_r2 13/13
새 시험 maint_gpui_open_window 5/5. 가드를 끄면 4개가 실패하는 것을 확인했다(실패 시 오류 시험은 가드와 무관)

release 프레임(SP-2 예산, paint_layer 의미 변경 확인)
  frame_with_10k_notes: 중앙값 1.20 ms, 최대 1.79 ms(S3-T1 1.52 / 1.88)
  frame_with_64x200_clips: 중앙값 1.68 ms, 최대 2.13 ms(S4-T1 3.57 / 4.09)

criterion(scripts/bench-check.py), 세 번째 실행에서 전부 10% 안
  arrangement/scene_64x200 +2.4%, scene_labels_5x36 +7.7%, ksq read +4.0%, write +5.7%,
  pianoroll/scene_10k_notes +2.2%, tempo_map +1.4% / +1.7%
  앞 두 실행은 부하(load 5–7) 아래 한 항목씩 넘었다(ksq write +12.2%, 그다음 arrangement +14.6%·+10.1%).
  같은 시간대 main의 scene_labels_5x36도 10.6–10.7 µs(기준 +7%)라 이 Task와 무관한 흔들림으로 본다.
~~~

| 계획의 테스트 # | 실제 테스트 이름 | 상태 |
| --- | --- | --- |
| 1 | `open_path_같은_경로를_첫_요청이_끝나기_전에_다시_열면_창이_하나다` | 통과 |
| 1 보강 | `open_path_여는_중인_파일을_다른_모양의_경로로_열어도_창이_하나다`(링크, `.` 경로) | 통과 |
| 1 보강 | `open_path_첫_요청이_실패하면_기다린_요청도_제_오류를_낸다` | 통과 |
| 2·3 | `recover_같은_파일의_저장본_둘이면_경로는_한_창에만_붙는다`(예약이 복구 항목끼리, 복구 뒤 파일 열기와 맞물리는지) | 통과 |
| (추가) | `settings_open_창이_열리기_전에_다시_부르면_창이_하나이고_마지막_구역이다` | 통과 |
| 6 | 기존 `keymap_*`·`settings_keymap` | 통과 |
| 7 | release 프레임 두 시험 + criterion | 통과(위) |

쓰지 않은 시험과 이유:

- (리뷰 1 지적 3으로 고침) 처음에는 시험 3·4를 「시험 플랫폼에서 창 열기를 실패시킬 방법이 없다」며 쓰지 않았다. `#[doc(hidden)] fail_next_window_opens` 훅으로 실패를 주입해 `recover_창이_열린_뒤_복구_표시와_경로가_붙고_저장본을_이_실행이_가져간다`, `recover_창을_열지_못하면_잠금과_예약이_풀려_다시_복구하면_경로가_붙는다`를 썼다.
- 5(`run`의 순서): `run`은 실제 플랫폼 진입점이라 시험에서 부를 수 없다. 기존 시험의 `launch_with_recovery`처럼 「창을 연 뒤 `offer_recovery`」 순서는 `run`의 `spawn` 안에 그대로 있다.
- 「요청을 놓으면 창이 열리지 않는다」를 시험으로 썼다가 지웠다. GPUI 문서는 「pending task를 놓으면 요청이 취소된다」고 하지만 시험 플랫폼에서는 창이 열렸다. 앱은 이 성질에 기대지 않는다(모든 요청을 `detach`하거나 기다린다).

## 자동 게이트

- [x] fmt
- [x] clippy -D warnings(워크스페이스, 경고 0)
- [x] test(위: 실패는 모두 CoreMIDI -304와 알려진 시간 시험이고, 따로 돌리면 통과하거나 main에서도 실패)
- [x] deny: advisories ok, bans ok, licenses ok, sources ok
- [x] 단계별 추가 게이트: `scripts/check-deps.sh` ok, criterion 10%(세 번째 실행 통과, 위), release 프레임 예산

## 알려진 한계

- SP-1(키 타임스탬프)은 공식 GPUI 0.3으로 다시 확인하지 않았다. 앱 코드가 아직 쓰지 않으며 S5 착수 전에 확인한다.
- 창 열기가 비동기라 「New」나 파일 열기 직후 같은 틱에는 창이 없다. 그 사이의 사용자 입력은 다음 틱에 처리된다.
- REQ 본문(1, 8.4, 9.1, 9.4, 12절, 참고 문헌)은 결정 문서의 제안표대로 사람이 고친다.

## 리뷰어에게

- 동작 의미가 바뀐 곳은 창 열기의 비동기화뿐이다. `files::open_path`의 예약·대기·재시도, `autosave::recover`의 잠금·예약·창이 열린 뒤 처리 순서, `open_paths`의 원래 창 닫기 조건(요청이 끝날 때 원래 창이 아직 열려 있는지 확인을 더했다)을 깨뜨려 보기 바란다.
- (리뷰 1 지적 1로 고침) 처음 보고서는 「`release` 없이 drop된 예약은 끝남 신호가 끝나 `find`가 건너뛴다」고 적었으나 틀렸다. `Shared::peek`은 누가 poll하기 전에는 `None`이다. 지금은 예약이 `Rc<()>`를 쥐고 등록부가 `Weak`로 생존을 본다.
- `focus_document_on_press`의 새 판정(왼쪽 누름이거나 감싸개가 같은 위치를 남김)은 입력란 가운데 누름의 동작을 바꾼다. 0.7에서는 가운데 누름이 입력란 포커스를 풀었을 것이고, 지금은 입력란에 남는다. 기존 시험은 이 경우를 다루지 않는다.
- 시험 238곳 치환은 기계적이다. `open_now`는 `run_until_parked` 뒤 결과를 꺼내므로, 이전에 창을 연 직후 같은 틱에서 보던 상태를 한 번 더 돈 뒤 본다. 기존 단언이 모두 통과했다.
- MIDI 시험을 돌릴 때는 `-304`가 나면 그 바이너리를 따로 다시 돌린다(HANDOFF 148줄).

## 리뷰 1 답변(판정 「수정 후 재리뷰」)

| # | 처리 | 커밋 |
| --- | --- | --- |
| 1 | 수정. 예약 생존을 `Rc`/`Weak`로 본다(`files::Pending::is_alive`). 리뷰 시험 `review_open_path_놓은_요청의_예약이_남아_다른_이름으로_저장을_막지_않는다` 통과 | `b70bcd2` |
| 2 | 수정. 읽기 전에 잡은 `FileId`를 예약(`Pending::file_id`, `matches`)과 `ProjectDocument::set_file`에 넘긴다. 리뷰 시험 `review_open_path_여는_중_옮긴_파일을_새_이름으로_열어도_창이_하나다` 통과 | `b70bcd2` |
| 3 | 수정. 실패 주입 훅과 계획 시험 3·4. 생존 판정을 끄면 시험 4가 실패함을 확인했다 | `5afa8b5` |
| 4 | 받아들임. `NOTICE`·계획에 `gpui-pre-macros` 0.3.16을 적었다 | `626c412` |
| 5 | 받아들임. `CLAUDE.md`·`plan/00-conventions.md`에 `xxhash-rust` 예외를 적었다 | `626c412` |

지적 1·2는 같은 `Pending` 항목을 고치므로 한 커밋으로 냈다(「지적마다 커밋 하나」의 예외). 시험 3의 단언 가운데 「복구한 저장본을 이 실행이 잠근다」는 첫 자동 저장이 내용 파일을 rename으로 바꿔 성립하지 않으므로 넣지 않고, 복구 대상에서 빠졌는지로 본다.

재리뷰 전 게이트: fmt, 워크스페이스 clippy 경고 0, `cargo deny check` ok, `maint_gpui_open_window` 7/7, `review_maint_gpui_r1` 4/4, 파일·복구 관련 바이너리(아래) 통과.

## 리뷰 2 답변(판정 「수정 후 재리뷰」)

| # | 처리 | 커밋 |
| --- | --- | --- |
| 1 | 수정. 복구가 경로를 예약할 때 잡은 원래 파일 정체를 `ProjectDocument::mark_recovered`에 넘긴다(`files::reserve_with_id`를 복구도 쓴다). 리뷰 시험 `review_recover_여는_중_옮긴_원래_파일을_새_이름으로_열면_복구_창을_받는다` 통과 | `bae1949` |
| 2 | 받아들임. `OpenPathTask`·`OpenWindowTask` 주석을 「놓아도 취소가 보장되지 않는다, 호출자는 늘 `detach`하거나 기다린다」로 고쳤다. 알려진 한계에도 같은 내용이 있다(「쓰지 않은 시험」 셋째 항목) | `58e23a8` |

재리뷰 전 게이트: fmt, 워크스페이스 clippy 경고 0, `cargo deny check` ok, `review_maint_gpui_r2` 4/4, `review_maint_gpui_r1` 4/4, `maint_gpui_open_window` 7/7, `autosave` 26/26, `t7e_autosave` 8/8, `files` 30/30.

## 리뷰 3 답변(판정 「수정 후 재리뷰」)

| # | 처리 | 커밋 |
| --- | --- | --- |
| 1 | 수정. 복구가 끝나 손대지 않은 시트 창을 닫을 때 `file_flow`도 본다(`settle_opened`와 같은 조건). 리뷰 시험 `review_recover_복구_창이_열리는_사이_시트_창에_흐름이_돌면_그_창을_닫지_않는다` 통과 | `6cffa62` |
| 2 | 범위 밖으로 둠. 검색 막대 입력란의 오른쪽 누름이 주 뷰의 맥락 메뉴를 열고 막대를 닫는 동작은 main(gpui-kit 0.7)에서도 같다(리뷰어 확인). HANDOFF 후속 항목으로 넘긴다 | — |

재리뷰 전 게이트: fmt, 워크스페이스 clippy 경고 0, `review_maint_gpui_r3` 5/5, `r2` 4/4, `r1` 4/4, `maint_gpui_open_window` 7/7, `autosave` 26/26, `t7e_autosave` 8/8.

## 리뷰 4와 병합

4회차 판정 「병합 가능」(`review-4.md`). 제안 1(키맵 내보내기 forward 고리로 앱 멈춤, main에도 있음)과 3회차 제안 2는 HANDOFF 후속 항목으로 적었다(4회차 제안 2).

병합 전 전체 시험(`cargo test --workspace --no-fail-fast`, 샌드박스 밖): 3115 통과, 22 실패. 실패는 모두 CoreMIDI `MIDIClientCreate` `-304`(`port_mapping`, `review_s1_t2_r2`, `review_s2_t6d`, `transport_bar`)이고, 네 바이너리를 따로 돌리면 모두 통과한다(HANDOFF의 알려진 환경 문제).
