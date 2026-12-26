//! Structured logging and `tracing` subscriber setup.

use std::fmt;
use tracing_subscriber::EnvFilter;

/// Output encoding for log events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogFormat {
    /// Human-readable output suitable for local development and CLIs.
    #[default]
    Pretty,
    /// Structured JSON lines suitable for log aggregation pipelines.
    Json,
}

/// Configuration for [`init`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelemetryConfig {
    /// Fallback filter directive when `RUST_LOG` is unset (for example `"info"`).
    pub default_filter: String,
    /// Output format for emitted events.
    pub format: LogFormat,
    /// Whether to include the Rust module target in each log event.
    pub with_target: bool,
}

impl Default for TelemetryConfig {
    fn default() -> Self {
        Self {
            default_filter: String::from("info"),
            format: LogFormat::Pretty,
            with_target: true,
        }
    }
}

/// Errors returned while configuring the global `tracing` subscriber.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The filter directive in `RUST_LOG` or `default_filter` failed to parse.
    InvalidFilter(String),
    /// A global subscriber was already registered or initialization failed.
    Init(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFilter(msg) => write!(f, "invalid tracing filter: {msg}"),
            Self::Init(msg) => write!(f, "failed to initialize tracing subscriber: {msg}"),
        }
    }
}

impl std::error::Error for Error {}

/// Resolves the [`EnvFilter`] from `RUST_LOG`, falling back to `default_filter`.
///
/// # Errors
///
/// Returns [`Error::InvalidFilter`] if the selected directive is invalid.
pub fn build_filter(default_filter: &str) -> Result<EnvFilter, Error> {
    if let Ok(env_filter) = EnvFilter::try_from_default_env() {
        return Ok(env_filter);
    }

    EnvFilter::try_new(default_filter).map_err(|err| Error::InvalidFilter(err.to_string()))
}

/// Installs a global `tracing` subscriber configured by `config`.
///
/// # Errors
///
/// Returns [`Error::InvalidFilter`] if the filter directive is invalid, or
/// [`Error::Init`] if installing the global subscriber fails.
pub fn init(config: &TelemetryConfig) -> Result<(), Error> {
    let filter = build_filter(&config.default_filter)?;
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(config.with_target);

    let result = match config.format {
        LogFormat::Pretty => builder.try_init(),
        LogFormat::Json => builder.json().try_init(),
    };

    result.map_err(|err| Error::Init(err.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_filter_accepts_valid_directive() {
        let filter = build_filter("info,kit_telemetry=debug");
        assert!(filter.is_ok());
    }

    #[test]
    fn build_filter_rejects_invalid_directive() {
        let err = build_filter("info=[invalid");
        assert!(matches!(err, Err(Error::InvalidFilter(_))));
    }
}
