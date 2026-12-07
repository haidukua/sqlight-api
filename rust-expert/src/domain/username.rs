const MIN_LENGTH: usize = 6;
const MAX_LENGTH: usize = 30;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Username(String);

#[derive(Debug, thiserror::Error)]
#[error("username must be 6–30 characters from A–Z, a–z, 0–9, '.' and '_'")]
pub struct UsernameError;

impl Username {
    pub fn parse(value: &str) -> Result<Self, UsernameError> {
        if !(MIN_LENGTH..=MAX_LENGTH).contains(&value.len())
            || !value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_'))
        {
            return Err(UsernameError);
        }
        Ok(Self(value.to_owned()))
    }

    pub(crate) fn generate_guest() -> Result<Self, getrandom::Error> {
        let mut bytes = [0; 12];
        getrandom::fill(&mut bytes)?;
        let generated = format!("guest_{}", hex::encode(bytes));
        Ok(Self::parse(&generated).expect("guest names use 30 ASCII characters"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
