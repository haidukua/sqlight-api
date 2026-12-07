mod application;
mod domain;
mod http;
mod sqlite;

use std::{env, error::Error, path::PathBuf};

use tokio::net::TcpListener;

use crate::sqlite::ProfileRepository;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let address = env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".into());
    let database =
        PathBuf::from(env::var_os("DATABASE_PATH").unwrap_or_else(|| "app.sqlite".into()));
    let secure_cookie = env::var("SECURE_COOKIE").as_deref() == Ok("1");
    let repository = ProfileRepository::open(&database).await?;
    let listener = TcpListener::bind(address).await?;

    eprintln!("Listening on {}", listener.local_addr()?);
    axum::serve(listener, http::router(repository, secure_cookie)).await?;
    Ok(())
}
