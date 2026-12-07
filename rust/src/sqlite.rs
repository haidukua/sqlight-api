use std::{path::Path, time::Duration};

use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};

use crate::domain::{Profile, UserId, Username};

#[derive(Clone)]
pub(crate) struct ProfileRepository {
    pool: SqlitePool,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum RepositoryError {
    #[error("Username is already taken")]
    UsernameTaken,
    #[error("Stored profile is invalid")]
    InvalidProfile,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl ProfileRepository {
    pub(crate) async fn open(path: &Path) -> Result<Self, sqlx::Error> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true)
            .busy_timeout(Duration::from_secs(5));
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await?;
        sqlx::raw_sql(include_str!("schema.sql"))
            .execute(&pool)
            .await?;
        Ok(Self { pool })
    }

    pub(crate) async fn create_guest(
        &self,
        profile: &Profile,
        token_hash: &[u8; 32],
    ) -> Result<(), RepositoryError> {
        let mut transaction = self.pool.begin().await?;
        let inserted = sqlx::query(
            "INSERT INTO profiles (id, username) VALUES (?, ?)
             ON CONFLICT(username) DO NOTHING",
        )
        .bind(profile.id().as_bytes().as_slice())
        .bind(profile.username().as_str())
        .execute(&mut *transaction)
        .await?;

        if inserted.rows_affected() == 0 {
            return Err(RepositoryError::UsernameTaken);
        }

        sqlx::query("INSERT INTO sessions (token_hash, profile_id) VALUES (?, ?)")
            .bind(token_hash.as_slice())
            .bind(profile.id().as_bytes().as_slice())
            .execute(&mut *transaction)
            .await?;

        transaction.commit().await?;
        Ok(())
    }

    pub(crate) async fn find_by_session(
        &self,
        token_hash: &[u8; 32],
    ) -> Result<Option<Profile>, RepositoryError> {
        let row: Option<(Vec<u8>, String)> = sqlx::query_as(
            "SELECT profiles.id, profiles.username
             FROM sessions JOIN profiles ON profiles.id = sessions.profile_id
             WHERE sessions.token_hash = ?",
        )
        .bind(token_hash.as_slice())
        .fetch_optional(&self.pool)
        .await?;

        let Some((id, username)) = row else {
            return Ok(None);
        };
        let id = UserId::from_bytes(&id).ok_or(RepositoryError::InvalidProfile)?;
        let username = Username::parse(username).map_err(|_| RepositoryError::InvalidProfile)?;
        Ok(Some(Profile::new(id, username)))
    }

    pub(crate) async fn update_username(&self, profile: &Profile) -> Result<(), RepositoryError> {
        let result = sqlx::query("UPDATE profiles SET username = ? WHERE id = ?")
            .bind(profile.username().as_str())
            .bind(profile.id().as_bytes().as_slice())
            .execute(&self.pool)
            .await;

        match result {
            Ok(result) if result.rows_affected() == 1 => Ok(()),
            Ok(_) => Err(sqlx::Error::RowNotFound.into()),
            Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
                Err(RepositoryError::UsernameTaken)
            }
            Err(error) => Err(error.into()),
        }
    }
}
