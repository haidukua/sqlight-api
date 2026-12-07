use super::{
    user_id::UserId,
    username::{InvalidUsername, Username},
};

pub(crate) struct User {
    id: UserId,
    username: Username,
}

impl User {
    pub(crate) fn new_guest() -> Result<Self, rand::Error> {
        let id = UserId::random()?;
        Ok(Self {
            id,
            username: Username::guest(id),
        })
    }

    pub(crate) fn restore(id: UserId, username: Username) -> Self {
        Self { id, username }
    }

    pub(crate) fn id(&self) -> UserId {
        self.id
    }

    pub(crate) fn username(&self) -> &Username {
        &self.username
    }

    pub(crate) fn change_username(&mut self, value: String) -> Result<(), InvalidUsername> {
        self.username = Username::parse(value)?;
        Ok(())
    }
}
