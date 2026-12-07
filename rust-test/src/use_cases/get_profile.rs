use crate::{domain::user::User, session_id::SessionId, user_repository::UserRepository};

use super::ProfileError;

pub(crate) async fn execute(
    users: &UserRepository,
    session_id: &SessionId,
) -> Result<User, ProfileError> {
    users
        .find_by_session_id_hash(session_id.hash())
        .await?
        .ok_or(ProfileError::InvalidSession)
}
