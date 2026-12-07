#![forbid(unsafe_code)]

use std::{
    env::{self, VarError},
    error::Error,
    io,
    net::SocketAddr,
    num::NonZeroU32,
    path::PathBuf,
};

use guest_profiles::{
    http::{CookiePolicy, router},
    storage::SqliteRepository,
};
use tokio::{net::TcpListener, signal};

const SESSION_TTL: NonZeroU32 = NonZeroU32::new(30 * 24 * 60 * 60).unwrap();
const SQLITE_CONNECTIONS: NonZeroU32 = NonZeroU32::new(4).unwrap();

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    tracing_subscriber::fmt().try_init()?;

    let bind: SocketAddr = setting("APP_BIND", "127.0.0.1:3000")?
        .parse()
        .map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("invalid APP_BIND: {error}"),
            )
        })?;
    let database = PathBuf::from(
        env::var_os("APP_DATABASE_PATH").unwrap_or_else(|| "guest-profiles.sqlite3".into()),
    );
    if database.as_os_str().is_empty() {
        return Err(
            io::Error::new(io::ErrorKind::InvalidInput, "APP_DATABASE_PATH is empty").into(),
        );
    }
    let secure = setting("APP_COOKIE_SECURE", "true")?
        .parse::<bool>()
        .map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "APP_COOKIE_SECURE must be true or false",
            )
        })?;
    if !secure && !bind.ip().is_loopback() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "APP_COOKIE_SECURE=false requires a loopback APP_BIND",
        )
        .into());
    }

    let repository = SqliteRepository::open(&database, SQLITE_CONNECTIONS, SESSION_TTL).await?;
    let app = router(
        repository,
        CookiePolicy::new(secure, Some(SESSION_TTL.get())),
    );
    let listener = TcpListener::bind(bind).await?;
    tracing::info!(address = %listener.local_addr()?, "guest profile service started");

    #[cfg(unix)]
    let mut terminate = signal::unix::signal(signal::unix::SignalKind::terminate())?;
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            #[cfg(unix)]
            tokio::select! {
                _ = wait_for_ctrl_c() => {}
                _ = terminate.recv() => {}
            }
            #[cfg(not(unix))]
            wait_for_ctrl_c().await;
        })
        .await?;
    Ok(())
}

async fn wait_for_ctrl_c() {
    if let Err(error) = signal::ctrl_c().await {
        tracing::error!(%error, "could not wait for Ctrl-C");
    }
}

fn setting(name: &str, default: &str) -> Result<String, io::Error> {
    match env::var(name) {
        Ok(value) => Ok(value),
        Err(VarError::NotPresent) => Ok(default.to_owned()),
        Err(error) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("invalid {name}: {error}"),
        )),
    }
}
