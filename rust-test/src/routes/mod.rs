mod error;
mod profile;
mod session;

use actix_web::web;

pub(crate) use error::json_errors;

pub(crate) fn configure(config: &mut web::ServiceConfig) {
    config
        .app_data(web::QueryConfig::default().error_handler(|_, _| {
            error::ApiError(
                actix_web::http::StatusCode::BAD_REQUEST,
                "Invalid username query",
            )
            .into()
        }))
        .service(web::resource("/init").route(web::get().to(profile::init)))
        .service(
            web::resource("/profile/change-username")
                .route(web::get().to(profile::change_username)),
        )
        .service(web::resource("/profile").route(web::get().to(profile::profile)));
}
