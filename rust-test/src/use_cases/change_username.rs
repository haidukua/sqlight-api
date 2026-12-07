use crate::{domain::user::User, session_id::SessionId, user_repository::UserRepository};

use super::{get_profile, ProfileError};

pub(crate) async fn execute(
    users: &UserRepository,
    session_id: &SessionId,
    username: String,
) -> Result<User, ProfileError> {
    let mut user = get_profile::execute(users, session_id).await?;
    user.change_username(username)
        .map_err(|_| ProfileError::InvalidUsername)?;

    let updated = users
        .update_username(&user)
        .await
        .map_err(|error| match &error {
            sqlx::Error::Database(database) if database.is_unique_violation() => {
                ProfileError::UsernameTaken
            }
            _ => ProfileError::Storage(error),
        })?;
    if !updated {
        return Err(ProfileError::InvalidSession);
    }

    Ok(user)
}
