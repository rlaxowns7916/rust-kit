//! Non-blocking I/O runtime bootstrap and graceful shutdown helpers.
//!
//! Builds a [`tokio::runtime::Runtime`] explicitly rather than using
//! `#[tokio::main]`, avoiding macro-generated `.expect(...)` panics and
//! keeping runtime initialization errors typed.

use std::fmt;
use std::future::Future;
use std::time::Duration;

use tracing::Instrument;

/// Configuration for constructing a multi-threaded Tokio runtime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeConfig {
    /// Optional explicit number of worker threads. Defaults to Tokio's CPU-based default.
    pub worker_threads: Option<usize>,
    /// Name prefix assigned to worker threads.
    pub thread_name: String,
    /// Enable the non-blocking I/O driver.
    pub enable_io: bool,
    /// Enable the asynchronous timer driver.
    pub enable_time: bool,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            worker_threads: None,
            thread_name: String::from("runtime-worker"),
            enable_io: true,
            enable_time: true,
        }
    }
}

/// Errors produced by [`build_runtime`], [`run`], or [`shutdown_signal`].
#[derive(Debug)]
pub enum Error {
    /// Configured `worker_threads` was set to zero.
    InvalidWorkerThreads,
    /// Failed to construct the Tokio runtime.
    Build(std::io::Error),
    /// Failed to register or await an OS termination signal.
    Signal(std::io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidWorkerThreads => {
                f.write_str("runtime worker_threads must be greater than zero")
            }
            Self::Build(err) => write!(f, "failed to build tokio runtime: {err}"),
            Self::Signal(err) => write!(f, "failed to listen for shutdown signal: {err}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Build(err) | Self::Signal(err) => Some(err),
            Self::InvalidWorkerThreads => None,
        }
    }
}

/// Builds a multi-threaded [`tokio::runtime::Runtime`] from `config`.
///
/// # Errors
///
/// Returns [`Error::InvalidWorkerThreads`] if `worker_threads` is `Some(0)`, or
/// [`Error::Build`] if Tokio fails to initialize the runtime.
pub fn build_runtime(config: &RuntimeConfig) -> Result<tokio::runtime::Runtime, Error> {
    let mut builder = tokio::runtime::Builder::new_multi_thread();
    builder.thread_name(&config.thread_name);

    if let Some(threads) = config.worker_threads {
        if threads == 0 {
            return Err(Error::InvalidWorkerThreads);
        }
        builder.worker_threads(threads);
    }
    if config.enable_io {
        builder.enable_io();
    }
    if config.enable_time {
        builder.enable_time();
    }

    builder.build().map_err(Error::Build)
}

/// Constructs a runtime from `config` and drives `future` to completion.
///
/// # Errors
///
/// Returns [`Error::Build`] if Tokio fails to initialize the runtime.
pub fn run<F, T>(config: &RuntimeConfig, future: F) -> Result<T, Error>
where
    F: Future<Output = T>,
{
    let runtime = build_runtime(config)?;
    Ok(runtime.block_on(future))
}

/// Errors produced when awaiting an isolated Tokio task boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskError {
    /// The spawned task panicked; contains the extracted panic payload message.
    Panic(String),
    /// The spawned task was cancelled before completing.
    Cancelled,
}

impl TaskError {
    /// Returns `true` if the task failed due to a panic.
    #[must_use]
    pub const fn is_panic(&self) -> bool {
        matches!(self, Self::Panic(_))
    }
}

impl fmt::Display for TaskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Panic(message) => write!(f, "task panicked: {message}"),
            Self::Cancelled => f.write_str("task was cancelled"),
        }
    }
}

impl std::error::Error for TaskError {}

fn panic_payload_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(msg) = payload.downcast_ref::<&str>() {
        return String::from(*msg);
    }
    if let Some(msg) = payload.downcast_ref::<String>() {
        return msg.clone();
    }
    String::from("non-string panic payload")
}

/// Awaits a [`tokio::task::JoinHandle`], converting panics and cancellations
/// into a typed [`TaskError`] via [`tokio::task::JoinError::is_panic`].
///
/// # Errors
///
/// Returns [`TaskError::Panic`] if the task panicked, or
/// [`TaskError::Cancelled`] if it was cancelled.
pub async fn join_isolated<T>(handle: tokio::task::JoinHandle<T>) -> Result<T, TaskError> {
    match handle.await {
        Ok(value) => Ok(value),
        Err(join_err) if join_err.is_panic() => {
            let payload = join_err.into_panic();
            Err(TaskError::Panic(panic_payload_message(payload.as_ref())))
        }
        Err(_) => Err(TaskError::Cancelled),
    }
}

/// Spawns an async `future` on the current Tokio runtime with the caller's
/// active `tracing` span (including OpenTelemetry `trace_id`), returning its
/// [`tokio::task::JoinHandle`] for long-lived background tasks (e.g., driver
/// loops). Await the returned handle with [`join_isolated`] to convert panics
/// and cancellations into [`TaskError`].
#[must_use]
pub fn spawn_background<F, T>(future: F) -> tokio::task::JoinHandle<T>
where
    F: Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    let span = tracing::Span::current();
    tokio::spawn(future.instrument(span))
}

/// Runs an async `future` inside a Tokio task boundary, propagating the
/// caller's active `tracing` span (including OpenTelemetry `trace_id`) and
/// isolating any third-party panic as [`TaskError::Panic`].
///
/// # Errors
///
/// Returns [`TaskError::Panic`] if the task panicked, or
/// [`TaskError::Cancelled`] if it was cancelled.
pub async fn spawn_isolated<F, T>(future: F) -> Result<T, TaskError>
where
    F: Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    join_isolated(spawn_background(future)).await
}

/// Runs a blocking closure (such as a synchronous third-party library call) on
/// Tokio's blocking pool while preserving the caller's active `tracing` span
/// (including OpenTelemetry `trace_id`) and isolating panics as
/// [`TaskError::Panic`] without calling `std::panic::catch_unwind`.
///
/// # Errors
///
/// Returns [`TaskError::Panic`] if the closure panicked, or
/// [`TaskError::Cancelled`] if the task was cancelled.
pub async fn spawn_blocking_isolated<F, T>(func: F) -> Result<T, TaskError>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    let span = tracing::Span::current();
    join_isolated(tokio::task::spawn_blocking(move || span.in_scope(func))).await
}

/// Errors produced by [`timeout`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeoutError {
    /// Provided timeout duration was zero.
    ZeroDuration,
    /// The future did not complete before the deadline elapsed.
    Elapsed(Duration),
}

impl fmt::Display for TimeoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroDuration => f.write_str("timeout duration must be greater than zero"),
            Self::Elapsed(duration) => write!(f, "operation timed out after {duration:?}"),
        }
    }
}

impl std::error::Error for TimeoutError {}

/// Bounds `future` with a mandatory non-zero overall deadline so callers can
/// enforce end-to-end timeouts without adding a direct `tokio` dependency.
///
/// # Errors
///
/// Returns [`TimeoutError::ZeroDuration`] if `duration` is zero, or
/// [`TimeoutError::Elapsed`] if `future` does not complete within `duration`.
pub async fn timeout<F, T>(duration: Duration, future: F) -> Result<T, TimeoutError>
where
    F: Future<Output = T>,
{
    if duration.is_zero() {
        return Err(TimeoutError::ZeroDuration);
    }
    tokio::time::timeout(duration, future)
        .await
        .map_err(|_| TimeoutError::Elapsed(duration))
}

/// Waits for a process termination signal (`Ctrl+C`, and `SIGTERM` on Unix).
///
/// # Errors
///
/// Returns [`Error::Signal`] if signal registration or waiting fails.
pub async fn shutdown_signal() -> Result<(), Error> {
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .map_err(Error::Signal)?;

        tokio::select! {
            ctrl_c = tokio::signal::ctrl_c() => ctrl_c.map_err(Error::Signal),
            _ = terminate.recv() => Ok(()),
        }
    }

    #[cfg(not(unix))]
    {
        tokio::signal::ctrl_c().await.map_err(Error::Signal)
    }
}

#[cfg(test)]
#[expect(
    clippy::disallowed_macros,
    reason = "assertions are allowed in unit tests"
)]
mod tests {
    use super::*;

    #[test]
    fn zero_worker_threads_is_rejected() {
        let config = RuntimeConfig {
            worker_threads: Some(0),
            ..RuntimeConfig::default()
        };
        assert!(matches!(
            build_runtime(&config),
            Err(Error::InvalidWorkerThreads)
        ));
    }

    #[test]
    fn run_executes_async_future() {
        let config = RuntimeConfig {
            worker_threads: Some(1),
            thread_name: String::from("test-worker"),
            ..RuntimeConfig::default()
        };

        let result = run(&config, async { 40_u32 + 2_u32 }).expect("runtime should succeed");
        assert_eq!(result, 42);
    }

    #[tokio::test]
    async fn spawn_isolated_captures_task_panic() {
        let err = spawn_isolated(async {
            panic!("boom from async dependency");
        })
        .await
        .expect_err("panicking task should return Err");

        assert!(err.is_panic());
        assert_eq!(
            err,
            TaskError::Panic(String::from("boom from async dependency"))
        );
    }

    #[tokio::test]
    async fn spawn_blocking_isolated_captures_sync_panic() {
        let err = spawn_blocking_isolated(|| -> u32 {
            panic!("boom from sync dependency");
        })
        .await
        .expect_err("panicking blocking task should return Err");

        assert!(err.is_panic());
        assert_eq!(
            err,
            TaskError::Panic(String::from("boom from sync dependency"))
        );
    }

    #[tokio::test]
    async fn spawn_blocking_isolated_returns_ok_value() {
        let value = spawn_blocking_isolated(|| 21_u32 * 2_u32)
            .await
            .expect("normal blocking task should succeed");
        assert_eq!(value, 42);
    }

    #[tokio::test]
    async fn spawn_helpers_propagate_current_tracing_span() {
        let subscriber = tracing_subscriber::fmt().with_test_writer().finish();
        drop(tracing::subscriber::set_global_default(subscriber));

        let parent = tracing::info_span!("parent_span");
        let parent_id = parent.id();
        assert!(parent_id.is_some());

        let (async_child_id, blocking_child_id) = async {
            let async_id = spawn_isolated(async { tracing::Span::current().id() })
                .await
                .expect("async task should succeed");
            let blocking_id = spawn_blocking_isolated(|| tracing::Span::current().id())
                .await
                .expect("blocking task should succeed");
            (async_id, blocking_id)
        }
        .instrument(parent)
        .await;

        assert_eq!(async_child_id, parent_id);
        assert_eq!(blocking_child_id, parent_id);
    }

    #[tokio::test]
    async fn spawn_background_propagates_span_and_joins_isolated() {
        let subscriber = tracing_subscriber::fmt().with_test_writer().finish();
        drop(tracing::subscriber::set_global_default(subscriber));

        let parent = tracing::info_span!("bg_parent");
        let parent_id = parent.id();
        assert!(parent_id.is_some());

        let child_id = async {
            let handle = spawn_background(async { tracing::Span::current().id() });
            join_isolated(handle).await.expect("bg task should succeed")
        }
        .instrument(parent)
        .await;
        assert_eq!(child_id, parent_id);

        let panicking = spawn_background(async {
            panic!("bg boom");
        });
        let err = join_isolated(panicking)
            .await
            .expect_err("panicking bg task should return Err");
        assert_eq!(err, TaskError::Panic(String::from("bg boom")));
    }

    #[tokio::test]
    async fn timeout_rejects_zero_returns_value_and_expires() {
        let zero = timeout(Duration::ZERO, async { 1_u32 }).await;
        assert_eq!(zero, Err(TimeoutError::ZeroDuration));

        let ok = timeout(Duration::from_secs(1), async { 7_u32 }).await;
        assert_eq!(ok, Ok(7));

        let limit = Duration::from_millis(15);
        let elapsed = timeout(limit, std::future::pending::<()>()).await;
        assert_eq!(elapsed, Err(TimeoutError::Elapsed(limit)));
    }
}
