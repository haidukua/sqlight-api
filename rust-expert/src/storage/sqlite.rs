use std::{io, num::NonZeroU32, path::Path, time::Duration};

use sqlx::{
    ConnectOptions, SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};

use crate::{
    application::{Repository, RepositoryError},
    domain::{Profile, ProfileId, SessionDigest, Username},
};

pub struct SqliteRepository {
    pool: SqlitePool,
    session_ttl: NonZeroU32,
}

#[derive(Debug, thiserror::Error)]
pub enum SqliteOpenError {
    #[error("could not connect to SQLite")]
    Connect(#[from] sqlx::Error),
    #[error("could not apply SQLite migrations")]
    Migrate(#[from] sqlx::migrate::MigrateError),
}

impl SqliteRepository {
    pub async fn open(
        path: &Path,
        max_connections: NonZeroU32,
        session_ttl: NonZeroU32,
    ) -> Result<Self, SqliteOpenError> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Full)
            .busy_timeout(Duration::from_secs(3))
            .disable_statement_logging();

        let pool = SqlitePoolOptions::new()
            .max_connections(max_connections.get())
            .acquire_timeout(Duration::from_secs(5))
            .connect_with(options)
            .await?;
        // SQLx does not lock SQLite across the migration check and apply sequence.
        let mut migration = pool.begin_with("BEGIN IMMEDIATE").await?;
        sqlx::migrate!().run(&mut *migration).await?;
        migration.commit().await?;
        Ok(Self { pool, session_ttl })
    }
}

impl Repository for SqliteRepository {
    async fn create_guest(
        &self,
        profile: &Profile,
        session: SessionDigest,
    ) -> Result<(), RepositoryError> {
        let mut transaction = self.pool.begin().await.map_err(database_error)?;
        let inserted = sqlx::query(
            "INSERT INTO profiles (id, username) VALUES (?, ?)
             ON CONFLICT(username) DO NOTHING",
        )
        .bind(profile.id().as_bytes().as_slice())
        .bind(profile.username().as_str())
        .execute(&mut *transaction)
        .await
        .map_err(database_error)?;

        if inserted.rows_affected() == 0 {
            transaction.rollback().await.map_err(database_error)?;
            return Err(RepositoryError::UsernameTaken);
        }

        sqlx::query(
            "INSERT INTO sessions (token_digest, profile_id, expires_at)
             VALUES (?, ?, unixepoch() + ?)",
        )
        .bind(session.as_bytes())
        .bind(profile.id().as_bytes().as_slice())
        .bind(i64::from(self.session_ttl.get()))
        .execute(&mut *transaction)
        .await
        .map_err(database_error)?;

        transaction.commit().await.map_err(database_error)
    }

    async fn find_profile_for_session(
        &self,
        session: SessionDigest,
    ) -> Result<Profile, RepositoryError> {
        let (id, username) = sqlx::query_as::<_, (Vec<u8>, String)>(
            "SELECT p.id, p.username
             FROM sessions AS s JOIN profiles AS p ON p.id = s.profile_id
             WHERE s.token_digest = ? AND s.expires_at > unixepoch()",
        )
        .bind(session.as_bytes())
        .fetch_optional(&self.pool)
        .await
        .map_err(database_error)?
        .ok_or(RepositoryError::InvalidSession)?;

        let id = id
            .try_into()
            .ok()
            .and_then(ProfileId::from_bytes)
            .ok_or_else(|| {
                RepositoryError::Unexpected(Box::new(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "stored profile ID is invalid",
                )))
            })?;
        let username = Username::parse(&username)
            .map_err(|error| RepositoryError::Unexpected(Box::new(error)))?;
        Ok(Profile::new(id, username))
    }

    async fn save_username_for_session(
        &self,
        session: SessionDigest,
        profile: &Profile,
    ) -> Result<(), RepositoryError> {
        let updated = sqlx::query(
            "UPDATE profiles SET username = ?
             WHERE id = ? AND id = (
                 SELECT profile_id FROM sessions
                 WHERE token_digest = ? AND expires_at > unixepoch()
             )",
        )
        .bind(profile.username().as_str())
        .bind(profile.id().as_bytes().as_slice())
        .bind(session.as_bytes())
        .execute(&self.pool)
        .await
        .map_err(|error| match &error {
            sqlx::Error::Database(cause) if cause.is_unique_violation() => {
                RepositoryError::UsernameTaken
            }
            _ => database_error(error),
        })?;

        if updated.rows_affected() == 0 {
            return Err(RepositoryError::InvalidSession);
        }
        Ok(())
    }
}

fn database_error(error: sqlx::Error) -> RepositoryError {
    let temporary = match &error {
        sqlx::Error::PoolTimedOut | sqlx::Error::PoolClosed => true,
        sqlx::Error::Database(cause) => cause
            .code()
            .and_then(|code| code.parse::<u32>().ok())
            .is_some_and(|code| matches!(code & 0xff, 5 | 6)), // SQLITE_BUSY / SQLITE_LOCKED
        _ => false,
    };
    if temporary {
        RepositoryError::Unavailable(Box::new(error))
    } else {
        RepositoryError::Unexpected(Box::new(error))
    }
}
