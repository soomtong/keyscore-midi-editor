//! 통합 시험 공용 도우미.
//!
//! GPUI 0.3은 창을 비동기로 연다(`App::open_window`가 `Task`). 시험은 요청을 내고 실행기를 멈출 때까지 돌린 뒤
//! 결과를 받는다. 창 열기의 의미는 앱 코드 그대로이고, 기다리는 방법만 시험 쪽에 있다.

use futures::FutureExt as _;
use gpui_kit::{App, Task, TestAppContext};

/// 창 열기 요청을 끝까지 돌려 결과를 받는다.
pub trait OpenNow {
    /// `request`가 낸 작업을 실행기가 멈출 때까지 돌리고 그 결과를 돌려준다.
    ///
    /// # Panics
    ///
    /// 실행기가 멈췄는데 작업이 끝나지 않았으면(다른 작업을 기다린다) 멈춘다.
    fn open_now<T: 'static, E: 'static>(
        &mut self,
        request: impl FnOnce(&mut App) -> Task<Result<T, E>>,
    ) -> Result<T, E>;
}

impl OpenNow for TestAppContext {
    fn open_now<T: 'static, E: 'static>(
        &mut self,
        request: impl FnOnce(&mut App) -> Task<Result<T, E>>,
    ) -> Result<T, E> {
        let task = self.update(request);
        self.run_until_parked();
        task.now_or_never()
            .expect("창 열기 작업이 실행기가 멈출 때까지 끝나지 않았다")
    }
}
