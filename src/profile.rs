//! Bot account fields reported by the community SDK. These do not edit the
//! developer application's icon. See the [source contract](https://github.com/Bjarnos/matador-chat/blob/97f286d1fb3a296d4dce6e04ad9c77fd6df53063/matador/api.py#L743-L755).

use serde::{Deserialize, Serialize};

use crate::ids::MatadorId;
use crate::{Error, Result};

/// Local upper bound for raw uploads, not a guarantee of server acceptance.
pub const MAX_IMAGE_BYTES: usize = 25_000_000;

/// Only the requested fields are decoded. Private account settings are discarded.
#[derive(Deserialize)]
#[non_exhaustive]
pub struct Profile {
    pub id: MatadorId,
    pub name: Option<String>,
    pub bio: Option<String>,
    pub status: Option<String>,
    pub presence: Option<String>,
    pub avatar: Option<String>,
    pub banner: Option<String>,
}

/// A built-in picture name or a name returned by [`crate::Client::upload_avatar`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Avatar(String);

impl Avatar {
    pub fn named(name: impl Into<String>) -> Result<Self> {
        let name = name.into();
        if name.is_empty()
            || name == "."
            || name == ".."
            || name.contains(['/', '\\', ':', '?', '#'])
            || name.chars().any(|c| c.is_control() || c.is_whitespace())
        {
            return Err(Error::InvalidAvatar);
        }
        Ok(Self(name))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Unset fields are omitted, not reset. An empty patch fails before HTTP.
#[must_use]
#[derive(Default, Serialize)]
pub struct ProfilePatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bio: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presence: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar: Option<Avatar>,
}

impl ProfilePatch {
    pub fn avatar(avatar: Avatar) -> Self {
        Self {
            avatar: Some(avatar),
            ..Self::default()
        }
    }

    pub(crate) fn validate(&self) -> Result<()> {
        if self.name.is_none()
            && self.bio.is_none()
            && self.status.is_none()
            && self.presence.is_none()
            && self.avatar.is_none()
        {
            return Err(Error::EmptyProfilePatch);
        }
        Ok(())
    }
}
