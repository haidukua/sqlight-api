use std::fmt;

use icu_properties::{
    CodePointMapData,
    props::{GeneralCategory, GeneralCategoryGroup},
};
use rand::{RngCore, rngs::OsRng};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct UserId([u8; 16]);

impl UserId {
    pub(crate) fn generate() -> Result<Self, rand::Error> {
        let mut bytes = [0; 16];
        OsRng.try_fill_bytes(&mut bytes)?;
        bytes[6] = (bytes[6] & 0x0f) | 0x40;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        Ok(Self(bytes))
    }

    pub(crate) fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let bytes: [u8; 16] = bytes.try_into().ok()?;
        (bytes[6] >> 4 == 4 && bytes[8] >> 6 == 2).then_some(Self(bytes))
    }

    pub(crate) fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }
}

impl fmt::Display for UserId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let hex = hex::encode(self.0);
        write!(
            formatter,
            "{}-{}-{}-{}-{}",
            &hex[..8],
            &hex[8..12],
            &hex[12..16],
            &hex[16..20],
            &hex[20..]
        )
    }
}

#[derive(Debug, thiserror::Error)]
#[error("Username must contain 6 to 30 letters, digits 0–9, dots or underscores")]
pub(crate) struct InvalidUsername;

#[derive(PartialEq, Eq)]
pub(crate) struct Username(String);

impl Username {
    pub(crate) fn parse(value: String) -> Result<Self, InvalidUsername> {
        let categories = CodePointMapData::<GeneralCategory>::new();
        if (6..=30).contains(&value.chars().count())
            && value.chars().all(|character| {
                GeneralCategoryGroup::Letter.contains(categories.get(character))
                    || character.is_ascii_digit()
                    || matches!(character, '.' | '_')
            })
        {
            Ok(Self(value))
        } else {
            Err(InvalidUsername)
        }
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

pub(crate) struct Profile {
    id: UserId,
    username: Username,
}

impl Profile {
    pub(crate) fn new(id: UserId, username: Username) -> Self {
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
