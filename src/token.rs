use std::fmt;

use reqwest::header::HeaderValue;

use crate::error::{Error, Result};

#[derive(PartialEq, Eq)]
pub struct BotToken(String);

impl BotToken {
    /// Read only the process variable `MATADOR_TOKEN`. No dotenv files are loaded.
    pub fn from_env() -> Result<Self> {
        let value = std::env::var("MATADOR_TOKEN").map_err(|_| Error::MissingBotToken)?;
        Self::parse(&value)
    }

    pub fn parse(value: &str) -> Result<Self> {
        if value.is_empty() || !value.chars().all(|character| character.is_ascii_graphic()) {
            return Err(Error::InvalidBotToken);
        }
        Ok(Self(value.to_owned()))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn authorization(&self) -> Result<HeaderValue> {
        let mut header = HeaderValue::from_str(&format!("Bot {}", self.0))
            .map_err(|_| Error::InvalidBotToken)?;
        header.set_sensitive(true);
        Ok(header)
    }
}

impl fmt::Debug for BotToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("BotToken(<redacted>)")
    }
}
