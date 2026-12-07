mod change_username;
mod create_guest;
mod read_profile;
mod repository;

pub use change_username::change_username;
pub use create_guest::{CreatedGuest, create_guest};
pub use read_profile::read_profile;
pub use repository::{Repository, RepositoryError};

#[derive(Debug, thiserror::Error)]
pub enum ApplicationError {
    #[error(transparent)]
    InvalidUsername(#[from] crate::domain::UsernameError),
    #[error(transparent)]
    Repository(#[from] RepositoryError),
    #[error("operating system randomness is unavailable")]
    Randomness(#[from] getrandom::Error),
    #[error("could not allocate a unique guest username")]
    GuestNameExhausted,
}
