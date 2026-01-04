use std::{future::Future, time::Duration};

use crate::error::RetryError;

/// Predicate which determines when an attempt should retry.
///
/// Prototypically a simple function, but can be made to include circuit breaker logic.
pub trait Condition<E> {
    fn should_retry(&mut self, error: &E) -> bool;
}

impl<E, F: FnMut(&E) -> bool> Condition<E> for F {
    fn should_retry(&mut self, error: &E) -> bool {
        self(error)
    }
}

/// An action is a producer of futures, each of which represents an (re)try attempt.
///
/// Prototypically just a closure, but can be made to include arbitrary configurations.
pub trait Action {
    /// The future that this action produces.
    type Future: Future<Output = Result<Self::Item, RetryError<Self::Error>>>;
    /// The item that the future may resolve with.
    type Item;
    /// The error that the future may resolve with.
    type Error;

    /// Run the action to produce the attempt future.
    fn run(&mut self) -> Self::Future;
}

impl<R, E, T: Future<Output = Result<R, RetryError<E>>>, F: FnMut() -> T> Action for F {
    type Item = R;
    type Error = E;
    type Future = T;

    fn run(&mut self) -> Self::Future {
        self()
    }
}

/// Notification handler which receives each error a long with the wait
/// duration associated.
///
/// Prototypically a vector that collects the errors, but also implemented for closures.
pub trait Notify<E> {
    /// Notify this handler that an attempt failed.
    fn notify(&mut self, err: &E, duration: Duration);
}

impl<E, F> Notify<E> for F
where
    F: FnMut(&E, Duration),
{
    fn notify(&mut self, err: &E, duration: Duration) {
        self(err, duration)
    }
}

impl<E: Clone> Notify<E> for Vec<(E, Duration)> {
    fn notify(&mut self, err: &E, duration: Duration) {
        self.push((err.clone(), duration))
    }
}

impl<E: Clone> Notify<E> for Vec<E> {
    fn notify(&mut self, err: &E, _duration: Duration) {
        self.push(err.clone())
    }
}
