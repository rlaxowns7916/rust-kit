//! Standard HTTP response envelope and business/system error mapping.
//!
//! Follows the response-code band convention:
//! - `0000`: success
//! - `1xxx`..`8xxx`: service-specific domain codes (owned by each application)
//! - `9xxx`: shared system/protocol codes (owned by `rust-kit`, see [`SystemCode`])

use axum::Json;
use axum::response::{IntoResponse, Response};
use http::StatusCode;
use serde::Serialize;

/// Response code indicating a successful request.
pub const SUCCESS_CODE: &str = "0000";

/// Default message paired with [`SUCCESS_CODE`].
pub const SUCCESS_MESSAGE: &str = "성공";

/// Shared system/protocol error codes (`9xxx` band).
///
/// Domain-specific error codes (`1xxx`..`8xxx`) belong in each service crate
/// so generic placeholders never leak into shared infrastructure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemCode {
    /// Malformed request or validation failure (`9001`).
    InvalidRequest,
    /// Requested resource or route was not found (`9002`).
    ResourceNotFound,
    /// HTTP method is not allowed for the target route (`9003`).
    MethodNotAllowed,
    /// Request `Content-Type` is unsupported (`9004`).
    UnsupportedMediaType,
    /// Unexpected internal or infrastructure failure (`9999`).
    SystemError,
}

impl SystemCode {
    /// Returns the wire error code string.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidRequest => "9001",
            Self::ResourceNotFound => "9002",
            Self::MethodNotAllowed => "9003",
            Self::UnsupportedMediaType => "9004",
            Self::SystemError => "9999",
        }
    }

    /// Returns the client-safe default error message.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::InvalidRequest => "요청 형식이 올바르지 않습니다",
            Self::ResourceNotFound => "요청한 리소스를 찾을 수 없습니다",
            Self::MethodNotAllowed => "지원하지 않는 요청 메서드입니다",
            Self::UnsupportedMediaType => "지원하지 않는 미디어 타입입니다",
            Self::SystemError => "시스템 오류가 발생했습니다",
        }
    }

    /// Maps a standard HTTP status code into the corresponding [`SystemCode`].
    #[must_use]
    pub fn from_status(status: StatusCode) -> Self {
        if status.is_server_error() {
            Self::SystemError
        } else {
            match status {
                StatusCode::NOT_FOUND => Self::ResourceNotFound,
                StatusCode::METHOD_NOT_ALLOWED => Self::MethodNotAllowed,
                StatusCode::UNSUPPORTED_MEDIA_TYPE => Self::UnsupportedMediaType,
                _ => Self::InvalidRequest,
            }
        }
    }
}

/// Uniform JSON response envelope (`code`, `message`, `data`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ApiResponse<T> {
    /// Machine-readable response code (`"0000"` for success).
    pub code: String,
    /// Human-readable message suitable for clients.
    pub message: String,
    /// Payload for successful responses; `None` on errors.
    pub data: Option<T>,
}

impl<T> ApiResponse<T> {
    /// Creates a success response carrying optional payload `data`.
    #[must_use]
    pub fn success(data: Option<T>) -> Self {
        Self {
            code: String::from(SUCCESS_CODE),
            message: String::from(SUCCESS_MESSAGE),
            data,
        }
    }
}

impl ApiResponse<()> {
    /// Creates an error response with `data: None`.
    #[must_use]
    pub fn error(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            data: None,
        }
    }

    /// Creates an error response from a shared [`SystemCode`].
    #[must_use]
    pub fn system_error(system_code: SystemCode) -> Self {
        Self::error(system_code.code(), system_code.message())
    }
}

/// Boundary error type separating caller-actionable failures from internal errors.
///
/// - [`Self::Business`]: logged at `WARN` without internal stack details;
///   exposes its `code` and `message` to clients.
/// - [`Self::System`]: logged at `ERROR` with internal `code` and `detail`;
///   always responds with HTTP `500` and [`SystemCode::SystemError`] (`"9999"`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    /// Expected domain or request failure the caller can correct.
    Business {
        /// HTTP status code (typically `4xx`).
        status: StatusCode,
        /// Domain or protocol code (for example `"1001"` or `"9001"`).
        code: String,
        /// Client-facing message.
        message: String,
    },
    /// Internal, infrastructure, or unexpected failure concealed from clients.
    System {
        /// Internal code recorded in logs only.
        code: String,
        /// Internal diagnostic detail recorded in logs only.
        detail: String,
    },
}

impl ApiError {
    /// Constructs a `400 Bad Request` business error.
    #[must_use]
    pub fn business(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Business {
            status: StatusCode::BAD_REQUEST,
            code: code.into(),
            message: message.into(),
        }
    }

    /// Constructs a business error with an explicit HTTP status code.
    #[must_use]
    pub fn business_with_status(
        status: StatusCode,
        code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self::Business {
            status,
            code: code.into(),
            message: message.into(),
        }
    }

    /// Constructs a business error from a shared [`SystemCode`].
    #[must_use]
    pub fn from_system_code(status: StatusCode, system_code: SystemCode) -> Self {
        Self::business_with_status(status, system_code.code(), system_code.message())
    }

    /// Constructs an internal system error whose details are logged only.
    #[must_use]
    pub fn system(code: impl Into<String>, detail: impl Into<String>) -> Self {
        Self::System {
            code: code.into(),
            detail: detail.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        match self {
            Self::Business {
                status,
                code,
                message,
            } => {
                tracing::warn!(status = %status, code = %code, "business request error");
                (status, Json(ApiResponse::error(code, message))).into_response()
            }
            Self::System { code, detail } => {
                tracing::error!(code = %code, detail = %detail, "internal system error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ApiResponse::system_error(SystemCode::SystemError)),
                )
                    .into_response()
            }
        }
    }
}

#[cfg(test)]
#[expect(
    clippy::disallowed_macros,
    reason = "assertions are allowed in unit tests"
)]
mod tests {
    use super::*;
    use axum::body::to_bytes;

    #[test]
    fn success_response_uses_standard_envelope() {
        let envelope = ApiResponse::success(Some("hello"));
        let json = serde_json::to_value(&envelope).expect("serialize envelope");
        assert_eq!(json.get("code"), Some(&serde_json::json!("0000")));
        assert_eq!(json.get("data"), Some(&serde_json::json!("hello")));
    }

    #[tokio::test]
    async fn business_error_exposes_code_and_message() {
        let response = ApiError::business("1001", "사용자를 찾을 수 없습니다").into_response();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);

        let body = to_bytes(response.into_body(), 4096)
            .await
            .expect("read body");
        let json: serde_json::Value = serde_json::from_slice(&body).expect("parse json");
        assert_eq!(json.get("code"), Some(&serde_json::json!("1001")));
        assert_eq!(
            json.get("message"),
            Some(&serde_json::json!("사용자를 찾을 수 없습니다"))
        );
        assert_eq!(json.get("data"), Some(&serde_json::Value::Null));
    }

    #[tokio::test]
    async fn system_error_conceals_internal_details_as_9999() {
        let response = ApiError::system("DB_CONN_ERR", "password leak detail").into_response();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);

        let body = to_bytes(response.into_body(), 4096)
            .await
            .expect("read body");
        let json: serde_json::Value = serde_json::from_slice(&body).expect("parse json");
        assert_eq!(json.get("code"), Some(&serde_json::json!("9999")));
        assert_eq!(
            json.get("message"),
            Some(&serde_json::json!("시스템 오류가 발생했습니다"))
        );
        assert_eq!(json.get("data"), Some(&serde_json::Value::Null));
    }

    #[test]
    fn system_code_preserves_standard_4xx_mapping() {
        assert_eq!(
            SystemCode::from_status(StatusCode::NOT_FOUND),
            SystemCode::ResourceNotFound
        );
        assert_eq!(
            SystemCode::from_status(StatusCode::METHOD_NOT_ALLOWED),
            SystemCode::MethodNotAllowed
        );
        assert_eq!(
            SystemCode::from_status(StatusCode::UNSUPPORTED_MEDIA_TYPE),
            SystemCode::UnsupportedMediaType
        );
        assert_eq!(
            SystemCode::from_status(StatusCode::BAD_REQUEST),
            SystemCode::InvalidRequest
        );
        assert_eq!(
            SystemCode::from_status(StatusCode::BAD_GATEWAY),
            SystemCode::SystemError
        );
    }
}
