use std::fmt;

use serde::Deserialize;

use crate::error::{Error, Result};

#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct InteractionToken(String);

impl InteractionToken {
    pub fn parse(value: &str) -> Result<Self> {
        Self::try_from(value.to_owned())
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for InteractionToken {
    type Error = Error;

    fn try_from(value: String) -> Result<Self> {
        if matches!(value.as_str(), "" | "." | "..") || value.chars().any(char::is_control) {
            return Err(Error::InvalidInteractionToken);
        }
        Ok(Self(value))
    }
}

impl fmt::Debug for InteractionToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("InteractionToken(<redacted>)")
    }
}
