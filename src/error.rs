use std::{error, fmt, time::Duration};

const TRANSIENT_ERROR: &str = "transient error";
const PERMANENT_ERROR: &str = "permanent error";

/// `Error` is the error value in an actions's retry result.
///
/// Based on the two possible values, the operation
/// may be retried.
pub enum RetryError<E> {
    /// `Permanent` means that it's impossible to execute the operation
    /// successfully. This error is an early return from the retry operation.
    Permanent(E),

    /// `Transient` means that the error is temporary. If the `retry_after` is `None`
    /// the operation should be retried according to the defined strategy policy, else after
    /// the specified duration. Useful for handling rate limits like a HTTP 429 response.
    Transient {
        err: E,
        retry_after: Option<Duration>,
    },
}

impl<E> RetryError<E> {
    // Creates an permanent error.
    pub fn permanent(err: E) -> Self {
        RetryError::Permanent(err)
    }

    // Creates a Result::Err container with an permanent error.
    pub fn to_permanent<T>(err: E) -> Result<T, Self> {
        Err(RetryError::Permanent(err))
    }

    // Creates an transient error which is retried according to the defined strategy
    // policy.
    pub fn transient(err: E) -> Self {
        RetryError::Transient {
            err,
            retry_after: None,
        }
    }

    // Creates a Result::Err container with an transient error which
    // is retried according to the defined strategy policy.
    pub fn to_transient<T>(err: E) -> Result<T, Self> {
        Err(RetryError::Transient {
            err,
            retry_after: None,
        })
    }

    /// Creates a Result::Err container with a transient error which
    /// is retried after the specified duration.
    /// Useful for handling rate limits like a HTTP 429 response.
    pub fn to_retry_after<T>(err: E, duration: Duration) -> Result<T, Self> {
        Err(RetryError::Transient {
            err,
            retry_after: Some(duration),
        })
    }

    /// Creates a transient error which is retried after the specified duration.
    /// Useful for handling rate limits like a HTTP 429 response.
    pub fn retry_after(err: E, duration: Duration) -> Self {
        RetryError::Transient {
            err,
            retry_after: Some(duration),
        }
    }
}

impl<E> fmt::Display for RetryError<E>
where
    E: fmt::Display,
{
    fn fmt(&self, f: &mut fmt::Formatter) -> Result<(), fmt::Error> {
        match *self {
            RetryError::Permanent(ref err)
            | RetryError::Transient {
                ref err,
                retry_after: _,
            } => err.fmt(f),
        }
    }
}

impl<E> fmt::Debug for RetryError<E>
where
    E: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter) -> Result<(), fmt::Error> {
        let (name, err) = match *self {
            RetryError::Permanent(ref err) => ("Permanent", err as &dyn fmt::Debug),
            RetryError::Transient {
                ref err,
                retry_after: _,
            } => ("Transient", err as &dyn fmt::Debug),
        };
        f.debug_tuple(name).field(err).finish()
    }
}

impl<E> error::Error for RetryError<E>
where
    E: error::Error,
{
    fn description(&self) -> &str {
        match *self {
            RetryError::Permanent(_) => PERMANENT_ERROR,
            RetryError::Transient { .. } => TRANSIENT_ERROR,
        }
    }

    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match *self {
            RetryError::Permanent(ref err)
            | RetryError::Transient {
                ref err,
                retry_after: _,
            } => err.source(),
        }
    }

    fn cause(&self) -> Option<&dyn error::Error> {
        self.source()
    }
}

/// By default all errors are transient. Permanent errors can
/// be constructed explicitly. This implementation is for making
/// the question mark operator (?) and the `try!` macro to work.
impl<E> From<E> for RetryError<E> {
    fn from(err: E) -> RetryError<E> {
        RetryError::Transient {
            err,
            retry_after: None,
        }
    }
}

impl<E> PartialEq for RetryError<E>
where
    E: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (RetryError::Permanent(self_err), RetryError::Permanent(other_err)) => {
                self_err == other_err
            }
            (
                RetryError::Transient {
                    err: self_err,
                    retry_after: self_retry_after,
                },
                RetryError::Transient {
                    err: other_err,
                    retry_after: other_retry_after,
                },
            ) => self_err == other_err && self_retry_after == other_retry_after,
            _ => false,
        }
    }
}

#[cfg(feature = "implicit_results")]
#[derive(Debug, PartialEq)]
pub enum RetryResult<T, E> {
    Ok(T),
    Err(RetryError<E>),
}

#[cfg(feature = "implicit_results")]
impl<T, E> From<Result<T, RetryError<E>>> for RetryResult<T, E> {
    fn from(r: Result<T, RetryError<E>>) -> RetryResult<T, E> {
        match r {
            Ok(t) => Self::Ok(t),
            Err(e) => Self::Err(e),
        }
    }
}

#[cfg(feature = "implicit_results")]
impl<T, E> From<Result<T, E>> for RetryResult<T, E> {
    fn from(r: Result<T, E>) -> RetryResult<T, E> {
        r.map_transient_err().into()
    }
}

#[cfg(feature = "implicit_results")]
impl<T, E> From<RetryResult<T, E>> for Result<T, RetryError<E>> {
    fn from(value: RetryResult<T, E>) -> Self {
        match value {
            RetryResult::Ok(t) => Ok(t),
            RetryResult::Err(error) => Err(error),
        }
    }
}

#[cfg(feature = "implicit_results")]
impl<T: PartialEq, E: PartialEq> PartialEq<RetryResult<T, E>> for Result<T, RetryError<E>> {
    fn eq(&self, other: &RetryResult<T, E>) -> bool {
        match (self, other) {
            (Ok(self_t), RetryResult::Ok(other_t)) => self_t == other_t,
            (Err(self_err), RetryResult::Err(other_err)) => self_err == other_err,
            _ => false,
        }
    }
}

#[cfg(feature = "implicit_results")]
impl<T> From<Option<T>> for RetryResult<T, String> {
    fn from(r: Option<T>) -> RetryResult<T, String> {
        match r {
            Some(t) => Self::Ok(t),
            None => Self::Err(RetryError::Transient {
                err: String::from(TRANSIENT_ERROR),
                retry_after: None,
            }),
        }
    }
}

pub trait MapErr<T, E> {
    fn map_transient_err(self) -> Result<T, RetryError<E>>;
    fn map_permanent_err(self) -> Result<T, RetryError<E>>;
}

impl<T, E> MapErr<T, E> for Result<T, E> {
    #[inline]
    fn map_transient_err(self) -> Result<T, RetryError<E>> {
        match self {
            Ok(t) => Ok(t),
            Err(e) => Err(RetryError::transient(e)),
        }
    }

    #[inline]
    fn map_permanent_err(self) -> Result<T, RetryError<E>> {
        match self {
            Ok(t) => Ok(t),
            Err(e) => Err(RetryError::permanent(e)),
        }
    }
}

#[cfg(test)]
mod test {
    use std::{error::Error as StdError, fmt};

    use super::*;

    #[test]
    fn create_permanent_error() {
        let e = RetryError::permanent("err");
        assert_eq!(e, RetryError::Permanent("err"));
    }

    #[test]
    fn create_transient_error() {
        let e = RetryError::transient("err");
        assert_eq!(
            e,
            RetryError::Transient {
                err: "err",
                retry_after: None
            }
        );
    }

    #[test]
    fn create_transient_error_with_retry_after() {
        let retry_after = Duration::from_secs(42);
        let e = RetryError::retry_after("err", retry_after);
        assert_eq!(
            e,
            RetryError::Transient {
                err: "err",
                retry_after: Some(retry_after),
            }
        );
    }

    #[test]
    fn map_transient_keeps_ok() {
        let result: Result<i32, RetryError<()>> = Ok(42).map_transient_err();
        assert_eq!(result, Ok(42));
    }

    #[test]
    fn map_transient_maps_err() {
        let result: Result<(), RetryError<&str>> = Err("err").map_transient_err();
        assert_eq!(
            result,
            Err::<(), RetryError<&str>>(RetryError::Transient {
                err: "err",
                retry_after: None
            })
        );
    }

    #[test]
    fn map_permanent_keeps_ok() {
        let result: Result<i32, RetryError<()>> = Ok(42).map_permanent_err();
        assert_eq!(result, Ok(42));
    }

    #[test]
    fn map_permanent_maps_err() {
        let result: Result<(), RetryError<&str>> = Err("err").map_permanent_err();
        assert_eq!(result, Err(RetryError::Permanent("err")));
    }

    #[test]
    fn fmt_permanent_error() {
        let error = RetryError::Permanent(PERMANENT_ERROR);
        let formatted = format!("{error}");
        assert_eq!(formatted, PERMANENT_ERROR);
    }

    #[test]
    fn fmt_transient_error() {
        let error = RetryError::Transient {
            err: TRANSIENT_ERROR,
            retry_after: None,
        };
        let formatted = format!("{error}");
        assert_eq!(formatted, TRANSIENT_ERROR);
    }

    #[test]
    fn debug_permanent_error() {
        let error = RetryError::Permanent(PERMANENT_ERROR);
        let debug = format!("{error:?}");
        assert_eq!(debug, "Permanent(\"permanent error\")");
    }

    #[test]
    fn debug_transient_error() {
        let error = RetryError::Transient {
            err: TRANSIENT_ERROR,
            retry_after: None,
        };
        let debug = format!("{error:?}");
        assert_eq!(debug, "Transient(\"transient error\")");
    }

    #[test]
    fn description_permanent_error() {
        let error = RetryError::permanent(MyError(PERMANENT_ERROR));
        assert_eq!(error.description(), PERMANENT_ERROR);
    }

    #[test]
    fn description_transient_error() {
        let error = RetryError::transient(MyError(TRANSIENT_ERROR));
        assert_eq!(error.description(), TRANSIENT_ERROR);
    }

    #[test]
    fn source_permanent_error() {
        let error: Result<(), RetryError<MyError>> =
            RetryError::to_retry_after(MyError(TRANSIENT_ERROR), std::time::Duration::from_secs(1));
        assert!(error.unwrap_err().source().is_none());
    }

    #[test]
    fn source_transient_error() {
        let error =
            RetryError::retry_after(MyError(TRANSIENT_ERROR), std::time::Duration::from_secs(1));
        assert!(error.source().is_none());
    }

    #[test]
    fn cause_permanent_error() {
        let error = RetryError::permanent(MyError(PERMANENT_ERROR));
        assert!(error.cause().is_none());
    }

    #[test]
    fn cause_transient_error() {
        let error = RetryError::transient(MyError(TRANSIENT_ERROR));
        assert!(error.cause().is_none());
    }

    #[derive(Debug, PartialEq)]
    pub struct MyError(pub &'static str);
    impl fmt::Display for MyError {
        fn fmt(&self, f: &mut fmt::Formatter) -> Result<(), fmt::Error> {
            write!(f, "{}", self.0)
        }
    }
    impl StdError for MyError {
        fn description(&self) -> &str {
            self.0
        }

        fn source(&self) -> Option<&(dyn StdError + 'static)> {
            None
        }

        fn cause(&self) -> Option<&dyn StdError> {
            self.source()
        }
    }

    #[test]
    #[cfg(feature = "implicit_results")]
    fn from_ok() {
        let result: Result<i32, ()> = Ok(42);
        let retry_result: RetryResult<i32, ()> = result.into();
        assert_eq!(retry_result, Ok::<i32, ()>(42).into());
    }

    #[test]
    #[cfg(feature = "implicit_results")]
    fn from_err_permanent() {
        let error = RetryError::Permanent(PERMANENT_ERROR);
        let result: Result<i32, RetryError<&str>> = Err(error);
        let retry_result: RetryResult<i32, &str> = result.into();
        assert_eq!(retry_result, Err(Error::Permanent(PERMANENT_ERROR)).into());
    }

    #[test]
    #[cfg(feature = "implicit_results")]
    fn from_err_transient() {
        let error = RetryError::Transient {
            err: TRANSIENT_ERROR,
            retry_after: None,
        };
        let result: Result<i32, RetryError<&str>> = Err(error);
        let retry_result: RetryResult<i32, &str> = result.into();
        assert_eq!(
            retry_result,
            Err(Error::Transient {
                err: TRANSIENT_ERROR,
                retry_after: None
            })
            .into()
        );
    }

    #[test]
    #[cfg(feature = "implicit_results")]
    fn from_result_with_error() {
        let error = MyError("my error");
        let result = Err(error);
        let retry_result: RetryResult<i32, MyError> = result.into();
        assert_eq!(
            retry_result,
            Err(Error::Transient {
                err: MyError("my error"),
                retry_after: None
            })
            .into()
        );
    }

    #[test]
    #[cfg(feature = "implicit_results")]
    fn from_result_with_transient_error() {
        let error = MyError("my transient error");
        let result = Err(error);
        let retry_result: RetryResult<i32, MyError> = result.into();
        assert_eq!(
            retry_result,
            Err(Error::Transient {
                err: MyError("my transient error"),
                retry_after: None
            })
            .into()
        );
    }

    #[test]
    #[cfg(feature = "implicit_results")]
    fn from_some() {
        let option = Some(42);
        let retry_result: RetryResult<i32, String> = option.into();
        assert_eq!(retry_result, Ok::<i32, String>(42).into());
    }

    #[test]
    #[cfg(feature = "implicit_results")]
    fn from_none() {
        let option: Option<i32> = None;
        let retry_result: RetryResult<i32, String> = option.into();
        assert_eq!(
            retry_result,
            Err(Error::Transient {
                err: String::from(TRANSIENT_ERROR),
                retry_after: None
            })
            .into()
        );
    }

    #[test]
    #[cfg(feature = "implicit_results")]
    fn partial_eq_on_ok() {
        let option = Some(42);
        let retry_result: RetryResult<i32, String> = option.into();
        let result: Result<i32, RetryError<String>> = Ok(42);
        assert_eq!(result, retry_result);
    }

    #[test]
    #[cfg(feature = "implicit_results")]
    fn partial_eq_on_err() {
        let option = None::<i32>;
        let retry_result: RetryResult<i32, String> = option.into();
        let result: Result<i32, RetryError<String>> =
            Err(RetryError::transient(TRANSIENT_ERROR.to_string()));
        assert_eq!(result, retry_result);
    }
}
