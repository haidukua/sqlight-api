use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Query, State, rejection::QueryRejection},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware,
    response::{IntoResponse, Response},
    routing::get,
};
use serde::{Deserialize, Serialize};

use crate::{
    application::{self, ApplicationError, Repository, RepositoryError},
    domain::{Profile, SessionToken},
};

#[derive(Clone, Copy)]
pub struct CookiePolicy {
    secure: bool,
    max_age_seconds: Option<u32>,
}

impl CookiePolicy {
    pub fn new(secure: bool, max_age_seconds: Option<u32>) -> Self {
        Self {
            secure,
            max_age_seconds,
        }
    }

    fn name(self) -> &'static str {
        if self.secure {
            "__Host-guest_session"
        } else {
            "guest_session"
        }
    }

    fn issue(self, token: &SessionToken) -> HeaderValue {
        let mut cookie = format!(
            "{}={}; Path=/; HttpOnly; SameSite=Strict",
            self.name(),
            token.encode()
        );
        if self.secure {
            cookie.push_str("; Secure");
        }
        if let Some(max_age) = self.max_age_seconds {
            use std::fmt::Write as _;
            write!(cookie, "; Max-Age={max_age}").expect("writing to a String is infallible");
        }
        let mut value = HeaderValue::try_from(cookie).expect("session cookie is ASCII");
        value.set_sensitive(true);
        value
    }

    fn read(self, headers: &HeaderMap) -> Result<SessionToken, ApiError> {
        let mut token = None;
        for header in headers.get_all(header::COOKIE) {
            for pair in header
                .to_str()
                .map_err(|_| ApiError::InvalidSession)?
                .split(';')
            {
                let Some((name, value)) = pair.trim().split_once('=') else {
                    continue;
                };
                if name == self.name() {
                    if token.is_some() {
                        return Err(ApiError::InvalidSession);
                    }
                    token = Some(SessionToken::parse(value).ok_or(ApiError::InvalidSession)?);
                }
            }
        }
        token.ok_or(ApiError::InvalidSession)
    }
}

struct AppState<R> {
    repository: R,
    cookies: CookiePolicy,
}

pub fn router<R: Repository>(repository: R, cookies: CookiePolicy) -> Router {
    Router::new()
        .route("/init", get(init::<R>).head(get_only).fallback(get_only))
        .route("/profile", get(profile::<R>).fallback(get_or_head))
        .route(
            "/profile/change-username",
            get(change_username::<R>).head(get_only).fallback(get_only),
        )
        .fallback(|| async { ApiError::NotFound })
        .layer(middleware::map_response(response_headers))
        .with_state(Arc::new(AppState {
            repository,
            cookies,
        }))
}

async fn init<R: Repository>(
    State(state): State<Arc<AppState<R>>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    allow_mutation(&headers)?;
    let guest = application::create_guest(&state.repository).await?;
    let mut response =
        (StatusCode::CREATED, Json(ProfileBody::from(&guest.profile))).into_response();
    response
        .headers_mut()
        .insert(header::SET_COOKIE, state.cookies.issue(&guest.session));
    Ok(response)
}

async fn profile<R: Repository>(
    State(state): State<Arc<AppState<R>>>,
    headers: HeaderMap,
) -> Result<Json<ProfileBody>, ApiError> {
    let session = state.cookies.read(&headers)?;
    let profile = application::read_profile(&state.repository, &session).await?;
    Ok(Json(ProfileBody::from(&profile)))
}

#[derive(Deserialize)]
struct RenameQuery {
    username: String,
}

async fn change_username<R: Repository>(
    State(state): State<Arc<AppState<R>>>,
    headers: HeaderMap,
    query: Result<Query<RenameQuery>, QueryRejection>,
) -> Result<Json<ProfileBody>, ApiError> {
    let session = state.cookies.read(&headers)?;
    allow_mutation(&headers)?;
    let username = query.as_ref().map_or("", |query| query.username.as_str());
    let profile = application::change_username(&state.repository, &session, username).await?;
    Ok(Json(ProfileBody::from(&profile)))
}

fn allow_mutation(headers: &HeaderMap) -> Result<(), ApiError> {
    // Modern browsers set these headers. CLI clients can omit them.
    let foreign_context = headers
        .get_all("sec-fetch-site")
        .iter()
        .any(|value| !matches!(value.as_bytes(), b"same-origin" | b"none"));
    if foreign_context || headers.contains_key("sec-purpose") || headers.contains_key("purpose") {
        return Err(ApiError::Forbidden);
    }
    Ok(())
}

async fn response_headers(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    response
}

async fn get_only() -> impl IntoResponse {
    ([(header::ALLOW, "GET")], ApiError::MethodNotAllowed)
}

async fn get_or_head() -> impl IntoResponse {
    ([(header::ALLOW, "GET, HEAD")], ApiError::MethodNotAllowed)
}

#[derive(Serialize)]
struct ProfileBody {
    id: uuid::Uuid,
    username: String,
}

impl From<&Profile> for ProfileBody {
    fn from(profile: &Profile) -> Self {
        Self {
            id: profile.id().as_uuid(),
            username: profile.username().as_str().to_owned(),
        }
    }
}

#[derive(Serialize)]
struct ErrorBody {
    error: &'static str,
}

enum ApiError {
    InvalidUsername,
    InvalidSession,
    UsernameTaken,
    Forbidden,
    NotFound,
    MethodNotAllowed,
    Unavailable,
    Internal,
}

impl From<ApplicationError> for ApiError {
    fn from(error: ApplicationError) -> Self {
        match error {
            ApplicationError::InvalidUsername(_) => Self::InvalidUsername,
            ApplicationError::Repository(RepositoryError::InvalidSession) => Self::InvalidSession,
            ApplicationError::Repository(RepositoryError::UsernameTaken) => Self::UsernameTaken,
            ApplicationError::Repository(RepositoryError::Unavailable(_))
            | ApplicationError::GuestNameExhausted => {
                tracing::warn!(error = ?error, "request could not be completed");
                Self::Unavailable
            }
            error => {
                tracing::error!(error = ?error, "request failed");
                Self::Internal
            }
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, error) = match self {
            Self::InvalidUsername => (StatusCode::BAD_REQUEST, "invalid_username"),
            Self::InvalidSession => (StatusCode::UNAUTHORIZED, "invalid_session"),
            Self::UsernameTaken => (StatusCode::CONFLICT, "username_taken"),
            Self::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
            Self::NotFound => (StatusCode::NOT_FOUND, "not_found"),
            Self::MethodNotAllowed => (StatusCode::METHOD_NOT_ALLOWED, "method_not_allowed"),
            Self::Unavailable => (StatusCode::SERVICE_UNAVAILABLE, "service_unavailable"),
            Self::Internal => (StatusCode::INTERNAL_SERVER_ERROR, "internal_error"),
        };
        (status, Json(ErrorBody { error })).into_response()
    }
}
