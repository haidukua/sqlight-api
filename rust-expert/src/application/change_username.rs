use crate::domain::{Profile, SessionToken};

use super::{ApplicationError, Repository};

pub async fn change_username(
    repository: &impl Repository,
    session: &SessionToken,
    username: &str,
) -> Result<Profile, ApplicationError> {
    let digest = session.digest();
    let mut profile = repository.find_profile_for_session(digest).await?;
    profile.change_username(username)?;
    repository
        .save_username_for_session(digest, &profile)
        .await?;
    Ok(profile)
}
