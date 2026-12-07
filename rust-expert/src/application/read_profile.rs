use crate::domain::{Profile, SessionToken};

use super::{ApplicationError, Repository};

pub async fn read_profile(
    repository: &impl Repository,
    session: &SessionToken,
) -> Result<Profile, ApplicationError> {
    Ok(repository
        .find_profile_for_session(session.digest())
        .await?)
}
