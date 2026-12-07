use actix_web::{
    http::{header, StatusCode},
    web, HttpRequest, HttpResponse,
};
use serde::{Deserialize, Serialize};

use crate::{domain::user::User, use_cases, user_repository::UserRepository};

use super::{error::ApiError, session};

#[derive(Serialize)]
pub(super) struct Profile {
    id: String,
    username: String,
}

impl From<&User> for Profile {
    fn from(user: &User) -> Self {
        Self {
            id: user.id().to_string(),
            username: user.username().as_str().to_owned(),
        }
    }
}

#[derive(Serialize)]
struct InitResponse {
    profile: Profile,
}

pub(super) async fn init(
    users: web::Data<UserRepository>,
    request: HttpRequest,
) -> Result<HttpResponse, ApiError> {
    // A cross-site navigation must not replace the browser's current guest session.
    if request
        .headers()
        .get("sec-fetch-site")
        .is_some_and(|site| site == "cross-site")
    {
        return Err(ApiError(
            StatusCode::FORBIDDEN,
            "Cross-site session creation",
        ));
    }

    let initialized = use_cases::init_profile::execute(&users).await?;
    Ok(HttpResponse::Created()
        .insert_header((header::CACHE_CONTROL, "no-store"))
        .insert_header((
            header::SET_COOKIE,
            session::set_cookie_header(&initialized.session_id, &request),
        ))
        .json(InitResponse {
            profile: Profile::from(&initialized.user),
        }))
}

pub(super) async fn profile(
    users: web::Data<UserRepository>,
    request: HttpRequest,
) -> Result<HttpResponse, ApiError> {
    let session_id = session::from_request(&request)?;
    let user = use_cases::get_profile::execute(&users, &session_id).await?;
    Ok(profile_response(user))
}

#[derive(Deserialize)]
pub(super) struct ChangeUsernameQuery {
    username: String,
}

pub(super) async fn change_username(
    users: web::Data<UserRepository>,
    request: HttpRequest,
    input: web::Query<ChangeUsernameQuery>,
) -> Result<HttpResponse, ApiError> {
    let session_id = session::from_request(&request)?;
    let user =
        use_cases::change_username::execute(&users, &session_id, input.into_inner().username)
            .await?;
    Ok(profile_response(user))
}

fn profile_response(user: User) -> HttpResponse {
    HttpResponse::Ok()
        .insert_header((header::CACHE_CONTROL, "no-store"))
        .json(Profile::from(&user))
}
