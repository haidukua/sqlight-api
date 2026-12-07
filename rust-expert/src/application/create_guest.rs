use crate::domain::{Profile, ProfileId, SessionToken, Username};

use super::{ApplicationError, Repository, RepositoryError};

const MAX_NAME_ATTEMPTS: usize = 5;

pub struct CreatedGuest {
    pub profile: Profile,
    pub session: SessionToken,
}

pub async fn create_guest(repository: &impl Repository) -> Result<CreatedGuest, ApplicationError> {
    let id = ProfileId::generate();
    let session = SessionToken::generate()?;
    let digest = session.digest();

    for _ in 0..MAX_NAME_ATTEMPTS {
        let profile = Profile::new(id, Username::generate_guest()?);
        match repository.create_guest(&profile, digest).await {
            Ok(()) => return Ok(CreatedGuest { profile, session }),
            Err(RepositoryError::UsernameTaken) => continue,
            Err(error) => return Err(error.into()),
        }
    }

    Err(ApplicationError::GuestNameExhausted)
}
