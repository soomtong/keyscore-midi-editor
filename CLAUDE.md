# CLAUDE.md

이 저장소는 KeyScore(키보드 중심 MIDI 시퀀서, Rust + GPUI, macOS)의 제품 저장소다. 구현 작업 계획은 `plan/`에 있다(`plan/00-conventions.md`의 저장소 구조).

요구사항 원문(「키보드 중심 MIDI 시퀀서 요구사항 문서」, REQ)은 `docs/REQ.md`에 있다. 필요한 절만 골라 읽는다(`rg -n '^#' docs/REQ.md`로 목차 확인). REQ는 사람이 고치며, 에이전트는 수정하지 않는다.

## 읽는 순서

1. `plan/README.md` — 파일 구성과 진행 규칙 요약
2. `plan/00-conventions.md` — 저장소 구조, 툴체인, 코딩·테스트·커밋 규칙. 모든 Task의 전제
3. `plan/01-protocol.md` — 계획 → 구현 → 자동 게이트 → 보고 → 적대적 리뷰 → 수정 → 병합 루프
4. `plan/02-spikes.md` — S0 전에 끝내는 기술 검증 SP-1~SP-6
5. `plan/stages/10-S0` ~ `plan/stages/18-S8` — 번호 순서대로. 단계 안의 Task도 번호 순서대로
6. `plan/templates/` — Task 계획·보고·적대적 리뷰 양식

## 반드시 지킬 것

- 단계는 순서대로. 출구 게이트 통과와 `docs/reports/stage-<n>-exit.md` 사람 서명 없이 다음 단계를 시작하지 않는다.
- 스파이크 결과(`docs/spikes/<이름>.md`)가 계획의 가정과 다르면 해당 단계 파일의 「결정 분기」를 따른다.
- Task 하나 = 브랜치 하나 = PR 하나. 브랜치 이름 `s<단계>/t<번호>-<slug>`.
- REQ와 어긋나거나 REQ에 없는 결정이 필요하면 임의로 정하지 않는다. `docs/decisions/<날짜>-<주제>.md`에 결정 요청을 쓰고 그 Task를 보류한 뒤, 의존하지 않는 다음 Task로 간다.
- 구현자는 자기 코드를 리뷰하지 않는다. 적대적 리뷰는 별도 세션(또는 명시적 역할 전환)에서 「깨뜨리기」를 목표로 수행한다. 판정은 「병합 가능」「수정 후 재리뷰」「범위 재정의」 셋뿐.
- 테스트를 먼저 쓰고 실패를 확인한 뒤 구현한다. 기존 테스트를 지우거나 `#[ignore]`하지 않는다.
- Task 범위 밖 코드를 건드리지 않는다. squash 병합 금지.
- 모든 산출물(계획, 보고서, 리뷰, 결정 요청)은 저장소에 커밋한다.

## 자동 게이트 (모든 Task 공통)

~~~
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
~~~

단계 파일이 지정한 추가 게이트(criterion 벤치 10% 회귀, MIDI 루프백 지연, insta 스냅샷 등)도 통과해야 한다.

## 핵심 코딩 규칙 (상세는 `00-conventions.md`)

- crate 의존 방향: `app → ai → text → core`, `app → midi → core`. `core`는 GPUI·CoreMIDI·네트워크에 의존하지 않는다.
- `core`, `text`, `ai`는 `#![deny(unsafe_code)]`. `midi`, `app`의 unsafe는 함수 단위 `#[allow]`와 이유 주석.
- `clippy::pedantic` 경고 0. 에러는 `thiserror`, `anyhow`는 바이너리에서만.
- 실시간 스케줄러 스레드에서 할당·락·로그 금지(`assert_no_alloc`).
- 모델 불변식(같은 트랙 클립 겹침 없음, 노트는 클립 안, 채널 1–16)은 `core` 타입이 보장한다. `pub` 필드 금지.
- PPQ 960 고정. 틱↔시각 변환은 정수·유리수 산술.
- 의존성은 허용적 라이선스(BSD·MIT·Apache-2.0·Zlib·ISC·Unicode-3.0·bzip2-1.0.6·MPL-2.0)만. crate별 예외는 `xxhash-rust`(BSL-1.0) 하나(`deny.toml`). GPUI는 공식 저장소(https://github.com/zed-industries/gpui)의 판을 gpui-kit이 고정한 대로만 쓴다(`gpui` 직접 의존 금지). API 문서는 https://gpui.rs/docs/ .
- 테스트 이름은 `동작_조건_기대결과`. `core` 불변식과 `text` 왕복은 `proptest` 필수.

## 문서 작성

- 한국어로 쓴다. 식별자·명령·파일명은 영어.
- 문서·주석에 `**` 강조를 쓰지 않는다.
- 주석은 「왜」를 적는다.
- REQ의 의미를 바꾸는 변경은 코드보다 `docs/decisions/`에 먼저 적는다. REQ 자체는 사람이 고친다.

## 커밋 메시지

이 저장소의 규칙(`00-conventions.md`)을 따른다. 전역 커밋 규칙(접두사 없음 등)은 적용하지 않는다.

- 첫 줄 `<crate>: <무엇을>`. 계획 문서(`plan/`)·REQ 사본 변경은 `plan: <무엇을>`.
- 본문에 관련 REQ ID.

## 커밋·병합 권한

커밋, 브랜치 생성, `main` 병합은 에이전트가 스스로 판단해 수행한다. remote가 없는 동안 「PR」은 로컬 Task 브랜치이고, 병합은 `git merge --no-ff`로 한다. 사람의 승인을 기다리지 않는다. 다만 Task PR의 병합 조건(자동 게이트 통과, 적대적 리뷰 「병합 가능」 판정, 지적 사항 해결)은 그대로 지킨다.

## 서브 에이전트와 경량 모델

경량 모델(Haiku 5.5, Sonnet 5.5 등)로 충분한 작업은 서브 에이전트에 적극 위임한다. 비용과 시간을 줄이고 주 세션의 컨텍스트를 아끼기 위해서다.

- 위임하기 좋은 작업: 파일·심볼 탐색, 문서 요약, 자동 게이트 실행과 실패 로그 정리, 반복적·기계적 수정(이름 변경, 포맷, 보일러플레이트), 보고서 초안 양식 채우기.
- 주 세션(상위 모델)이 맡는 작업: Task 계획 수립, 설계·불변식 판단, 실시간 경로·unsafe 코드, 결정 요청 작성, 위임 결과의 최종 검토.
- 서로 독립인 위임은 한 번에 병렬로 띄운다.
- 적대적 리뷰를 서브 에이전트로 수행할 때는 구현 컨텍스트를 물려받지 않는 새 에이전트를 쓴다(구현자 자기 리뷰 금지 규칙).
