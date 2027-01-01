//! Axum web server starter with health endpoint, request timeouts, tracing,
//! inbound W3C Trace Context (`traceparent` / `tracestate`) extraction, and
//! graceful shutdown support.

use std::fmt;
use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use axum::Router;
use axum::response::IntoResponse;
use axum::routing::get;
use http::{HeaderMap, Request, StatusCode};
use opentelemetry::global;
use opentelemetry::propagation::Extractor;
use tokio::net::TcpListener;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;
use tracing_opentelemetry::OpenTelemetrySpanExt;

pub mod response;
pub use response::{ApiError, ApiResponse, SystemCode};

#[cfg(feature = "validation")]
pub mod validation;
#[cfg(feature = "validation")]
pub use validation::ValidatedJson;

/// Default request timeout applied to incoming HTTP requests.
pub const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Default socket address bound by [`ServerConfig::default`].
pub const DEFAULT_BIND_ADDR: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 8080);

/// Configuration for [`base_router`] and [`serve`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerConfig {
    /// Local socket address to bind.
    pub bind_addr: SocketAddr,
    /// Per-request timeout enforced by middleware. Must be greater than zero.
    pub request_timeout: Duration,
    /// Path registered for the liveness/health check endpoint.
    pub health_path: String,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind_addr: DEFAULT_BIND_ADDR,
            request_timeout: DEFAULT_REQUEST_TIMEOUT,
            health_path: String::from("/healthz"),
        }
    }
}

/// Errors produced while configuring, binding, or running the HTTP server.
#[derive(Debug)]
pub enum Error {
    /// Per-request timeout was set to zero.
    InvalidTimeout,
    /// Health endpoint path must start with `'/'`.
    InvalidHealthPath,
    /// Failed to bind the TCP listener.
    Bind {
        /// Target address that failed to bind.
        addr: SocketAddr,
        /// Underlying I/O error.
        source: std::io::Error,
    },
    /// Server exited with an I/O error.
    Serve(std::io::Error),
    /// Graceful shutdown signal listener failed.
    Shutdown(runtime::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeout => f.write_str("request timeout must be greater than zero"),
            Self::InvalidHealthPath => f.write_str("health endpoint path must start with '/'"),
            Self::Bind { addr, source } => write!(f, "failed to bind {addr}: {source}"),
            Self::Serve(err) => write!(f, "HTTP server failed: {err}"),
            Self::Shutdown(err) => write!(f, "shutdown listener failed: {err}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Bind { source, .. } => Some(source),
            Self::Serve(err) => Some(err),
            Self::Shutdown(err) => Some(err),
            Self::InvalidTimeout | Self::InvalidHealthPath => None,
        }
    }
}

struct HeaderExtractor<'a>(&'a HeaderMap);

impl Extractor for HeaderExtractor<'_> {
    fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).and_then(|value| value.to_str().ok())
    }

    fn keys(&self) -> Vec<&str> {
        self.0
            .keys()
            .map(http::header::HeaderName::as_str)
            .collect()
    }
}

fn make_request_span<B>(request: &Request<B>) -> tracing::Span {
    let parent_context = global::get_text_map_propagator(|propagator| {
        propagator.extract(&HeaderExtractor(request.headers()))
    });

    let span = tracing::info_span!(
        "http.request",
        method = %request.method(),
        uri = %request.uri(),
        version = ?request.version(),
    );
    let _previous = span.set_parent(parent_context);
    span
}

async fn health_handler() -> (StatusCode, &'static str) {
    (StatusCode::OK, "ok")
}

async fn not_found_handler() -> impl IntoResponse {
    ApiError::from_system_code(StatusCode::NOT_FOUND, SystemCode::ResourceNotFound)
}

/// Wrapped [`Router`] guaranteed to have `rust-kit`'s default HTTP middleware
/// (`/healthz`, JSON 404 fallback, W3C Trace Context tracing, and request timeout)
/// applied via [`base_router`].
#[derive(Debug, Clone)]
pub struct BaseRouter(Router);

/// Builds the base [`BaseRouter`] with a health endpoint, HTTP tracing linked to
/// inbound W3C Trace Context headers, and timeout middleware.
///
/// Build application-specific routes as a [`Router`] first and pass them via
/// `app_routes` (or pass them directly to [`serve`]). [`BaseRouter`] is opaque
/// so callers cannot bypass the default middleware stack.
///
/// # Errors
///
/// Returns [`Error::InvalidTimeout`] if `request_timeout` is zero or
/// [`Error::InvalidHealthPath`] if `health_path` does not start with `'/'`.
pub fn base_router(config: &ServerConfig, app_routes: Router) -> Result<BaseRouter, Error> {
    if config.request_timeout.is_zero() {
        return Err(Error::InvalidTimeout);
    }
    if !config.health_path.starts_with('/') {
        return Err(Error::InvalidHealthPath);
    }

    let router = Router::new()
        .route(&config.health_path, get(health_handler))
        .merge(app_routes)
        .fallback(not_found_handler)
        .layer(TraceLayer::new_for_http().make_span_with(make_request_span))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            config.request_timeout,
        ));

    Ok(BaseRouter(router))
}

/// Serves a policy-wrapped [`BaseRouter`] on an already-bound `listener` until `shutdown` resolves.
///
/// # Errors
///
/// Returns [`Error::Serve`] if Axum exits with an I/O error.
pub async fn serve_with_shutdown<F>(
    listener: TcpListener,
    router: BaseRouter,
    shutdown: F,
) -> Result<(), Error>
where
    F: Future<Output = ()> + Send + 'static,
{
    if let Ok(local_addr) = listener.local_addr() {
        tracing::info!(addr = %local_addr, "HTTP server listening");
    }

    axum::serve(listener, router.0)
        .with_graceful_shutdown(shutdown)
        .await
        .map_err(Error::Serve)
}

/// Binds `bind_addr` and serves a policy-wrapped [`BaseRouter`] until `shutdown` resolves.
///
/// Useful when callers construct their [`BaseRouter`] in a separate testable helper
/// function without taking a direct `tokio::net::TcpListener` dependency.
///
/// # Errors
///
/// Returns [`Error::Bind`] if binding fails or [`Error::Serve`] if Axum exits with an I/O error.
pub async fn serve_base_router<F>(
    bind_addr: SocketAddr,
    router: BaseRouter,
    shutdown: F,
) -> Result<(), Error>
where
    F: Future<Output = ()> + Send + 'static,
{
    let listener = TcpListener::bind(bind_addr)
        .await
        .map_err(|source| Error::Bind {
            addr: bind_addr,
            source,
        })?;
    serve_with_shutdown(listener, router, shutdown).await
}

/// Binds `config.bind_addr`, attaches default middleware, and serves until termination.
///
/// # Errors
///
/// Returns configuration, bind, shutdown signal, or serving errors.
pub async fn serve(config: &ServerConfig, app_routes: Router) -> Result<(), Error> {
    let router = base_router(config, app_routes)?;
    let listener = TcpListener::bind(config.bind_addr)
        .await
        .map_err(|source| Error::Bind {
            addr: config.bind_addr,
            source,
        })?;

    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();
    let signal_task = tokio::spawn(async move {
        let result = runtime::shutdown_signal().await;
        if shutdown_tx.send(()).is_err() {
            tracing::debug!("HTTP server stopped before shutdown signal fired");
        }
        result
    });

    let serve_result = serve_with_shutdown(listener, router, async move {
        if shutdown_rx.await.is_err() {
            tracing::debug!("shutdown signal sender dropped");
        }
    })
    .await;

    if serve_result.is_ok()
        && let Ok(Err(signal_err)) = signal_task.await
    {
        return Err(Error::Shutdown(signal_err));
    }

    serve_result
}

#[cfg(test)]
#[expect(
    clippy::disallowed_macros,
    reason = "assertions are allowed in unit tests"
)]
mod tests {
    use super::*;
    use opentelemetry::trace::{TraceContextExt, TracerProvider as _};
    use opentelemetry_sdk::propagation::TraceContextPropagator;
    use opentelemetry_sdk::trace::SdkTracerProvider;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tracing_subscriber::layer::SubscriberExt;

    #[test]
    fn base_router_rejects_zero_timeout() {
        let config = ServerConfig {
            request_timeout: Duration::ZERO,
            ..ServerConfig::default()
        };
        assert!(matches!(
            base_router(&config, Router::new()),
            Err(Error::InvalidTimeout)
        ));
    }

    #[test]
    fn base_router_rejects_relative_health_path() {
        let config = ServerConfig {
            health_path: String::from("healthz"),
            ..ServerConfig::default()
        };
        assert!(matches!(
            base_router(&config, Router::new()),
            Err(Error::InvalidHealthPath)
        ));
    }

    #[test]
    fn make_request_span_preserves_w3c_trace_id() {
        const EXPECTED_TRACE_ID: &str = "4bf92f3577b34da6a3ce929d0e0e4736";

        static INIT: std::sync::OnceLock<()> = std::sync::OnceLock::new();
        INIT.get_or_init(|| {
            global::set_text_map_propagator(TraceContextPropagator::new());
            let provider = SdkTracerProvider::builder().build();
            let tracer = provider.tracer("web-test");
            let subscriber = tracing_subscriber::registry()
                .with(tracing_opentelemetry::layer().with_tracer(tracer));
            drop(tracing::subscriber::set_global_default(subscriber));
        });

        let request = Request::builder()
            .method("GET")
            .uri("/healthz")
            .header(
                "traceparent",
                format!("00-{EXPECTED_TRACE_ID}-00f067aa0ba902b7-01"),
            )
            .body(())
            .expect("valid request");

        let span = make_request_span(&request);
        let extracted = span.context();
        let trace_id = extracted.span().span_context().trace_id().to_string();
        assert_eq!(trace_id, EXPECTED_TRACE_ID);
    }

    #[tokio::test]
    async fn health_endpoint_returns_200_ok() {
        let config = ServerConfig::default();
        let router = base_router(&config, Router::new()).expect("valid config");
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind ephemeral port");
        let addr = listener.local_addr().expect("read local addr");

        let (tx, rx) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::spawn(serve_with_shutdown(listener, router, async move {
            let _ = rx.await.ok();
        }));

        let mut stream = tokio::net::TcpStream::connect(addr)
            .await
            .expect("connect to server");
        stream
            .write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await
            .expect("send request");

        let mut response = String::new();
        stream
            .read_to_string(&mut response)
            .await
            .expect("read response");

        tx.send(()).expect("shutdown receiver should stay alive");
        let serve_result = server.await.expect("server task should join");
        assert!(serve_result.is_ok());
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.ends_with("\r\n\r\nok"));
    }
}
