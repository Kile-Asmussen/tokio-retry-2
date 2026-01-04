use std::{
    cmp, error, fmt,
    future::Future,
    iter::{IntoIterator, Iterator},
    pin::Pin,
    task::{Context, Poll},
};

use pin_project::pin_project;
use tokio::time::{Duration, Instant, Sleep, sleep_until};

use super::Action;
use crate::{Notify, error::RetryError, future::retry_if::RetryIf};

/// Future that drives multiple attempts at an action via a retry strategy.
#[pin_project]
pub struct Retry<I, A, N = fn(&<A as Action>::Error, Duration)>
where
    I: Iterator<Item = Duration>,
    A: Action,
    N: Notify<<A as Action>::Error>,
{
    #[pin]
    retry_if: RetryIf<I, A, fn(&A::Error) -> bool, N>,
}

impl<I, A> Retry<I, A>
where
    I: Iterator<Item = Duration>,
    A: Action,
{
    pub fn spawn<T: IntoIterator<IntoIter = I, Item = Duration>>(
        strategy: T,
        action: A,
    ) -> Retry<I, A> {
        Retry {
            retry_if: RetryIf::spawn(
                strategy,
                action,
                (|_| true) as fn(&A::Error) -> bool,
                (|_, _| {}) as fn(&A::Error, std::time::Duration),
            ),
        }
    }

    pub fn spawn_notify<T: IntoIterator<IntoIter = I, Item = Duration>, N: Notify<A::Error>>(
        strategy: T,
        action: A,
        notify: N,
    ) -> Retry<I, A, N> {
        Retry {
            retry_if: RetryIf::spawn(
                strategy,
                action,
                (|_| true) as fn(&A::Error) -> bool,
                notify,
            ),
        }
    }
}

impl<I, A> Future for Retry<I, A>
where
    I: Iterator<Item = Duration>,
    A: Action,
{
    type Output = Result<A::Item, A::Error>;

    fn poll(self: Pin<&mut Self>, ctx: &mut Context) -> Poll<Self::Output> {
        let this = self.project();
        this.retry_if.poll(ctx)
    }
}
