# 단계 출구: S4 클립과 배치 뷰

- 기준 커밋: `main` `8283c7e`(S4-T5b 병합)
- 작성: 계획자 에이전트, 2026-12-16
- 서명: (사람이 적음)

## Task 결과

S4-T2는 단계 파일 「나눔」 「다시 나눔」 줄대로 T2a~T2d 넷으로, S4-T5는 T5a·T5b 둘로 나눠 진행했다. S4-T1은 리뷰 2 수정을 브랜치 `s4/t1-review-2-fixes`로 따로 병합했다.

| Task | 내용 | 리뷰 | 병합 | 보고서 |
| --- | --- | --- | --- | --- |
| S4-T1 | 배치 뷰 Element(트랙×시간 격자, 클립 블록·가사, 커서, 선택, 재생 헤드, 줌·스크롤, `v` 전환, Step 고스트) | 3회, 1·2회차 수정 후 재리뷰, 3회차 병합 가능 | 481f76a, 리뷰 2 수정 32b85e6 | `docs/reports/s4-t1/` |
| S4-T2a | 클립 모델 연산(core: 숨긴 노트 보관, 끝·시작 비파괴 트림, 분할·합치기, 트랙 옮기기, `.ksq`, proptest) | 1회, 병합 가능 | 3626512 | `docs/reports/s4-t2a/` |
| S4-T2b | 배치 계획 함수(core `arrange`: 밀기·트랙 옮기기·트림·분할·합치기·지우기·붙여넣기 밀기·복제 간격 B) | 2회, 1회차 수정 후 재리뷰, 2회차 병합 가능 | bceb289 | `docs/reports/s4-t2b/` |
| S4-T2c | 배치 뷰 클립 키(`Alt` 밀기·트림, `Shift` 선택, 지우기·클립보드·복제·반복·분할·합치기, 채널 경고) | 3회 모두 수정 후 재리뷰(상한 도달) + 결정 `2026-12-11-s4-t2c-review-limit.md` A의 좁은 확인 1회(review-4), 병합 가능 | f037429 | `docs/reports/s4-t2c/` |
| S4-T2d | 배치 뷰 vim 오퍼레이터·비주얼·카운트의 클립 단위 | 3회, 1·2회차 수정 후 재리뷰, 3회차 병합 가능 | b5ddcf3 | `docs/reports/s4-t2d/` |
| S4-T3 | 트랙 관리와 `Tab` 트랙 이동(채널 10 건너뛰기, 마지막 편집 음높이) | 2회, 1회차 수정 후 재리뷰, 2회차 병합 가능 | 3bd6e39 | `docs/reports/s4-t3/` |
| S4-T4a | 배치 뷰 마우스 선택(클릭·수식키·러버밴드·더블클릭) | 3회 모두 수정 후 재리뷰(상한 도달) + 결정 `2026-12-15-s4-t4a-review-limit.md` A의 좁은 확인 1회(review-4), 병합 가능 | 9a0b754 | `docs/reports/s4-t4a/` |
| S4-T4b | 클립 드래그 이동·끝 조절·`Alt` 복제(`Edit::MoveClips`, 고스트) | 2회, 1회차 수정 후 재리뷰, 2회차 병합 가능 | 9f7e02b | `docs/reports/s4-t4b/` |
| S4-T5a | 새 프로젝트 기본값(`Project::starter()`)과 주 뷰 위 세그먼트 버튼 | 2회, 1회차 수정 후 재리뷰, 2회차 병합 가능 | af08f38 | `docs/reports/s4-t5a/` |
| S4-T5b | 클립의 시스템 클립보드(SMF·텍스트)와 창 간·앱 간 붙여넣기 | 2회, 1회차 수정 후 재리뷰, 2회차 병합 가능 | 8283c7e | `docs/reports/s4-t5b/` |

끼어든 정비: 공식 GPUI 0.3 이전(`maint/gpui-kit-1.0`, 병합 8711095, 결정 `2026-12-15-gpui-official-0.3.md`). S4-T3과 S4-T4a 사이에 병합했고 S4 Task는 아니다.

## 자동 게이트 (계획자가 `main` `8283c7e`에서 실행, 2026-12-16)

- [x] `cargo fmt --all -- --check`: 통과
- [x] `cargo clippy --workspace --all-targets -- -D warnings`: 경고 0
- [x] `cargo test --workspace --no-fail-fast`: 3315 passed, 22 failed, 2 ignored(1시간판 측정용으로 원래 무시하는 것). 실패 22는 모두 `MIDIClientCreate` `-304`(mouse_drag_preview 1, port_mapping, review_s2_t5c_r2, keyscore-midi review_s1_t2_r2, 마지막은 자식 프로세스 안의 `-304`). 네 바이너리를 `--test-threads=1`로 따로 다시 돌려 1·20·15·9 모두 통과했다. 진짜 실패는 없다.
- [x] `cargo deny check`: advisories·bans·licenses·sources ok
- [x] `scripts/check-deps.sh`: ok, `scripts/check-deps.test.sh`: 16 passed, `scripts/bench-check.test.sh`: 8 passed
- [x] 클립 proptest(단계 파일 출구 게이트 「클립 proptest 통과」): 아래 파일이 모두 위 전체 시험에 들어 있고 통과했다.
  - `crates/keyscore-core/tests/clip_ops_proptest.rs`: 임의 클립 조작 수열 뒤 불변식, undo 전부 되돌리면 원본·redo 재생, 트림 뒤 창 복원 = 원본, 분할 → 합치기 = 원본(S0-T2 이월 Q1)
  - `crates/keyscore-core/tests/arrange_proptest.rs`: 배치 계획 함수(`arrange`) 결과 적용 가능·겹침 없음, 붙여넣기 순서, 복제 간격 B
  - `crates/keyscore-core/tests/arrange_drag.rs`: 드래그 이동·복제·트림 계획(S4-T4b)
  - `crates/keyscore-app/tests/arrangement_mouse_pure.rs`, `arrangement_drag_pure.rs`, `arrangement_vim_pure.rs`: 앱 쪽 순수 계산(S4-T4a·T4b·T2d)
- [x] 키 테이블 UI 시험 `crates/keyscore-app/tests/arrangement_clip_keys.rs`(REQ 5.10 표): 위 전체 시험에서 통과.
- [x] 벤치 `python3 -I scripts/bench-check.py`(전체 시험 뒤 따로): 7개 모두 기준 안. `arrangement/scene_64x200` 71787.5 ns(기준 70381.9, +2.0%), `arrangement/scene_labels_5x36` 10770.1 ns(+8.2%), `ksq/read_100k_notes` -0.5%, `ksq/write_100k_notes` +0.1%, `pianoroll/scene_10k_notes` -2.6%, `tempo_map` 둘 -0.6%·-1.6%.
- [x] release 프레임 시험: `cargo test -p keyscore-app --release --test arrangement frame_with_64x200_clips_fits_60fps_budget_in_release -- --nocapture` 중앙값 1.62 ms, 최대 2.15 ms(블록 5800 그림). 피아노롤 `--test pianoroll frame_with_10k_notes_fits_60fps_budget_in_release` 중앙값 1.24 ms, 최대 1.92 ms. 둘 다 16.7 ms 안.

### 실행 메모

- 전체 시험은 백그라운드 `--no-fail-fast`로 돌린다(약 20–35분, HANDOFF). 사람 Mac(macOS 27.0.1)에서는 MIDI 시험 바이너리 10–24개가 `MIDIClientCreate` `-304`로 실패하는 일이 반복됐다(S4-T2b~T5b 병합 전 전체 시험). 실패한 바이너리를 따로 다시 돌려 통과하면 환경 문제로 본다(HANDOFF 후속, 직렬 실행 Task는 아직 안 열렸다). `rg -n 'FAILED|panicked' <로그>`.
- 벤치는 전체 시험이 끝난 뒤 따로 돌린다.

## 사람이 확인할 항목

앱 실행은 저장소 루트에서 다음과 같다.

~~~
cargo run -p keyscore-app --release
~~~

출구 게이트의 수동 항목:

- [ ] M4 게이트(단계 파일): 픽스처 곡을 열어 배치 뷰에서 후렴 클립을 복제·이동·분할·합치고 저장 후 다시 열어 같음.

  픽스처: `assets/fixtures/04-band.ksq`(트랙 넷 Melody 외, 트랙마다 8마디 클립 하나, 트랙 `clips` 길이 30720틱). 후렴만 따로 둔 픽스처는 없다. 8마디 클립 하나를 4마디째 시작(틱 `4 × 3840`)에서 나눠 뒤쪽 4마디를 「후렴」으로 삼는다(`assets/fixtures/`의 `.ksq`는 모두 트랙마다 클립 하나여서, 후렴 클립이 이미 나뉜 픽스처가 필요하면 새로 만들어야 함). 원본 픽스처를 덮어쓰지 않도록 먼저 다른 이름으로 저장한다.

  키는 기본 프리셋 기준이고 `assets/keymaps/default.json`의 「Normal > Arrangement」 컨텍스트, REQ 5.10 표, 시험 `crates/keyscore-app/tests/arrangement_clip_keys.rs`에서 확인했다.

  1. `cmd-o`로 `assets/fixtures/04-band.ksq`를 연다. 곧바로 `cmd-shift-s`(다른 이름으로 저장)로 작업용 사본(예: `chorus-check.ksq`)에 저장한다.
  2. Normal에서 `v`를 눌러 배치 뷰로 간다. 트랙 4개의 8마디 클립 블록이 보이고 이름·가사는 블록 안에 흐리게 보인다. 커서는 트랙 1 틱 0이다.
  3. 분할: `ctrl-l`을 4번 눌러 커서를 4마디 뒤(마디 5의 시작)로 보내고 `/`(시험 `slash_splits_cursor_clip_and_cmd_j_joins_back`이 `ctrl-l /`로 한 마디 뒤 분할을 확인한다). 트랙 1 클립이 `[0–4마디][4–8마디]`로 나뉜다. 이어서 `j /`를 세 번 반복해(`j`는 틱 유지) 트랙 2–4도 같은 자리에서 나눈다. `ctrl-k`로 첫 트랙에 돌아온다.
  4. 후렴 선택: 커서가 트랙 1의 4마디 시작에 있는 상태에서 `shift-j`를 세 번. 네 트랙의 `[4–8마디]` 클립이 한꺼번에 선택된다(`Shift+이동`은 러버밴드와 같은 선택).
  5. 복제: `cmd-d`. 선택 범위 바로 뒤(마디 8–12)에 사본이 놓이고 사본이 선택된다(결정 B: 복제 간격은 시작이 든 마디 단위로 올림. `r`도 같은 복제). 곡 끝이 12마디가 된다.
  6. 이동: `alt-l`을 한 번. 선택된 사본 네 개가 한 마디 뒤(마디 9–13)로 간다. `alt-h`로 한 마디 앞으로 되돌려 마디 8에 맞는지 보고, 다시 `alt-l`로 마디 9에 둔다. 한 번의 `alt-l`은 undo 한 단계다(`repeated_alt_l_is_one_undo`).
  7. (참고) 트랙 간 이동 `alt-j`·`alt-k`와 채널 경고: 이 픽스처는 네 트랙이 같은 구간을 채워 겹침 거부 문구만 나온다. 경고는 시험 `alt_j_moves_clip_down_and_warns_on_channel_change`가 고정한다. 눈으로 보려면 `cmd-t`로 빈 트랙을 만들어 클립을 옮겨 보고 `cmd-z`로 되돌린다.
  8. 합치기: `escape`로 선택을 비우고 `ctrl-k`로 트랙 1, `h`(`cursor::PrevClipBoundary`, 클립 경계 하나씩)를 커서가 틱 0(첫 클립 시작)에 닿을 때까지 누른다. `cmd-j`. 트랙 1의 `[0–4][4–8]`이 `[0–8마디]` 하나가 된다(숨긴 노트가 없으면 원본 모양). 합칠 이웃이 없으면 상태줄에 「합칠」 문구가 뜬다.
  9. (리뷰 초점, 비파괴 트림) `j`로 트랙 2로 내려가(틱 0 유지) `[0–4마디]` 클립에서 `alt-shift-h`로 끝을 한 마디 줄이고(숨긴 노트는 지워지지 않음) `alt-shift-l`로 늘리면 노트가 돌아오는지 본다. 늘린 상태로 둔다.
  10. 기대하는 최종 모양: 트랙 1 `[0–8][9–13]`, 트랙 2–4 `[0–4][4–8][9–13]`(트랙 2는 9번에서 줄였다 늘린 뒤 같은 길이). 각 클립의 노트 수를 `cmd-s` 전에 기억해 둔다.
  11. `cmd-s`로 저장하고 `cmd-w`로 닫은 뒤 `cmd-o`로 사본을 다시 열어 `v`로 배치 뷰를 연다. 10번의 모양, 사본 클립 위치, 노트(피아노롤 `Enter`로 들어가 확인)가 같다. 줄였다 늘린 클립의 숨긴 노트가 저장·불러오기 뒤에도 복원되는지(단계 파일 「리뷰 초점」)를 한 번 더 보려면 9번에서 늘리기 전에 저장하고 다시 열어 `alt-shift-l`을 눌러 본다.
- [ ] S4-T5b 결정 4절 3의 수동 항목: 다른 앱이 만든 SMF로 배치 뷰 붙여넣기를 한 번 확인한다. 다른 앱(DAW 등)에서 SMF(예: `crates/keyscore-midi/tests/data/smf/`의 공개 샘플 곡)를 열어 영역을 복사한 뒤, KeyScore 배치 뷰에서 커서를 놓고 `cmd-v`. 가져온 내용의 틱 0이 커서 틱에 맞고, 클립 있는 트랙이 현재 트랙부터 아래 트랙에 차례로 놓이고, 뒤 클립은 밀리고, 트랙이 모자라면 전체가 거부되는지 본다. 마디 9에서 시작하는 SMF는 커서 뒤 8마디에 놓이는 것이 의도다(결정 4절 3). 두 번째 KeyScore 프로세스를 거치는 왕복(클립 이름·색·숨긴 노트는 가지 않음)도 같이 본다.
- [ ] 이 보고서 서명.

S4 Task의 에이전트 해석 확인(S5를 막지 않음, 다르게 보면 결정 문서를 고치거나 후속 Task로 연다). 출처는 HANDOFF 「남은 작업」과 각 결정 문서의 상태 줄이다.

- [ ] S4-T2c: 결정 `2026-12-11-s4-t2-clip-operations.md` 5절(`Shift+이동` 기준 칸 규칙, 커서 따라가기, 붙여넣기 트랙 모자라면 거부, `p`·`P`도 같은 붙여넣기, 클립 클립보드는 앱 안만이었으나 T5b가 시스템 클립보드로 넓힘, 복제·반복 한 묶음). 좁은 확인 리뷰 관찰: undo/redo·트랙 순서 바꾸기 같은 문서 변경이 기준 칸을 끊을지(지금은 기준 트랙이 남으면 이어짐). 실제 창의 키 반복 감각과 경고 문구 길이.
- [ ] S4-T2d: 같은 결정 6절. 특히 「트랙 = 줄」 비주얼(피아노롤의 읽기 순서와 다름), `d j` 없음, 마지막 클립에서 `d w`는 대상 없음.
- [ ] S4-T3: 결정 `2026-12-11-s4-t3-track-management.md`(10 건너뛰기 뒤 16번째 트랙은 채널 1, 마지막 편집 음은 저장하지 않음·`Tab` 계열에만, 클립 없는 목적지에서 뷰 유지, 트랙 복제 안 만듦, 여러 클립 복제 때 `ClipId` 순 마지막, 텍스트 가져오기도 기억을 바꿈).
- [ ] S4-T4a: 결정 `2026-12-15-s4-t4-clip-mouse.md` 2–3절(여러 트랙 클립 선택, 트랙 아래 빈 자리 러버밴드, 더블클릭 빈 곳 클립을 빈 구간으로 줄임, 수식키 두 번째 누름은 넣기·빼기, 누름은 스크롤하지 않음). 실제 창의 감각.
- [ ] S4-T4b: 같은 결정 5절. 특히 5절 7: 여러 트랙 대상을 함께 끌 때 기준 자리가 하나라 겹치지 않아도 대상이 끈 자리보다 더 가거나 다른 트랙의 대상 밖 클립이 밀릴 수 있다. 끝 조절 같은 양(MS-2), `Alt` 복제 뒤 커서는 누른 칸, 칸 누름은 비주얼을 끝내되 선택을 남김(2절 3). 끄는 동안 자동 스크롤 없음.
- [ ] S4-T5a·T5b: 결정 `2026-12-16-s4-t5-new-project-and-clipboard.md`, 특히 4절(승인된 「클립·노트 클립보드 따로」를 유지하고 다른 앱 내용만 배치 뷰에서 클립으로 가져옴, 앞에 쉼표가 있는 글·먼 자리 SMF는 커서보다 뒤에 붙음).
- [ ] S4-T1·T2a: 배치 뷰 커서는 창에 하나인 커서(틱)와 `current_track`을 쓰며 따로 두지 않는다(S4-T1 계획 2절, 에이전트 해석). 숨긴 노트는 화면에 보이지 않는다(T2a 한계).
- [ ] 환경(이월, S3 출구와 같음): Surge XT 수신(SP-3), 실제 키보드·IME(SP-1), 120 Hz 디스플레이(SP-2).

## 결정 요약 (S4에서 정한 것)

- 사람이 정함
  - `2026-10-26-duplicate-offset-grid.md`: B(복제·반복 간격을 시작이 든 마디 단위로 올림), 2026-12-11. 구현은 S4-T2b(`arrange::duplicate_offset`)와 S4-T2c(피아노롤 `duplicate_offset(notes, step)`)
  - `2026-12-11-s4-t2-clip-operations.md` 1–4절: 나눔, 숨긴 노트 보관, 클립 편집, 배치 계획의 세부. 문서 상태 줄은 「결정됨(에이전트 해석을 사람이 모두 승인, YoungTaek, 2026-12-11)」이다. 시작 트림도 비파괴, 합치기는 안쪽 숨긴 노트를 버림, 붙여넣기 밀기는 뒤 클립 전부를 간격 유지하며 밂, 배치 뷰의 한 스텝 = 한 마디
  - 리뷰 상한(재리뷰 3회 뒤 좁은 확인 1회): `2026-12-11-s4-t2c-review-limit.md` A, `2026-12-15-s4-t4a-review-limit.md` A
  - `2026-12-15-gpui-official-0.3.md`: 공식 GPUI 저장소 0.3으로 이전, 남은 결정 1은 B, 2는 A(maint, 2026-12-15)
  - 이전 결정 가운데 S4가 따른 것: `2026-10-12-clip-split-and-velocity.md`(분할 규칙, 사람)
- 에이전트 해석(`MEMORY.md` 「세부 판단 위임」, 사람이 바꿀 수 있음, 확인 목록은 위)
  - `2026-12-11-s4-t2-clip-operations.md` 5절(배치 뷰 키의 앱 세부)과 6절(vim 클립 단위). 문서에 「사람 확인 대기」로 적힘
  - `2026-12-11-s4-t3-track-management.md`
  - `2026-12-15-s4-t4-clip-mouse.md`
  - `2026-12-16-s4-t5-new-project-and-clipboard.md`(그 4절이 인용하는 승인 사항: 결정 `2026-12-11-s4-t2-clip-operations.md` 4절 9·5절 4, 클립 클립보드는 노트 클립보드와 따로)
- REQ 문구: S4에서 REQ를 고친 결정은 찾지 못했다(`docs/decisions/`의 S4 문서에 REQ 수정 후속이 없다).
- 결정 대기(S4를 막지 않음, `rg -l "상태: 결정 대기" docs/decisions/` 결과)
  - `2026-10-12-quantize-grid-lengths.md`: S5 전
  - `2026-10-11-ai-model-defaults.md`: S7 전
- HANDOFF의 「결정 대기」 목록에 남아 있던 `2026-10-26-duplicate-offset-grid.md`는 「결정됨」으로 고쳤다.

## 알려진 한계와 이월

### 단계 파일 이월 줄 대조

`plan/stages/14-S4-clips-and-arrangement.md`의 이월 줄 8개(S4-T1 셋, S4-T2 셋, S4-T3 하나, S4-T5 하나)와 나눔 줄 셋을 보고서로 대조했다. 하나(트랙 복제의 `ClipId` 새로 발급)는 조건부로 남았고 나머지는 S4 안에서 처리했다.

- (S3-T1 리뷰 1 제안 7) `view::ZoomIn/ZoomOut/ZoomReset/CenterCursor`를 뷰에 따라 나눔: S4-T1(보고서 구현 요약 `pianoroll_window.rs`). 기존 시험 `review_s3_t1_r2`의 기대를 고쳤다
- (S3-T2) 배치 뷰 우클릭 마크 메뉴: S4-T1. 보고서는 「우클릭 메뉴는 트랙 행 위에서만 열린다」(알려진 한계)까지만 적었고 「마크 설정·마크로 이동」 항목의 시험 이름은 찾지 못했다. 사람이 메뉴를 한 번 열어 본다
- (S3-T2) `select::All`이 배치 뷰에서 클립 전부 선택: S4-T1(시험 `select_all_in_arrangement_selects_every_clip_and_escape_clears`)
- (S3-T2) `transport::PlayFromCursor`가 배치 뷰 커서부터: S4-T1(`play_from_cursor_tick()`, 두 뷰 모두 커서 틱)
- (S3-T2) `cursor::NextClip/PrevClip/ClipStart/ClipEnd`·마크: 배치 뷰 커서를 따로 두지 않아 나눌 일이 없다. 공유 커서를 옮기는 모든 길이 `cursor_moved_quietly`를 지나며 배치 뷰 뷰포트가 따라간다(S4-T1 「계획 대비 달라진 점」). 배치 뷰용 `h`/`l`은 `cursor::PrevClipBoundary/NextClipBoundary`
- (S3-T4c, 결정 `2026-10-17-mode-entry-view.md`) 배치 뷰 Step 격자 커서·고스트 클립: S4-T1(시험 `step_in_arrangement_draws_cursor_and_ghost_on_grid`, `step_ghost_is_blocked_when_next_clip_is_in_the_way`, `step_ghost_at_clip_end_shows_the_extension`). 글 표시는 크기 0의 접근성 요소로 남겼고 그 문구 보강은 S8-T4로 넘김
- (S0-T2, 결정 Q1) 분할 → 합치기 = 원본 속성 시험: S4-T2a(`clip_split_then_join_is_identity`, `crates/keyscore-core/tests/clip_ops_proptest.rs`)
- (S3-T3c·S3 출구) 배치 뷰 vim 오퍼레이터·비주얼·카운트의 클립 단위, 클립에 맞지 않는 텍스트 객체는 결정 문서에: S4-T2d(결정 `2026-12-11-s4-t2-clip-operations.md` 6절, `i n`은 없음)
- (S3-T3a·S3 출구) 복제·반복 간격 B: S4-T2b(core `duplicate_offset`)와 S4-T2c(피아노롤 `duplicate_offset` B, 기존 시험 `clipboard_notes` 기대값 변경)
- (S0-T2 리뷰) 트랙 복제는 `ClipId`를 새로 발급: S4-T3은 트랙 복제를 만들지 않았다(REQ 7.6 트랙 메뉴에 없음, 결정 `2026-12-11-s4-t3-track-management.md` 6절). 만들게 되면 `ClipId`를 새로 발급한다는 조건만 결정 문서에 남음. 후속 트랙 복제 Task가 없어 이 줄은 아직 열려 있다
- (S4-T1 리뷰 1 제안 6) 메인 영역 상단 세그먼트 버튼: S4-T5a
- 나눔 줄: S4-T2a~T2d, S4-T5a·T5b는 위 표대로 모두 병합

뒷 단계 파일에 이미 있는 S4발 이월 줄(`rg -n 'S4' plan/stages/1[5-8]*.md`): S8-T4(`plan/stages/18-S8-release.md`)의 「이월(S4-T1 리뷰 3 제안 2)」 하나다. 배치 뷰 Step 접근성 글(`arrangement_step`)이 클립을 늘리는 밀어 넣기를 알리지 않는 점. 시험 `review_s4_t1_r3::arrangement_step_text_does_not_mention_push_extension`의 기대를 함께 고친다. `plan/stages/15-S5-sequence-and-play.md`는 「선행: S4」 한 줄뿐이고 S4발 이월은 없다.

단계 파일에 아직 적히지 않고 HANDOFF 「남은 작업」에만 있는 S4발 후속(S5 전에 단계 파일 이월 줄로 옮길지 정한다): 아래 Task별 한계의 「후속」 표시 항목들.

### Task별 알려진 한계 (각 보고서에 적힌 것 가운데 남은 것)

- S4-T1: 라벨(이름·가사)은 보이는 블록마다 매 프레임 `shape_line`으로 다시 만든다(24 px 이상 블록만, 느리면 캐시). 행 높이 28 px·박 선 숨김 8 px·라벨 최소 폭 24 px·기본 배율은 REQ에 없는 값(S8 테마와 함께). 배치 뷰 커서는 창에 하나인 커서라 피아노롤에서 옮긴 틱이 그대로다. 빈 자리(트랙 행 밖)를 눌러도 아무 일이 없다. 블록 안 노트 미리보기 없음. 마우스 줌은 커서를 따라가지 않음. Step 접근성 글은 S8-T4로 넘김.
- S4-T2a: 숨긴 노트는 화면에 보이지 않는다. `ExtendClip`(Step 이어 쓰기)이 숨긴 노트를 되살린다. 합치기는 안쪽 숨긴 노트를 버린다(undo로 복구). 시작 앞에서 시작해 창 안으로 이어지는 노트는 통째로 숨는다. 숨긴 노트는 텍스트·SMF로 내보내지 않는다. 레인 보간(CTL-7)은 S6-T3. 후속: keyscore-text `CLIP_KEYS`에 `hidden_*`가 없어 텍스트 내보내기가 숨긴 노트를 「모르는 키」 손실로 보고하고, keyscore-midi `smf/report.rs`가 트림으로 숨긴 노트를 손실로 세지 않는다.
- S4-T2b: 박자표가 바뀌는 곳에서 「같은 양」 밀기는 기준 클립 밖의 대상이 마디선에 맞지 않을 수 있다. 여러 트랙 붙여넣기에서 한 트랙의 클립 때문에 모든 항목이 뒤로 간다. 놓기가 트랙마다 기준 자리 뒤 클립 전부를 밀어 빈 자리의 클립도 함께 밀린다. 한 트랙에서 하나만 고른 합치기 대상은 합치지 않는다. 후속(결정 요청 거리): 짧은 마디(SMF 가져오기에서만 생김)와 다음 마디를 함께 복제하면 사본이 마디선 밖에 놓인다(`review_s4_t2b_r2.rs`의 `obs_` 시험이 지금 동작을 고정).
- S4-T2c: `.`(`edit::RepeatLast`) 클립 키 반복은 T2d 뒤에도 기본 프리셋 클립 키에는 없다. vim `p`·`P`는 배치 뷰에서 같은 붙여넣기. `Shift+이동`이 움직일 경계가 없으면(마지막 클립 끝 뒤) 커서도 선택도 그대로. 클립 클립보드는 앱 전역이었고 T5b가 시스템 클립보드로 넓혔다. 실제 창의 키 감각은 사람이 볼 항목.
- S4-T2d: 기본 프리셋 클립 키(`Alt` 조합·트림·복제·`x`)의 `.` 반복과 `D` `Y` `C` `X`의 클립판 없음. 피아노롤에서 기억한 `LastEdit::Action`은 배치 뷰의 `.`이 되풀이하지 않는다. `W` `B` `f` `F` `E`는 배치 뷰에서도 노트 기준 모션(숨은 피아노롤 커서의 노트). `K`(노트 정보)는 배치 뷰에서 뜻이 없다. 후속: 문서를 바꾸지 않는 메뉴 동작 뒤 오퍼레이터 대기가 남는 길(피아노롤 전체, 배치 뷰의 클립 처리기가 아닌 동작), 피아노롤 Step 중 메뉴 `.`이 노트 오퍼레이터를 돌림, 리뷰 3 제안 1(고정된 비주얼에서 기준 트랙이 undo로 사라지면 VISUAL이 남음).
- S4-T3: 마지막 편집 음높이는 저장하지 않아 다시 열면 모든 트랙이 C4부터. 트랙 복제는 만들지 않았다. 여러 노트 바꾸기의 「마지막」은 편집 목록 순서(여러 클립 복제는 `ClipId` 순).
- S4-T4a: 러버밴드 자동 스크롤 없음. 더블클릭 빈 곳의 새 클립은 노트가 없고 이름·색은 기본값. (드래그 이동·끝 조절·`Alt` 복제는 T4b에서 처리됨.)
- S4-T4b: 끄는 동안 뷰 가장자리 자동 스크롤 없음. Δ가 0인 `Alt` 복제는 아무 일도 하지 않는다(결정 5절 9). 여러 트랙 대상을 함께 끌 때의 기준 자리 규칙은 사람 확인 항목.
- S4-T5a: 세그먼트 버튼에는 키보드 포커스가 가지 않는다. Normal 밖(Step 등)에서 버튼을 누르면 메뉴와 같이 모드 FSM이 무시한다. 후속(범위 밖): 비활성 창의 패널 버튼(세그먼트·`track-add` 등)을 누르면 치던 입력값이 화면에 남는다(`fields.rs`의 `Blur`). 하네스로만 관찰, 실제 앱 재현 시 Task.
- S4-T5b: 피아노롤은 클립 복사 내용을 노트로 붙이지 않는다(승인된 4절 9). 클립 이름·색, 숨긴 노트, 노트 없는 클립·트랙은 다른 앱(다른 KeyScore 프로세스)으로 가지 않는다(거치면 그 아래 트랙의 클립이 한 행 위로 붙음). 다른 앱 SMF의 클립 나눔은 SMF 가져오기(IO-2)가 정한 대로라 트랙마다 클립 하나가 아닐 수 있다. 다른 앱 내용은 그 틱 0을 커서에 맞추므로 마디 9에서 시작하는 SMF는 커서 뒤 8마디에 놓인다.

### 공통

- MIDI 시험 바이너리가 전체 실행에서 `MIDIClientCreate` `-304`로 실패하는 문제(HANDOFF 후속, 2026-12-11 발견): 사람 Mac macOS 27에서 실행마다 다른 바이너리 10–24개가 실패하고 따로 돌리면 통과한다. 부하 아래 시간 시험 둘(`review_s1_t6_r4`, `review_s3_t8_r3`)도 가끔 실패한다. MIDI 시험을 직렬로 돌리거나 재시도하는 Task는 아직 열지 않았다. 이번 출구 전체 시험에서도 22개가 이렇게 실패했고 모두 따로 통과했다.
- 벤치 `ksq/read_100k_notes`는 전체 벤치 실행에서 10% 안팎으로 흔들린다(S3 출구와 같음). 기준값은 기계별이라 S4-T1 마무리에서 사람 Mac으로 다시 잡았다.
- 원격 CI: 어긋난 항목이 있다. HANDOFF 「남은 작업」에 PR 4의 실행 29가 두 번 15분 만에 취소됐고 macOS 러너 Actions 사용 한도로 추정한다고 적혀 있다. 사람이 Settings → Billing → Actions를 본다.
- 디스크: `target/debug`가 140 GiB까지 커서 2026-12-16에 디스크가 가득 찼다(S4-T4b 보고서에도 작업 중 가득 참). 별도 `CARGO_TARGET_DIR`를 쓰지 않고 `target/alt`·`target/review` 캐시만 지운다(HANDOFF).

## 서명

S5를 시작해도 좋다면 위 수동 항목을 확인하고 아래에 이름과 날짜를 적는다.

- 확인자:
- 날짜:
