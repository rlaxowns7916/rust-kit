//! Safe outbound HTTP client construction backed by pure-Rust TLS (`rustls`).
//!
//! Enforces non-zero connect and request timeouts and provides helpers to
//! inject the active OpenTelemetry W3C Trace Context (`traceparent` /
//! `tracestate`) into outbound request headers.

use std::fmt;
use std::time::Duration;

use http::HeaderMap;
use http::header::{HeaderName, HeaderValue};
use opentelemetry::global;
use opentelemetry::propagation::Injector;
use tracing_opentelemetry::OpenTelemetrySpanExt;

/// Re-exported [`reqwest::Client`] for callers that only depend on `http-client`.
pub use reqwest::Client;

/// Default total request timeout.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// Default TCP/TLS connect timeout.
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Configuration for [`build_client`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpClientConfig {
    /// Total timeout applied to each request. Must be greater than zero.
    pub timeout: Duration,
    /// Timeout applied to establishing the connection. Must be greater than zero.
    pub connect_timeout: Duration,
    /// Optional `User-Agent` header sent on every request.
    pub user_agent: Option<String>,
    /// Optional cap on idle pooled connections per host.
    pub pool_max_idle_per_host: Option<usize>,
}

impl Default for HttpClientConfig {
    fn default() -> Self {
        Self {
            timeout: DEFAULT_TIMEOUT,
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            user_agent: None,
            pool_max_idle_per_host: None,
        }
    }
}

/// Errors returned while validating configuration or building a [`Client`].
#[derive(Debug)]
pub enum Error {
    /// Request timeout was set to zero.
    InvalidTimeout,
    /// Connect timeout was set to zero.
    InvalidConnectTimeout,
    /// Underlying `reqwest` builder error.
    Build(reqwest::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeout => f.write_str("HTTP request timeout must be greater than zero"),
            Self::InvalidConnectTimeout => {
                f.write_str("HTTP connect timeout must be greater than zero")
            }
            Self::Build(err) => write!(f, "failed to build HTTP client: {err}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Build(err) => Some(err),
            Self::InvalidTimeout | Self::InvalidConnectTimeout => None,
        }
    }
}

struct HeaderInjector<'a>(&'a mut HeaderMap);

impl Injector for HeaderInjector<'_> {
    fn set(&mut self, key: &str, value: String) {
        if let (Ok(name), Ok(val)) = (
            HeaderName::from_bytes(key.as_bytes()),
            HeaderValue::from_str(&value),
        ) {
            let _previous = self.0.insert(name, val);
        }
    }
}

/// Injects the current `tracing` span's OpenTelemetry context into `headers`
/// using the globally registered propagator (for example W3C `traceparent` and
/// `tracestate`).
pub fn inject_trace_context(headers: &mut HeaderMap) {
    let context = tracing::Span::current().context();
    global::get_text_map_propagator(|propagator| {
        propagator.inject_context(&context, &mut HeaderInjector(headers));
    });
}

/// Attaches the current `tracing` span's OpenTelemetry context headers to an
/// outbound [`reqwest::RequestBuilder`].
pub fn with_trace_context(builder: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    let mut headers = HeaderMap::new();
    inject_trace_context(&mut headers);
    builder.headers(headers)
}

/// Builds a configured [`Client`] with `rustls` TLS and explicit timeouts.
///
/// # Errors
///
/// Returns [`Error::InvalidTimeout`] or [`Error::InvalidConnectTimeout`] when
/// a timeout is zero, or [`Error::Build`] if `reqwest` rejects the settings.
pub fn build_client(config: &HttpClientConfig) -> Result<Client, Error> {
    if config.timeout.is_zero() {
        return Err(Error::InvalidTimeout);
    }
    if config.connect_timeout.is_zero() {
        return Err(Error::InvalidConnectTimeout);
    }

    let mut builder = Client::builder()
        .timeout(config.timeout)
        .connect_timeout(config.connect_timeout);

    if let Some(ref user_agent) = config.user_agent {
        builder = builder.user_agent(user_agent);
    }
    if let Some(max_idle) = config.pool_max_idle_per_host {
        builder = builder.pool_max_idle_per_host(max_idle);
    }

    builder.build().map_err(Error::Build)
}

#[cfg(test)]
#[expect(
    clippy::disallowed_macros,
    reason = "assertions are allowed in unit tests"
)]
mod tests {
    use super::*;
    use opentelemetry::trace::TracerProvider as _;
    use opentelemetry_sdk::propagation::TraceContextPropagator;
    use opentelemetry_sdk::trace::SdkTracerProvider;
    use tracing_subscriber::layer::SubscriberExt;

    #[test]
    fn default_config_builds_client() {
        let client = build_client(&HttpClientConfig::default());
        assert!(client.is_ok());
    }

    #[test]
    fn zero_timeout_is_rejected() {
        let config = HttpClientConfig {
            timeout: Duration::ZERO,
            ..HttpClientConfig::default()
        };
        assert!(matches!(build_client(&config), Err(Error::InvalidTimeout)));
    }

    #[test]
    fn zero_connect_timeout_is_rejected() {
        let config = HttpClientConfig {
            connect_timeout: Duration::ZERO,
            ..HttpClientConfig::default()
        };
        assert!(matches!(
            build_client(&config),
            Err(Error::InvalidConnectTimeout)
        ));
    }

    #[test]
    fn inject_trace_context_writes_w3c_traceparent() {
        global::set_text_map_propagator(TraceContextPropagator::new());
        let provider = SdkTracerProvider::builder().build();
        let tracer = provider.tracer("http-client-test");
        let subscriber =
            tracing_subscriber::registry().with(tracing_opentelemetry::layer().with_tracer(tracer));

        tracing::subscriber::with_default(subscriber, || {
            let span = tracing::info_span!("outbound_request");
            let _entered = span.enter();
            let mut headers = HeaderMap::new();
            inject_trace_context(&mut headers);

            let traceparent = headers
                .get("traceparent")
                .expect("traceparent header should be injected")
                .to_str()
                .expect("valid header string");
            assert!(traceparent.starts_with("00-"));
            assert_eq!(traceparent.split('-').count(), 4);
        });
    }
}
