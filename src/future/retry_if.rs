use std::{
    cmp, error, fmt,
    future::Future,
    iter::{IntoIterator, Iterator},
    pin::Pin,
    task::{Context, Poll},
};

use pin_project::pin_project;
use tokio::time::{Duration, Instant, Sleep, sleep_until};

use super::{
    Action, Condition, Notify,
    internals::{RetryFuturePoll, RetryState},
};
use crate::RetryError;

/// Future that drives multiple attempts at an action via a retry strategy. Retries are only attempted if
/// the `Error` returned by the future satisfies a given condition.
#[pin_project]
pub struct RetryIf<I, A, C, N>
where
    I: Iterator<Item = Duration>,
    A: Action,
    C: Condition<A::Error>,
    N: Notify<A::Error>,
{
    strategy: I,
    #[pin]
    state: RetryState<A>,
    action: A,
    condition: C,
    duration: Duration,
    notify: N,
}

impl<I, A, C, N> RetryIf<I, A, C, N>
where
    I: Iterator<Item = Duration>,
    A: Action,
    C: Condition<A::Error>,
    N: Notify<A::Error>,
{
    pub fn spawn<T: IntoIterator<IntoIter = I, Item = Duration>>(
        strategy: T,
        mut action: A,
        condition: C,
        notify: N,
    ) -> RetryIf<I, A, C, N> {
        RetryIf {
            strategy: strategy.into_iter(),
            state: RetryState::Running(action.run()),
            action,
            condition,
            duration: Duration::from_millis(0),
            notify,
        }
    }

    fn attempt(mut self: Pin<&mut Self>, ctx: &mut Context) -> Poll<Result<A::Item, A::Error>> {
        let future = {
            let mut this = self.as_mut().project();
            this.action.run()
        };
        self.as_mut()
            .project()
            .state
            .set(RetryState::Running(future));
        self.poll(ctx)
    }

    fn retry(
        mut self: Pin<&mut Self>,
        err: A::Error,
        ctx: &mut Context,
    ) -> Result<Poll<Result<A::Item, A::Error>>, A::Error> {
        match self.as_mut().project().strategy.next() {
            None => {
                #[cfg(feature = "tracing")]
                tracing::warn!("ending retry: strategy reached its limit");
                Err(err)
            }
            Some(duration) => {
                *self.as_mut().project().duration += duration;
                let deadline = Instant::now() + duration;
                let future = sleep_until(deadline);
                self.as_mut()
                    .project()
                    .state
                    .set(RetryState::Sleeping(future));
                Ok(self.poll(ctx))
            }
        }
    }
}

impl<I, A, C, N> Future for RetryIf<I, A, C, N>
where
    I: Iterator<Item = Duration>,
    A: Action,
    C: Condition<A::Error>,
    N: Notify<A::Error>,
{
    type Output = Result<A::Item, A::Error>;

    fn poll(mut self: Pin<&mut Self>, ctx: &mut Context) -> Poll<Self::Output> {
        match self.as_mut().project().state.poll(ctx) {
            RetryFuturePoll::Running(poll_result) => match poll_result {
                Poll::Ready(Ok(ok)) => Poll::Ready(Ok(ok)),
                Poll::Pending => Poll::Pending,
                Poll::Ready(Err(error)) => match error {
                    RetryError::Permanent(err) => Poll::Ready(Err(err)),
                    RetryError::Transient { err, retry_after } => {
                        if self.as_mut().project().condition.should_retry(&err) {
                            let duration = retry_after
                                .unwrap_or_else(|| self.as_ref().project_ref().duration.clone());
                            self.as_mut().project().notify.notify(&err, duration);
                            *self.as_mut().project().duration = duration;
                            match self.retry(err, ctx) {
                                Ok(poll) => poll,
                                Err(err) => Poll::Ready(Err(err)),
                            }
                        } else {
                            Poll::Ready(Err(err))
                        }
                    }
                },
            },
            RetryFuturePoll::Sleeping(poll_result) => match poll_result {
                Poll::Pending => Poll::Pending,
                Poll::Ready(_) => self.attempt(ctx),
            },
        }
    }
}
