use std::{
    cmp, error, fmt,
    future::Future,
    iter::{IntoIterator, Iterator},
    pin::Pin,
    task::{Context, Poll},
};

use pin_project::pin_project;
use tokio::time::{Duration, Instant, Sleep, sleep_until};

use crate::{Action, RetryError};

#[pin_project(project = RetryStateProj)]
pub(super) enum RetryState<A>
where
    A: Action,
{
    Running(#[pin] A::Future),
    Sleeping(#[pin] Sleep),
}

impl<A: Action> RetryState<A> {
    pub(super) fn poll(self: Pin<&mut Self>, ctx: &mut Context) -> RetryFuturePoll<A> {
        match self.project() {
            RetryStateProj::Running(future) => RetryFuturePoll::Running(future.poll(ctx)),
            RetryStateProj::Sleeping(future) => RetryFuturePoll::Sleeping(future.poll(ctx)),
        }
    }
}

pub(super) enum RetryFuturePoll<A>
where
    A: Action,
{
    Running(Poll<Result<A::Item, RetryError<A::Error>>>),
    Sleeping(Poll<()>),
}
