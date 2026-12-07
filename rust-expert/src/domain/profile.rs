use uuid::{Uuid, Variant, Version};

use super::Username;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProfileId(Uuid);

impl ProfileId {
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }

    pub fn from_bytes(bytes: [u8; 16]) -> Option<Self> {
        let id = Uuid::from_bytes(bytes);
        (id.get_version() == Some(Version::SortRand) && id.get_variant() == Variant::RFC4122)
            .then_some(Self(id))
    }

    pub fn as_bytes(&self) -> &[u8; 16] {
        self.0.as_bytes()
    }

    pub fn as_uuid(self) -> Uuid {
        self.0
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct Profile {
    id: ProfileId,
    username: Username,
}

impl Profile {
    pub fn new(id: ProfileId, username: Username) -> Self {
        Self { id, username }
    }

    pub fn id(&self) -> ProfileId {
        self.id
    }

    pub fn username(&self) -> &Username {
        &self.username
    }

    pub fn change_username(&mut self, username: &str) -> Result<(), super::UsernameError> {
        self.username = Username::parse(username)?;
        Ok(())
    }
}
