# Task 계획: 정비 gpui-kit 1.0(공식 GPUI 0.3)으로 올리기

- 브랜치: `maint/gpui-kit-1.0`
- 관련 REQ: 1절, 8.4, 9.1, 9.4, 12절(SP-1·SP-2), P1(KM-1 GPUI 키맵 형식)
- 결정: `docs/decisions/2026-12-15-gpui-official-0.3.md`(이전 방향 결정됨, BSL-1.0·Ely 결정 대기)
- 선행 Task: S4-T3(병합됨). S4-T4 전에 끝낸다. 늦을수록 고칠 창 열기 호출이 늘어난다
- 관련 스파이크: `docs/spikes/sp1-key-timestamp.md`, `docs/spikes/sp2-element-instancing.md`

## 끝의 정의 (내 말로)

- `gpui-kit = "=1.0.0"`이고 빌드되는 GPUI는 공식 `gpui` 0.3.0과 `gpui_platform` 0.3.0뿐이다(`gpui-pre`, `gpui-fast`가 `cargo tree -p keyscore-app`에 없다. 단 Zed 스냅샷의 proc-macro `gpui-pre-macros` 0.3.16은 gpui-kit 1.0이 아직 쓴다, 리뷰 1 지적 4).
- 기존 테스트 전부가 지우거나 `#[ignore]` 없이 통과한다. 자동 게이트 넷과 S3의 추가 게이트(criterion 10% 회귀, release 프레임 예산 시험)가 통과한다.
- 창 열기가 비동기(`Task`)가 된 뒤에도 기존 동작이 같다: 같은 파일은 두 창으로 열리지 않고, 자동 저장 복구는 한 저장본을 한 번만 열고, 가져오기·새 창·시작 시 첫 창 → 복구 시트 순서가 지켜진다.
- `deny.toml`에서 사라진 권고 5건의 무시를 지우고, BSL-1.0은 결정에 따라 처리한다. `NOTICE`의 GPUI 판을 고친다.
- `plan/00-conventions.md` 툴체인 절과 `CLAUDE.md`의 GPUI 문구를 공식 저장소·문서 기준으로 고친다. REQ 문구는 결정 문서의 제안표대로 사람이 고친다.

## 이미 한 기계적 수정(이 브랜치 첫 커밋)

| 바뀐 API(0.3) | 조치 |
| --- | --- |
| `Element`면 `IntoElement` 자동 구현 | 피아노롤·배치 Element의 수동 `impl IntoElement` 삭제 |
| `Window::paint_layer(bounds, f)` → `paint_layer(f)` | bounds 인수 삭제. 마스크는 감싼 `with_content_mask`가 이미 건다 |
| `ScrollWheelEvent` → `ScrollEvent` | 이름 교체(옛 이름은 deprecated 별칭) |
| `Keystroke::parse(&'static str)` | 동적 문자열은 `parse_with_os(s, KEY_TEXT_OS)` |
| `Keystroke::unparse(os)`, `KeyContext::new_with_defaults(os)` | `keymap::KEY_TEXT_OS = OperatingSystem::Mac` 고정. 앱은 macOS 전용이고 GPUI macOS 메뉴 코드도 같은 값을 쓴다 |
| `KeyBinding::load(…, keyboard_mapper)` → `(…, cx: &App)` | `cx` 전달 |

## 공개 인터페이스 초안(창 열기 비동기화)

~~~rust
// lib.rs
pub fn open_project_window(project: Project, cx: &mut App)
    -> Task<Result<(AnyWindowHandle, Entity<ProjectWindow>), OpenError>>;
pub fn open_project_window_with_history_limit(project: Project, limit_bytes: usize, cx: &mut App)
    -> Task<Result<(AnyWindowHandle, Entity<ProjectWindow>), OpenError>>;
// 문서 생성 오류(`ProjectDocument::with_limit`)는 창을 요청하기 전에 동기로 검사해 `Task::ready(Err)`.
pub type OpenWindowTask = Task<Result<(AnyWindowHandle, Entity<ProjectWindow>), OpenError>>;

// settings_window.rs(구현 중 추가: 열고 나서 그 창에 할 일이 있는 곳)
pub fn open_then(cx: &mut App, section: Option<SettingsSection>,
    then: impl FnOnce(AnyWindowHandle, Entity<SettingsWindow>, &mut App) + 'static);

// files.rs(crate 안): 경로 예약. 파일 열기와 자동 저장 복구가 함께 쓴다.
pub(crate) fn reserve(path: PathBuf, cx: &mut App) -> Reservation;
pub(crate) fn is_opening(path: &Path, cx: &App) -> bool;

// files.rs
pub fn open_path(path: &Path, cx: &mut App)
    -> Task<Result<(AnyWindowHandle, Entity<ProjectWindow>), FileError>>;
~~~

흐름별 설계

- 같은 파일 두 창 막기: 경로로 여는 중인 요청을 전역 `PendingOpens`(정규화 경로 → 끝남 신호 `Shared<oneshot::Receiver<()>>`)에 둔다. `window_with_path`·`is_open_anywhere`는 열린 창과 여는 중인 요청을 함께 본다. 여는 중인 경로를 다시 열면 앞 요청이 끝나기를 기다렸다가 다시 열어 같은 창을 받는다. 창이 열리거나 실패하면 항목을 지운다.
- 자동 저장 복구(`autosave::recover`): 저장본 잠금(`claim`)은 지금처럼 창 요청 전에 동기로 잡는다. 창이 열린 뒤 할 일(`mark_recovered`, 키 이전, 첫 자동 저장, 포트 매핑 시트)은 Task 완료 뒤로 옮긴다. 창 열기가 실패하면 잡은 잠금을 놓는다(지금은 잠금을 잡은 뒤 실패하면 `continue`로 잠금이 함께 버려진다. 동작을 바꾸지 않도록 이 경로를 시험으로 먼저 고정한다).
- 시작(`run`): 첫 창 Task가 끝난 뒤 `offer_recovery`를 부른다. 복구 시트가 그 창을 호스트로 찾는 순서를 지킨다.
- 가져오기: 이미 async 문맥이므로 Task를 기다린다.
- `New` Action·파일 열기 실패 시 호스트 창·설정 창: Task를 `detach_and_log_err` 또는 완료 뒤 후속 처리.

시험 쪽

- `cx.update(|cx| open_project_window(p, cx)).unwrap()` 꼴이 약 395곳이다. 시험 공용 도우미(`tests/support/mod.rs`의 `open_now(cx, |cx| …)` — 요청 후 `cx.executor().block_test`로 끝까지 돌린다)로 바꾼다. 치환은 기계적이라 서브 에이전트에 맡기고 결과는 주 세션이 검토한다.
- 컴파일 오류 7개(`review_s2_t6a_r4`, `review_s2_t6b_r3`, `review_s3_t6a_r3`)는 위 API 변경과 같은 방식으로 고친다. 시험의 단언은 바꾸지 않는다.

## 테스트 목록

| # | 테스트 이름 | 종류 | 검사하는 것 |
| --- | --- | --- | --- |
| 1 | `open_path_같은_경로를_연속으로_열면_창이_하나다` | UI | 첫 요청이 끝나기 전 두 번째 요청이 같은 창을 받는다 |
| 2 | `open_path_여는_중인_경로는_열린_것으로_본다` | UI | `is_open_anywhere`가 여는 중인 경로를 참으로 본다 |
| 3 | `recover_창_열기가_끝난_뒤_복구_표시와_첫_자동저장을_한다` | UI | 복구 창의 문서 상태·자동 저장 키가 기존과 같다 |
| 4 | `recover_창을_열지_못하면_잡은_저장본을_다른_실행이_가져갈_수_있다` | 통합 | 실패 경로의 잠금 처리(기존 동작 고정) |
| 5 | `run_첫_창이_열린_뒤_복구_시트가_그_창에_뜬다` | UI | 시작 순서 |
| 6 | 기존 `keymap_*`·`settings_keymap` | 단위/UI | `KEY_TEXT_OS` 고정 뒤에도 키 표기·정규화가 같다 |
| 7 | 기존 `frame_with_10k_notes_fits_60fps_budget_in_release` + criterion `pianoroll`·`arrangement` | 벤치 | `paint_layer` 의미 변경 뒤 SP-2 예산 유지, 기준값 대비 10% 이내 |

## 불변식

- 모델 불변식은 `core`가 지키며 이 Task는 `core`·`text`·`midi`·`ai`를 건드리지 않는다.
- 같은 파일 두 창 금지, 저장본 한 번만 복구(다른 실행과의 잠금)는 창 열기가 비동기가 돼도 그대로다.
- 실시간 스케줄러 경로는 GPUI와 무관해 바뀌지 않는다.

## 범위 밖

- import 경로를 `gpui::`로 바꾸는 일(결정상 `gpui_kit::` 유지).
- `gpui-fast` 기능 켜기, Linux·Windows 백엔드.
- SP-1(키 타임스탬프) 재실행. 앱 코드에 아직 쓰이지 않으며 S5 착수 전에 공식 GPUI 0.3으로 다시 확인한다(S5 선행 조건에 적는다). 0.3에서 키 디스패치가 `NSApp.currentEvent`와 같은 호출 안에서 일어나는지가 확인 대상이다.
- REQ 본문 수정(사람이 결정 문서의 제안표대로 고친다).

## 리스크·결정 요청

- `docs/decisions/2026-12-15-gpui-official-0.3.md` 남은 결정 1(BSL-1.0)이 정해지기 전에는 `cargo deny check`가 실패하므로 병합하지 않는다. 구현과 리뷰는 진행한다.
- gpui-kit 1.0.0은 2026-12-14에 나온 판이다. 시험이 드러낸 gpui-kit·GPUI 결함은 우회하고 보고서에 적는다.
- 창 열기 비동기화는 동작 의미를 바꾸는 유일한 부분이라 적대적 리뷰의 중심 대상이다.
