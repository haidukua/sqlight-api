use rand::{RngCore, rngs::OsRng};
use sha2::{Digest, Sha256};

use crate::{
    domain::{InvalidUsername, Profile, UserId, Username},
    sqlite::{ProfileRepository, RepositoryError},
};

pub(crate) struct SessionToken([u8; 32]);

impl SessionToken {
    fn generate() -> Result<Self, rand::Error> {
        let mut bytes = [0; 32];
        OsRng.try_fill_bytes(&mut bytes)?;
        Ok(Self(bytes))
    }

    pub(crate) fn from_hex(value: &str) -> Option<Self> {
        let mut bytes = [0; 32];
        hex::decode_to_slice(value, &mut bytes).ok()?;
        Some(Self(bytes))
    }

    pub(crate) fn to_hex(&self) -> String {
        hex::encode(self.0)
    }

    fn hash(&self) -> [u8; 32] {
        Sha256::digest(self.0).into()
    }
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum ProfileError {
    #[error("Missing or invalid session")]
    InvalidSession,
    #[error(transparent)]
    InvalidUsername(#[from] InvalidUsername),
    #[error(transparent)]
    Storage(#[from] RepositoryError),
    #[error("Could not generate guest credentials: {0}")]
    Random(#[from] rand::Error),
    #[error("Could not allocate a guest username")]
    GuestNameUnavailable,
}

pub(crate) async fn create_guest(
    repository: &ProfileRepository,
) -> Result<(Profile, SessionToken), ProfileError> {
    let id = UserId::generate()?;
    let token = SessionToken::generate()?;
    let token_hash = token.hash();

    for _ in 0..5 {
        let mut suffix = [0; 12];
        OsRng.try_fill_bytes(&mut suffix)?;
        let username = Username::parse(format!("guest_{}", hex::encode(suffix)))?;
        let profile = Profile::new(id, username);
        match repository.create_guest(&profile, &token_hash).await {
            Ok(()) => return Ok((profile, token)),
            Err(RepositoryError::UsernameTaken) => continue,
            Err(error) => return Err(error.into()),
        }
    }

    Err(ProfileError::GuestNameUnavailable)
}

pub(crate) async fn get_profile(
    repository: &ProfileRepository,
    token: &SessionToken,
) -> Result<Profile, ProfileError> {
    repository
        .find_by_session(&token.hash())
        .await?
        .ok_or(ProfileError::InvalidSession)
}

pub(crate) async fn change_username(
    repository: &ProfileRepository,
    token: &SessionToken,
    username: Option<String>,
) -> Result<Profile, ProfileError> {
    let mut profile = get_profile(repository, token).await?;
    profile.change_username(username.ok_or(InvalidUsername)?)?;
    repository.update_username(&profile).await?;
    Ok(profile)
}
