use crate::{domain::user::User, session_id::SessionId, user_repository::UserRepository};

use super::ProfileError;

pub(crate) struct InitializedProfile {
    pub(crate) user: User,
    pub(crate) session_id: SessionId,
}

pub(crate) async fn execute(users: &UserRepository) -> Result<InitializedProfile, ProfileError> {
    let user = User::new_guest().map_err(ProfileError::Randomness)?;
    let session_id = SessionId::generate().map_err(ProfileError::Randomness)?;
    users.create(&user, session_id.hash()).await?;

    Ok(InitializedProfile { user, session_id })
}
