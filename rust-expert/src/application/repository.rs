use std::{error::Error, future::Future};

use crate::domain::{Profile, SessionDigest};

#[derive(Debug, thiserror::Error)]
pub enum RepositoryError {
    #[error("username is taken")]
    UsernameTaken,
    #[error("session is missing or invalid")]
    InvalidSession,
    #[error("profile storage is temporarily unavailable")]
    Unavailable(#[source] Box<dyn Error + Send + Sync>),
    #[error("profile storage failed")]
    Unexpected(#[source] Box<dyn Error + Send + Sync>),
}

pub trait Repository: Send + Sync + 'static {
    /// Commits the profile and session together.
    fn create_guest(
        &self,
        profile: &Profile,
        session: SessionDigest,
    ) -> impl Future<Output = Result<(), RepositoryError>> + Send;

    fn find_profile_for_session(
        &self,
        session: SessionDigest,
    ) -> impl Future<Output = Result<Profile, RepositoryError>> + Send;

    /// Checks the session and its ownership again when writing the name.
    fn save_username_for_session(
        &self,
        session: SessionDigest,
        profile: &Profile,
    ) -> impl Future<Output = Result<(), RepositoryError>> + Send;
}
