use serde::{Serialize, Serializer};

use crate::error::{Error, Result};

/// Matador's decimal `needs` field controls command visibility, not runtime authorization.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PermissionMask(u64);

impl PermissionMask {
    pub fn parse(value: &str) -> Result<Self> {
        if !value.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(Error::InvalidPermissionMask);
        }
        value
            .parse::<u64>()
            .map(Self)
            .map_err(|_| Error::InvalidPermissionMask)
    }

    pub fn zero() -> Self {
        Self(0)
    }

    pub fn from_bits(bits: u64) -> Self {
        Self(bits)
    }

    pub fn bits(&self) -> u64 {
        self.0
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.0 == 0
    }
}

impl Serialize for PermissionMask {
    fn serialize<SerializerType>(
        &self,
        serializer: SerializerType,
    ) -> std::result::Result<SerializerType::Ok, SerializerType::Error>
    where
        SerializerType: Serializer,
    {
        serializer.collect_str(&self.0)
    }
}
