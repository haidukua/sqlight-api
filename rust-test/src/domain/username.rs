use std::fmt;

use super::user_id::UserId;

pub(crate) struct Username(String);

#[derive(Debug)]
pub(crate) struct InvalidUsername;

impl InvalidUsername {
    pub(crate) const MESSAGE: &'static str =
        "Username must contain 6 to 30 letters, digits, dots or underscores";
}

impl fmt::Display for InvalidUsername {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(Self::MESSAGE)
    }
}

impl std::error::Error for InvalidUsername {}

impl Username {
    pub(crate) fn guest(id: UserId) -> Self {
        Self(format!("user_{}", hex::encode(&id.as_bytes()[..12])))
    }

    pub(crate) fn parse(value: String) -> Result<Self, InvalidUsername> {
        if !(6..=30).contains(&value.chars().count())
            || !value.chars().all(|character| {
                character.is_alphabetic()
                    || character.is_ascii_digit()
                    || matches!(character, '.' | '_')
            })
        {
            return Err(InvalidUsername);
        }
        Ok(Self(value))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}
