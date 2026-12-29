use std::ops::{BitAnd, BitOr};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::{Error, Result};

/// Decimal role or command bits. `needs` controls visibility, not authorization.
/// Names follow the community Matador client. Bit 12 has no confirmed name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PermissionMask(u64);

impl PermissionMask {
    pub const ADMINISTRATOR: Self = Self(1);
    pub const MANAGE_SERVER: Self = Self(1 << 1);
    pub const MANAGE_ROLES: Self = Self(1 << 2);
    pub const MANAGE_CHANNELS: Self = Self(1 << 3);
    pub const CREATE_INVITES: Self = Self(1 << 4);
    pub const KICK_MEMBERS: Self = Self(1 << 5);
    pub const BAN_MEMBERS: Self = Self(1 << 6);
    pub const TIME_OUT_MEMBERS: Self = Self(1 << 7);
    pub const VIEW_AUDIT_LOG: Self = Self(1 << 8);
    pub const MANAGE_WEBHOOKS: Self = Self(1 << 9);
    pub const VIEW_CHANNELS: Self = Self(1 << 10);
    pub const SEND_MESSAGES: Self = Self(1 << 11);
    pub const MANAGE_MESSAGES: Self = Self(1 << 13);
    pub const EMBED_LINKS: Self = Self(1 << 14);
    pub const ATTACH_FILES: Self = Self(1 << 15);
    pub const READ_HISTORY: Self = Self(1 << 16);
    pub const MENTION_EVERYONE: Self = Self(1 << 17);
    pub const ADD_REACTIONS: Self = Self(1 << 18);
    pub const USE_APP_COMMANDS: Self = Self(1 << 19);
    pub const CONNECT: Self = Self(1 << 20);
    pub const SPEAK: Self = Self(1 << 21);
    pub const SHARE_SCREEN_AND_CAMERA: Self = Self(1 << 22);
    pub const MUTE_MEMBERS: Self = Self(1 << 23);
    pub const MOVE_MEMBERS: Self = Self(1 << 24);
    pub const MANAGE_EVENTS: Self = Self(1 << 25);
    pub const MANAGE_NICKNAMES: Self = Self(1 << 26);

    /// Test literal bits only. No administrator bypass or role hierarchy is implied.
    pub const fn contains(self, required: Self) -> bool {
        self.0 & required.0 == required.0
    }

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

impl BitOr for PermissionMask {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl BitAnd for PermissionMask {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

impl<'de> Deserialize<'de> for PermissionMask {
    fn deserialize<D: Deserializer<'de>>(decoder: D) -> std::result::Result<Self, D::Error> {
        let text = <std::borrow::Cow<'de, str>>::deserialize(decoder)?;
        Self::parse(&text).map_err(serde::de::Error::custom)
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
