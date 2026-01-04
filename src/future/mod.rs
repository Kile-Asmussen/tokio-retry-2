mod internals;
pub(crate) mod retry;
pub(crate) mod retry_if;

use std::{
    cmp, error, fmt,
    future::Future,
    iter::{IntoIterator, Iterator},
    pin::Pin,
    task::{Context, Poll},
};

use internals::{RetryFuturePoll, RetryState};
use pin_project::pin_project;
use tokio::time::{Duration, Instant, Sleep, sleep_until};

use super::{Action, Condition};
use crate::{Notify, error::RetryError};
