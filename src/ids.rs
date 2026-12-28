use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct MatadorId(String);

impl MatadorId {
    pub fn parse(value: &str) -> Result<Self> {
        if !is_valid_id(value) {
            return Err(Error::InvalidMatadorId);
        }
        Ok(Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for MatadorId {
    type Error = Error;

    fn try_from(value: String) -> Result<Self> {
        if !is_valid_id(&value) {
            return Err(Error::InvalidMatadorId);
        }
        Ok(Self(value))
    }
}

impl From<MatadorId> for String {
    fn from(value: MatadorId) -> Self {
        value.0
    }
}

impl fmt::Display for MatadorId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct ServerId(MatadorId);

impl ServerId {
    pub fn parse(value: &str) -> Result<Self> {
        MatadorId::parse(value).map(Self)
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    pub(crate) fn from_matador_id(value: MatadorId) -> Self {
        Self(value)
    }
}

impl TryFrom<String> for ServerId {
    type Error = Error;

    fn try_from(value: String) -> Result<Self> {
        MatadorId::try_from(value).map(Self)
    }
}

impl From<ServerId> for String {
    fn from(value: ServerId) -> Self {
        value.0.into()
    }
}

impl fmt::Display for ServerId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

fn is_valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 20
        && value.bytes().all(|byte| byte.is_ascii_digit())
        && value.parse::<u64>().is_ok()
}
