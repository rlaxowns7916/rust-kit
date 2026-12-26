//! Structured logging and OpenTelemetry (W3C Trace Context) initialization.
//!
//! Registers the global W3C [`TraceContextPropagator`] (`traceparent` /
//! `tracestate`), installs a [`SdkTracerProvider`], and connects
//! `tracing` spans to OpenTelemetry via `tracing-opentelemetry`.
//! Enable the `otlp` Cargo feature to export spans over OTLP/HTTP (`rustls`).

use std::fmt;

use opentelemetry::global;
use opentelemetry::trace::{TraceContextExt, TracerProvider as _};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::propagation::TraceContextPropagator;
use opentelemetry_sdk::trace::SdkTracerProvider;
use tracing_opentelemetry::OpenTelemetrySpanExt;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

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
    /// Service name attached to the OpenTelemetry resource (`service.name`).
    pub service_name: String,
    /// Fallback filter directive when `RUST_LOG` is unset (for example `"info"`).
    pub default_filter: String,
    /// Output format for emitted log events.
    pub format: LogFormat,
    /// Whether to include the Rust module target in each log event.
    pub with_target: bool,
    /// Optional OTLP/HTTP collector endpoint (used only when feature `otlp` is enabled).
    /// When `None`, `OTEL_EXPORTER_OTLP_ENDPOINT` is respected by the exporter.
    #[cfg(feature = "otlp")]
    pub otlp_endpoint: Option<String>,
}

impl Default for TelemetryConfig {
    fn default() -> Self {
        Self {
            service_name: String::from("rust-service"),
            default_filter: String::from("info"),
            format: LogFormat::Pretty,
            with_target: true,
            #[cfg(feature = "otlp")]
            otlp_endpoint: None,
        }
    }
}

/// Errors returned while configuring or shutting down telemetry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The filter directive in `RUST_LOG` or `default_filter` failed to parse.
    InvalidFilter(String),
    /// Building the optional OTLP exporter failed.
    Exporter(String),
    /// A global subscriber was already registered or initialization failed.
    Init(String),
    /// Flushing or shutting down the tracer provider failed.
    Shutdown(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFilter(msg) => write!(f, "invalid tracing filter: {msg}"),
            Self::Exporter(msg) => write!(f, "failed to configure OTLP exporter: {msg}"),
            Self::Init(msg) => write!(f, "failed to initialize telemetry: {msg}"),
            Self::Shutdown(msg) => write!(f, "failed to shut down tracer provider: {msg}"),
        }
    }
}

impl std::error::Error for Error {}

/// Guard returned by [`init`] to flush and shut down the OpenTelemetry provider.
#[derive(Debug)]
pub struct TelemetryGuard {
    tracer_provider: SdkTracerProvider,
}

impl TelemetryGuard {
    /// Flushes pending spans and shuts down the underlying [`SdkTracerProvider`].
    ///
    /// # Errors
    ///
    /// Returns [`Error::Shutdown`] if the provider reports an error.
    pub fn shutdown(&self) -> Result<(), Error> {
        self.tracer_provider
            .shutdown()
            .map_err(|err| Error::Shutdown(err.to_string()))
    }
}

impl Drop for TelemetryGuard {
    fn drop(&mut self) {
        if let Err(err) = self.tracer_provider.shutdown() {
            tracing::debug!(error = %err, "tracer provider shutdown on drop returned error");
        }
    }
}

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

/// Returns the W3C trace ID (32 lowercase hex characters) of the current
/// `tracing` span, if a valid OpenTelemetry span context is active.
#[must_use]
pub fn current_trace_id() -> Option<String> {
    let context = tracing::Span::current().context();
    let span_ref = context.span();
    let span_context = span_ref.span_context();
    if span_context.is_valid() {
        Some(span_context.trace_id().to_string())
    } else {
        None
    }
}

fn build_tracer_provider(config: &TelemetryConfig) -> Result<SdkTracerProvider, Error> {
    let resource = Resource::builder()
        .with_service_name(config.service_name.clone())
        .build();

    let builder = SdkTracerProvider::builder().with_resource(resource);

    #[cfg(feature = "otlp")]
    let builder = {
        use opentelemetry_otlp::WithExportConfig;

        let exporter_builder = opentelemetry_otlp::SpanExporter::builder().with_http();
        let exporter_builder = match config.otlp_endpoint {
            Some(ref endpoint) => exporter_builder.with_endpoint(endpoint.clone()),
            None => exporter_builder,
        };
        let exporter = exporter_builder
            .build()
            .map_err(|err| Error::Exporter(err.to_string()))?;

        builder.with_batch_exporter(exporter)
    };

    Ok(builder.build())
}

/// Registers the global W3C `TraceContextPropagator`, configures an
/// OpenTelemetry [`SdkTracerProvider`], and installs the global `tracing`
/// subscriber.
///
/// # Errors
///
/// Returns [`Error::InvalidFilter`], [`Error::Exporter`], or [`Error::Init`].
pub fn init(config: &TelemetryConfig) -> Result<TelemetryGuard, Error> {
    let filter = build_filter(&config.default_filter)?;
    let tracer_provider = build_tracer_provider(config)?;
    let tracer = tracer_provider.tracer(config.service_name.clone());

    global::set_text_map_propagator(TraceContextPropagator::new());
    global::set_tracer_provider(tracer_provider.clone());

    let otel_layer = tracing_opentelemetry::layer().with_tracer(tracer);
    let registry = tracing_subscriber::registry().with(filter).with(otel_layer);

    let init_result = match config.format {
        LogFormat::Pretty => registry
            .with(tracing_subscriber::fmt::layer().with_target(config.with_target))
            .try_init(),
        LogFormat::Json => registry
            .with(
                tracing_subscriber::fmt::layer()
                    .json()
                    .with_target(config.with_target),
            )
            .try_init(),
    };

    init_result.map_err(|err| Error::Init(err.to_string()))?;

    Ok(TelemetryGuard { tracer_provider })
}

#[cfg(test)]
#[expect(
    clippy::disallowed_macros,
    reason = "assertions are allowed in unit tests"
)]
mod tests {
    use super::*;

    #[test]
    fn build_filter_accepts_valid_directive() {
        let filter = build_filter("info,telemetry=debug");
        assert!(filter.is_ok());
    }

    #[test]
    fn build_filter_rejects_invalid_directive() {
        let err = build_filter("info=[invalid");
        assert!(matches!(err, Err(Error::InvalidFilter(_))));
    }

    #[test]
    fn current_trace_id_is_valid_when_span_active() {
        let provider = SdkTracerProvider::builder().build();
        let tracer = provider.tracer("telemetry-test");
        let subscriber =
            tracing_subscriber::registry().with(tracing_opentelemetry::layer().with_tracer(tracer));

        tracing::subscriber::with_default(subscriber, || {
            let span = tracing::info_span!("test_span");
            let _entered = span.enter();
            let trace_id = current_trace_id().expect("active OTel span should have trace ID");
            assert_eq!(trace_id.len(), 32);
            assert!(trace_id.chars().all(|c| c.is_ascii_hexdigit()));
        });
    }
}
