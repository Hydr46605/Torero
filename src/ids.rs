use std::fmt;

use serde::de::Visitor;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::{Error, Result};

const MAX_ID: &str = "18446744073709551615";

/// A decimal ID stored inline. Leading zeroes are significant on the wire.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct MatadorId {
    digits: [u8; MAX_ID.len()],
    len: u8,
}

impl MatadorId {
    pub fn parse(value: &str) -> Result<Self> {
        if value.is_empty()
            || value.len() > MAX_ID.len()
            || (value.len() == MAX_ID.len() && value > MAX_ID)
            || !value.as_bytes().iter().all(u8::is_ascii_digit)
        {
            return Err(Error::InvalidMatadorId);
        }
        let mut digits = [0; MAX_ID.len()];
        digits[..value.len()].copy_from_slice(value.as_bytes());
        Ok(Self {
            digits,
            len: value.len() as u8,
        })
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.digits[..self.len as usize]).expect("validated ASCII digits")
    }
}

impl fmt::Debug for MatadorId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("MatadorId")
            .field(&self.as_str())
            .finish()
    }
}

impl Serialize for MatadorId {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

struct DecimalId;

impl Visitor<'_> for DecimalId {
    type Value = MatadorId;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a decimal ID string")
    }

    fn visit_str<E: serde::de::Error>(self, value: &str) -> std::result::Result<Self::Value, E> {
        MatadorId::parse(value).map_err(E::custom)
    }
}

impl<'de> Deserialize<'de> for MatadorId {
    fn deserialize<D: Deserializer<'de>>(decoder: D) -> std::result::Result<Self, D::Error> {
        decoder.deserialize_str(DecimalId)
    }
}

impl TryFrom<String> for MatadorId {
    type Error = Error;

    fn try_from(value: String) -> Result<Self> {
        Self::parse(&value)
    }
}

impl From<MatadorId> for String {
    fn from(value: MatadorId) -> Self {
        value.as_str().to_owned()
    }
}

impl fmt::Display for MatadorId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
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
