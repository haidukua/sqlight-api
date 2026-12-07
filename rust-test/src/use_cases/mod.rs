pub(crate) mod change_username;
pub(crate) mod get_profile;
pub(crate) mod init_profile;

pub(crate) enum ProfileError {
    InvalidSession,
    InvalidUsername,
    UsernameTaken,
    Storage(sqlx::Error),
    Randomness(rand::Error),
}

impl From<sqlx::Error> for ProfileError {
    fn from(error: sqlx::Error) -> Self {
        Self::Storage(error)
    }
}
