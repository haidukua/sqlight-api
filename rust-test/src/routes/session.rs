use actix_web::{http::header, HttpRequest};

use crate::session_id::SessionId;

use super::error::ApiError;

const COOKIE_NAME: &str = "session_id";

pub(super) fn from_request(request: &HttpRequest) -> Result<SessionId, ApiError> {
    let value = request
        .headers()
        .get_all(header::COOKIE)
        .filter_map(|header| header.to_str().ok())
        .flat_map(|header| header.split(';'))
        .filter_map(|cookie| cookie.trim().split_once('='))
        .find_map(|(name, value)| (name == COOKIE_NAME).then_some(value))
        .ok_or_else(ApiError::unauthorized)?;

    SessionId::parse_hex(value).map_err(|_| ApiError::unauthorized())
}

pub(super) fn set_cookie_header(session_id: &SessionId, request: &HttpRequest) -> String {
    // The value is lowercase hexadecimal, so it needs no cookie escaping.
    let mut header = format!(
        "{COOKIE_NAME}={}; Path=/; HttpOnly; SameSite=Strict",
        session_id.to_hex()
    );
    if request.connection_info().scheme() == "https" {
        header.push_str("; Secure");
    }
    header
}
