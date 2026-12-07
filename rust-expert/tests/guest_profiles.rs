use std::{num::NonZeroU32, path::Path};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
    response::Response,
};
use guest_profiles::{
    application::{Repository, RepositoryError},
    domain::{Profile, ProfileId, SessionToken, Username},
    http::{CookiePolicy, router},
    storage::SqliteRepository,
};
use serde_json::{Value, json};
use sqlx::{ConnectOptions, SqliteConnection, sqlite::SqliteConnectOptions};
use tempfile::TempDir;
use tower::ServiceExt;
use uuid::Uuid;

const DAY: NonZeroU32 = NonZeroU32::new(86_400).unwrap();
const CONNECTIONS: NonZeroU32 = NonZeroU32::new(4).unwrap();

async fn repository(path: &Path) -> SqliteRepository {
    SqliteRepository::open(path, CONNECTIONS, DAY)
        .await
        .unwrap()
}

async fn app() -> (TempDir, Router) {
    let dir = tempfile::tempdir().unwrap();
    let repository = repository(&dir.path().join("profiles.sqlite3")).await;
    (
        dir,
        router(repository, CookiePolicy::new(true, Some(DAY.get()))),
    )
}

async fn request(app: &Router, path: &str, cookie: Option<&str>) -> Response {
    let mut request = Request::builder().uri(path);
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    app.clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap()
}

async fn body(response: Response) -> Value {
    let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

async fn assert_error(response: Response, status: StatusCode, code: &str) {
    assert_eq!(response.status(), status);
    assert_eq!(body(response).await, json!({ "error": code }));
}

async fn init(app: &Router) -> (String, Value) {
    let response = request(app, "/init", None).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    let cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
    let (credential, attributes) = cookie.split_once("; ").unwrap();
    assert!(credential.starts_with("__Host-guest_session="));
    for attribute in [
        "Path=/",
        "HttpOnly",
        "SameSite=Strict",
        "Secure",
        "Max-Age=86400",
    ] {
        assert!(attributes.split("; ").any(|value| value == attribute));
    }
    (credential.to_owned(), body(response).await)
}

#[tokio::test]
async fn creates_reads_renames_and_persists_a_profile() {
    let (dir, app) = app().await;
    let (cookie, created) = init(&app).await;
    let id = Uuid::parse_str(created["id"].as_str().unwrap()).unwrap();
    assert_eq!(id.get_version_num(), 7);
    assert!(Username::parse(created["username"].as_str().unwrap()).is_ok());

    let read = request(&app, "/profile", Some(&cookie)).await;
    assert_eq!(read.status(), StatusCode::OK);
    assert_eq!(body(read).await, created);

    let rename = request(
        &app,
        "/profile/change-username?username=New.Name_123",
        Some(&cookie),
    )
    .await;
    assert_eq!(rename.status(), StatusCode::OK);
    let updated = json!({ "id": id, "username": "New.Name_123" });
    assert_eq!(body(rename).await, updated);
    drop(app);

    let reopened = repository(&dir.path().join("profiles.sqlite3")).await;
    let app = router(reopened, CookiePolicy::new(true, Some(DAY.get())));
    assert_eq!(
        body(request(&app, "/profile", Some(&cookie)).await).await,
        updated
    );
}

#[tokio::test]
async fn invalid_names_leave_the_profile_unchanged() {
    let (_dir, app) = app().await;
    let (cookie, created) = init(&app).await;
    let long_name = "a".repeat(31);
    for query in [
        String::new(),
        "username=short".into(),
        "username=bad-name".into(),
        "username=%D0%B8%D0%BC%D1%8F123".into(),
        "username=valid1&username=valid2".into(),
        format!("username={long_name}"),
    ] {
        assert_error(
            request(
                &app,
                &format!("/profile/change-username?{query}"),
                Some(&cookie),
            )
            .await,
            StatusCode::BAD_REQUEST,
            "invalid_username",
        )
        .await;
    }
    assert_eq!(
        body(request(&app, "/profile", Some(&cookie)).await).await,
        created
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn concurrent_rename_has_one_winner_and_case_is_significant() {
    let (_dir, app) = app().await;
    let (first, original_first) = init(&app).await;
    let (second, original_second) = init(&app).await;
    assert_ne!(original_first["id"], original_second["id"]);
    assert_ne!(original_first["username"], original_second["username"]);
    let target = "/profile/change-username?username=Shared_Name";
    let (left, right) = tokio::join!(
        request(&app, target, Some(&first)),
        request(&app, target, Some(&second)),
    );
    let (winner, success, loser, conflict, original_loser) = if left.status() == StatusCode::OK {
        (first, left, second, right, original_second)
    } else {
        (second, right, first, left, original_first)
    };
    assert_eq!(success.status(), StatusCode::OK);
    assert_eq!(body(success).await["username"], "Shared_Name");
    assert_error(conflict, StatusCode::CONFLICT, "username_taken").await;
    assert_eq!(
        body(request(&app, "/profile", Some(&loser)).await).await,
        original_loser
    );
    assert_eq!(
        request(&app, target, Some(&winner)).await.status(),
        StatusCode::OK
    );
    let rename = request(
        &app,
        "/profile/change-username?username=shared_name",
        Some(&loser),
    )
    .await;
    assert_eq!(rename.status(), StatusCode::OK);
    assert_eq!(body(rename).await["username"], "shared_name");
}

#[tokio::test]
async fn rejects_missing_invalid_duplicate_and_expired_credentials() {
    let (dir, app) = app().await;
    let (cookie, _) = init(&app).await;
    let forged = format!(
        "__Host-guest_session={}",
        SessionToken::generate().unwrap().encode()
    );
    let duplicate = format!("{cookie}; {cookie}");
    for credential in [
        None,
        Some("__Host-guest_session=broken"),
        Some(&forged),
        Some(&duplicate),
    ] {
        for route in ["/profile", "/profile/change-username?username=valid1"] {
            assert_error(
                request(&app, route, credential).await,
                StatusCode::UNAUTHORIZED,
                "invalid_session",
            )
            .await;
        }
    }

    let mut db = connection(&dir).await;
    sqlx::query("UPDATE sessions SET expires_at = unixepoch()")
        .execute(&mut db)
        .await
        .unwrap();
    for route in ["/profile", "/profile/change-username?username=valid1"] {
        assert_error(
            request(&app, route, Some(&cookie)).await,
            StatusCode::UNAUTHORIZED,
            "invalid_session",
        )
        .await;
    }
}

#[tokio::test]
async fn implicit_head_and_browser_prefetch_cannot_create_or_rename_profiles() {
    let (dir, app) = app().await;
    let (cookie, created) = init(&app).await;
    for route in ["/init", "/profile/change-username?username=valid1"] {
        let head = Request::head(route)
            .header(header::COOKIE, &cookie)
            .body(Body::empty())
            .unwrap();
        let response = app.clone().oneshot(head).await.unwrap();
        assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(response.headers()[header::ALLOW], "GET");
        assert!(!response.headers().contains_key(header::SET_COOKIE));
        for (name, value) in [
            ("sec-fetch-site", "cross-site"),
            ("sec-purpose", "prefetch"),
        ] {
            let get = Request::get(route)
                .header(header::COOKIE, &cookie)
                .header(name, value)
                .body(Body::empty())
                .unwrap();
            assert_error(
                app.clone().oneshot(get).await.unwrap(),
                StatusCode::FORBIDDEN,
                "forbidden",
            )
            .await;
        }
    }
    assert_eq!(
        body(request(&app, "/profile", Some(&cookie)).await).await,
        created
    );
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM profiles")
        .fetch_one(&mut connection(&dir).await)
        .await
        .unwrap();
    assert_eq!(count, 1);
    assert_error(
        request(&app, "/unknown", None).await,
        StatusCode::NOT_FOUND,
        "not_found",
    )
    .await;
}

#[tokio::test]
async fn rolls_back_profile_when_session_insert_fails() {
    let dir = tempfile::tempdir().unwrap();
    let repository = repository(&dir.path().join("profiles.sqlite3")).await;
    let session = SessionToken::generate().unwrap().digest();
    let first = Profile::new(
        ProfileId::generate(),
        Username::parse("first_name").unwrap(),
    );
    let second = Profile::new(
        ProfileId::generate(),
        Username::parse("second_name").unwrap(),
    );
    repository.create_guest(&first, session).await.unwrap();
    assert!(matches!(
        repository.create_guest(&second, session).await,
        Err(RepositoryError::Unexpected(_))
    ));

    let mut db = connection(&dir).await;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM profiles")
        .fetch_one(&mut db)
        .await
        .unwrap();
    assert_eq!(count, 1);
    assert_eq!(
        repository.find_profile_for_session(session).await.unwrap(),
        first
    );
}

async fn connection(dir: &TempDir) -> SqliteConnection {
    SqliteConnectOptions::new()
        .filename(dir.path().join("profiles.sqlite3"))
        .connect()
        .await
        .unwrap()
}
