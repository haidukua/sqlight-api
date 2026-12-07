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
    application::{self, ProfileError, SessionToken},
    domain::Profile,
    sqlite::{ProfileRepository, RepositoryError},
};

const SESSION_COOKIE: &str = "session_id";

#[derive(Clone)]
struct AppState {
    repository: ProfileRepository,
    secure_cookie: bool,
}

pub(crate) fn router(repository: ProfileRepository, secure_cookie: bool) -> Router {
    Router::new()
        .route("/init", get(init).head(method_not_allowed))
        .route("/profile", get(get_profile).head(method_not_allowed))
        .route(
            "/profile/change-username",
            get(change_username).head(method_not_allowed),
        )
        .fallback(not_found)
        .method_not_allowed_fallback(method_not_allowed)
        .layer(middleware::map_response(no_store))
        .with_state(AppState {
            repository,
            secure_cookie,
        })
}

#[derive(Serialize)]
struct ProfileResponse {
    id: String,
    username: String,
}

impl From<Profile> for ProfileResponse {
    fn from(profile: Profile) -> Self {
        Self {
            id: profile.id().to_string(),
            username: profile.username().as_str().to_owned(),
        }
    }
}

#[derive(Deserialize)]
struct ChangeUsernameQuery {
    username: String,
}

async fn init(State(state): State<AppState>) -> Result<Response, ProfileError> {
    let (profile, token) = application::create_guest(&state.repository).await?;
    let secure = if state.secure_cookie { "; Secure" } else { "" };
    let cookie = format!(
        "{SESSION_COOKIE}={}; Path=/; HttpOnly; SameSite=Strict{secure}",
        token.to_hex()
    );

    Ok((
        StatusCode::CREATED,
        [(header::SET_COOKIE, cookie)],
        Json(ProfileResponse::from(profile)),
    )
        .into_response())
}

async fn get_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ProfileResponse>, ProfileError> {
    let token = session_token(&headers)?;
    let profile = application::get_profile(&state.repository, &token).await?;
    Ok(Json(profile.into()))
}

async fn change_username(
    State(state): State<AppState>,
    headers: HeaderMap,
    query: Result<Query<ChangeUsernameQuery>, QueryRejection>,
) -> Result<Json<ProfileResponse>, ProfileError> {
    let token = session_token(&headers)?;
    let username = query.ok().map(|Query(query)| query.username);
    let profile = application::change_username(&state.repository, &token, username).await?;
    Ok(Json(profile.into()))
}

fn session_token(headers: &HeaderMap) -> Result<SessionToken, ProfileError> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|header| header.to_str().ok())
        .flat_map(|header| header.split(';'))
        .filter_map(|cookie| cookie.trim().split_once('='))
        .find(|(name, _)| *name == SESSION_COOKIE)
        .and_then(|(_, value)| SessionToken::from_hex(value))
        .ok_or(ProfileError::InvalidSession)
}

async fn no_store(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

#[derive(Serialize)]
struct ErrorResponse<'a> {
    error: &'a str,
}

fn error_response(status: StatusCode, error: &str) -> Response {
    (status, Json(ErrorResponse { error })).into_response()
}

async fn not_found() -> Response {
    error_response(StatusCode::NOT_FOUND, "Not found")
}

async fn method_not_allowed() -> Response {
    let mut response = error_response(StatusCode::METHOD_NOT_ALLOWED, "Method not allowed");
    response
        .headers_mut()
        .insert(header::ALLOW, HeaderValue::from_static("GET"));
    response
}

impl IntoResponse for ProfileError {
    fn into_response(self) -> Response {
        let status = match &self {
            Self::InvalidUsername(_) => StatusCode::BAD_REQUEST,
            Self::InvalidSession => StatusCode::UNAUTHORIZED,
            Self::Storage(RepositoryError::UsernameTaken) => StatusCode::CONFLICT,
            _ => {
                eprintln!("{self}");
                return error_response(StatusCode::INTERNAL_SERVER_ERROR, "Internal server error");
            }
        };

        error_response(status, &self.to_string())
    }
}
