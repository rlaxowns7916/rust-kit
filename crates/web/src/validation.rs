//! Request payload validation extractor integrated with [`ApiError`].
//!
//! Enabled via the additive `validation` Cargo feature.

use axum::Json;
use axum::extract::{FromRequest, Request};
use garde::Validate;
use http::StatusCode;
use serde::de::DeserializeOwned;

use crate::response::{ApiError, SystemCode};

/// Axum JSON extractor that validates deserialized payloads with [`garde`].
///
/// Deserialization rejections preserve their original HTTP status code and
/// matching [`SystemCode`] envelope. Validation failures return
/// `400 Bad Request` with [`SystemCode::InvalidRequest`] (`"9001"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidatedJson<T>(pub T);

impl<S, T> FromRequest<S> for ValidatedJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Validate<Context = ()> + Send,
{
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let Json(value) = Json::<T>::from_request(req, state)
            .await
            .map_err(|rejection| {
                let status = rejection.status();
                let system_code = SystemCode::from_status(status);
                ApiError::business_with_status(status, system_code.code(), rejection.body_text())
            })?;

        value.validate().map_err(|report| {
            ApiError::business_with_status(
                StatusCode::BAD_REQUEST,
                SystemCode::InvalidRequest.code(),
                report.to_string(),
            )
        })?;

        Ok(Self(value))
    }
}

#[cfg(test)]
#[expect(
    clippy::disallowed_macros,
    reason = "assertions are allowed in unit tests"
)]
mod tests {
    use super::*;
    use axum::Router;
    use axum::response::IntoResponse;
    use axum::routing::post;
    use serde::Deserialize;

    #[derive(Debug, Deserialize, Validate)]
    struct CreateUserRequest {
        #[garde(length(min = 2, max = 32))]
        name: String,
        #[garde(range(min = 1))]
        age: u32,
    }

    async fn create_user(
        ValidatedJson(payload): ValidatedJson<CreateUserRequest>,
    ) -> impl IntoResponse {
        (
            StatusCode::CREATED,
            Json(crate::ApiResponse::success(Some(payload.name))),
        )
    }

    fn test_router() -> Router {
        Router::new().route("/users", post(create_user))
    }

    async fn send_request(
        content_type: &str,
        body: &'static str,
    ) -> (StatusCode, serde_json::Value) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::{TcpListener, TcpStream};

        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind ephemeral port");
        let addr = listener.local_addr().expect("read local addr");
        let (tx, rx) = tokio::sync::oneshot::channel::<()>();
        let router = crate::base_router(&crate::ServerConfig::default(), test_router())
            .expect("valid base router");
        let server = tokio::spawn(crate::serve_with_shutdown(listener, router, async move {
            let _ = rx.await.ok();
        }));

        let mut stream = TcpStream::connect(addr).await.expect("connect to server");
        let raw_request = format!(
            "POST /users HTTP/1.1\r\nHost: localhost\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream
            .write_all(raw_request.as_bytes())
            .await
            .expect("send request");

        let mut raw_response = String::new();
        stream
            .read_to_string(&mut raw_response)
            .await
            .expect("read response");
        tx.send(()).expect("shutdown receiver should stay alive");
        let serve_result = server.await.expect("server task should join");
        assert!(serve_result.is_ok());

        let (head, response_body) = raw_response
            .split_once("\r\n\r\n")
            .expect("valid HTTP response");
        let status_code = head
            .split_whitespace()
            .nth(1)
            .expect("HTTP status code")
            .parse::<u16>()
            .expect("numeric status code");
        let status = StatusCode::from_u16(status_code).expect("valid StatusCode");
        let json = serde_json::from_str(response_body).expect("parse json body");
        (status, json)
    }

    #[tokio::test]
    async fn valid_payload_succeeds() {
        let (status, json) = send_request("application/json", r#"{"name":"kim","age":30}"#).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(json.get("code"), Some(&serde_json::json!("0000")));
        assert_eq!(json.get("data"), Some(&serde_json::json!("kim")));
    }

    #[tokio::test]
    async fn invalid_payload_returns_9001_envelope() {
        let (status, json) = send_request("application/json", r#"{"name":"a","age":0}"#).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(json.get("code"), Some(&serde_json::json!("9001")));
        assert_eq!(json.get("data"), Some(&serde_json::Value::Null));
    }

    #[tokio::test]
    async fn unsupported_media_type_preserves_415_and_9004() {
        let (status, json) = send_request("text/plain", "hello").await;
        assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
        assert_eq!(json.get("code"), Some(&serde_json::json!("9004")));
    }
}
