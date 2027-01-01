//! End-to-end integration test verifying that W3C `traceparent` (`trace_id`)
//! propagates from an incoming HTTP request handled by `web::base_router` to
//! an outbound HTTP request sent via `http_client::with_trace_context`.

#![expect(
    clippy::disallowed_macros,
    reason = "assertions are allowed in integration tests"
)]

use std::sync::{Arc, OnceLock};

use axum::Router;
use axum::extract::State;
use axum::routing::get;
use http::{HeaderMap, StatusCode};
use opentelemetry::global;
use opentelemetry::trace::TracerProvider as _;
use opentelemetry_sdk::propagation::TraceContextPropagator;
use opentelemetry_sdk::trace::SdkTracerProvider;
use tokio::net::TcpListener;
use tokio::sync::{Mutex, oneshot};
use tracing_subscriber::layer::SubscriberExt;

const EXPECTED_TRACE_ID: &str = "4bf92f3577b34da6a3ce929d0e0e4736";

#[derive(Clone)]
struct GatewayState {
    client: http_client::Client,
    upstream_url: String,
}

fn init_test_tracing() {
    static INIT: OnceLock<()> = OnceLock::new();
    INIT.get_or_init(|| {
        global::set_text_map_propagator(TraceContextPropagator::new());
        let provider = SdkTracerProvider::builder().build();
        let tracer = provider.tracer("e2e-trace-test");
        let subscriber =
            tracing_subscriber::registry().with(tracing_opentelemetry::layer().with_tracer(tracer));
        drop(tracing::subscriber::set_global_default(subscriber));
    });
}

async fn upstream_handler(
    State(captured): State<Arc<Mutex<Option<String>>>>,
    headers: HeaderMap,
) -> (StatusCode, String) {
    let traceparent = headers
        .get("traceparent")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    *captured.lock().await = traceparent.clone();

    match traceparent {
        Some(value) => (StatusCode::OK, value),
        None => (StatusCode::BAD_REQUEST, String::from("missing traceparent")),
    }
}

async fn gateway_handler(State(state): State<GatewayState>) -> (StatusCode, String) {
    let request = http_client::with_trace_context(state.client.get(&state.upstream_url));
    match request.send().await {
        Ok(resp) => {
            let status = StatusCode::from_u16(resp.status().as_u16())
                .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            let body = resp.text().await.unwrap_or_default();
            (status, body)
        }
        Err(err) => (StatusCode::BAD_GATEWAY, err.to_string()),
    }
}

#[tokio::test]
async fn trace_id_propagates_from_web_inbound_to_http_client_outbound() {
    init_test_tracing();

    let captured = Arc::new(Mutex::new(None));
    let upstream_routes = Router::new()
        .route("/echo", get(upstream_handler))
        .with_state(Arc::clone(&captured));
    let upstream_router =
        web::base_router(&web::ServerConfig::default(), upstream_routes).expect("upstream router");
    let upstream_listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind upstream");
    let upstream_addr = upstream_listener.local_addr().expect("upstream addr");
    let (upstream_tx, upstream_rx) = oneshot::channel::<()>();
    let upstream_task = tokio::spawn(web::serve_with_shutdown(
        upstream_listener,
        upstream_router,
        async move {
            let _ = upstream_rx.await.ok();
        },
    ));

    let client =
        http_client::build_client(&http_client::HttpClientConfig::default()).expect("client");
    let gateway_state = GatewayState {
        client: client.clone(),
        upstream_url: format!("http://{upstream_addr}/echo"),
    };
    let app_routes = Router::new()
        .route("/proxy", get(gateway_handler))
        .with_state(gateway_state);
    let gateway_router =
        web::base_router(&web::ServerConfig::default(), app_routes).expect("gateway router");
    let gateway_listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind gateway");
    let gateway_addr = gateway_listener.local_addr().expect("gateway addr");
    let (gateway_tx, gateway_rx) = oneshot::channel::<()>();
    let gateway_task = tokio::spawn(web::serve_with_shutdown(
        gateway_listener,
        gateway_router,
        async move {
            let _ = gateway_rx.await.ok();
        },
    ));

    let inbound_traceparent = format!("00-{EXPECTED_TRACE_ID}-00f067aa0ba902b7-01");
    let response = client
        .get(format!("http://{gateway_addr}/proxy"))
        .header("traceparent", &inbound_traceparent)
        .send()
        .await
        .expect("send request to gateway");

    assert_eq!(response.status(), StatusCode::OK);
    let echoed = response.text().await.expect("read body");

    let recorded = captured
        .lock()
        .await
        .clone()
        .expect("upstream should receive traceparent");
    assert_eq!(recorded, echoed);
    assert!(
        recorded.starts_with(&format!("00-{EXPECTED_TRACE_ID}-")),
        "expected trace_id {EXPECTED_TRACE_ID}, got {recorded}"
    );
    assert_eq!(recorded.split('-').count(), 4);

    gateway_tx.send(()).expect("stop gateway");
    upstream_tx.send(()).expect("stop upstream");
    gateway_task
        .await
        .expect("join gateway")
        .expect("gateway ok");
    upstream_task
        .await
        .expect("join upstream")
        .expect("upstream ok");
}
