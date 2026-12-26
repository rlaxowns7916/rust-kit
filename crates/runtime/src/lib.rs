//! Non-blocking I/O runtime bootstrap and graceful shutdown helpers.
//!
//! Builds a [`tokio::runtime::Runtime`] explicitly rather than using
//! `#[tokio::main]`, avoiding macro-generated `.expect(...)` panics and
//! keeping runtime initialization errors typed.

use std::fmt;
use std::future::Future;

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
    /// Failed to construct the Tokio runtime.
    Build(std::io::Error),
    /// Failed to register or await an OS termination signal.
    Signal(std::io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Build(err) => write!(f, "failed to build tokio runtime: {err}"),
            Self::Signal(err) => write!(f, "failed to listen for shutdown signal: {err}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Build(err) | Self::Signal(err) => Some(err),
        }
    }
}

/// Builds a multi-threaded [`tokio::runtime::Runtime`] from `config`.
///
/// # Errors
///
/// Returns [`Error::Build`] if Tokio fails to initialize the runtime.
pub fn build_runtime(config: &RuntimeConfig) -> Result<tokio::runtime::Runtime, Error> {
    let mut builder = tokio::runtime::Builder::new_multi_thread();
    builder.thread_name(&config.thread_name);

    if let Some(threads) = config.worker_threads {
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
    fn run_executes_async_future() {
        let config = RuntimeConfig {
            worker_threads: Some(1),
            thread_name: String::from("test-worker"),
            ..RuntimeConfig::default()
        };

        let result = run(&config, async { 40_u32 + 2_u32 }).expect("runtime should succeed");
        assert_eq!(result, 42);
    }
}
