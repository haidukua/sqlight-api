use std::fmt;

use actix_web::{
    http::{header, StatusCode},
    middleware::{ErrorHandlerResponse, ErrorHandlers},
    HttpResponse, ResponseError,
};
use serde::Serialize;

use crate::{domain::username::InvalidUsername, use_cases::ProfileError};

#[derive(Serialize)]
struct ErrorBody {
    error: &'static str,
}

pub(crate) fn json_errors<B>() -> ErrorHandlers<B> {
    ErrorHandlers::new().default_handler(|response| {
        if response
            .response()
            .error()
            .and_then(|error| error.as_error::<ApiError>())
            .is_some()
        {
            return Ok(ErrorHandlerResponse::Response(
                response.map_into_left_body(),
            ));
        }

        let status = response.status();
        let message = status.canonical_reason().unwrap_or("Request failed");
        let body = ApiError(status, message).error_response().into_body();
        let response = response.map_body(|head, _| {
            head.headers.remove(header::CONTENT_LENGTH);
            head.headers.insert(
                header::CONTENT_TYPE,
                header::HeaderValue::from_static("application/json"),
            );
            body
        });
        Ok(ErrorHandlerResponse::Response(
            response.map_into_right_body(),
        ))
    })
}

#[derive(Debug)]
pub(super) struct ApiError(pub(super) StatusCode, pub(super) &'static str);

impl ApiError {
    pub(super) fn internal(error: impl fmt::Display) -> Self {
        eprintln!("Request failed: {error}");
        Self(StatusCode::INTERNAL_SERVER_ERROR, "Internal server error")
    }

    pub(super) fn unauthorized() -> Self {
        Self(StatusCode::UNAUTHORIZED, "Invalid or expired session")
    }
}

impl From<ProfileError> for ApiError {
    fn from(error: ProfileError) -> Self {
        match error {
            ProfileError::InvalidSession => Self::unauthorized(),
            ProfileError::InvalidUsername => {
                Self(StatusCode::BAD_REQUEST, InvalidUsername::MESSAGE)
            }
            ProfileError::UsernameTaken => Self(StatusCode::CONFLICT, "Username already taken"),
            ProfileError::Storage(error) => Self::internal(error),
            ProfileError::Randomness(error) => Self::internal(error),
        }
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.1)
    }
}

impl ResponseError for ApiError {
    fn status_code(&self) -> StatusCode {
        self.0
    }

    fn error_response(&self) -> HttpResponse {
        HttpResponse::build(self.status_code()).json(ErrorBody { error: self.1 })
    }
}
