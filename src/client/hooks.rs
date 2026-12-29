use reqwest::Method;
use serde::Deserialize;
use serde_json::json;

use super::{Client, RequestSpec, Server};
use crate::ids::MatadorId;
use crate::resources::{Hook, checked_name};
use crate::{Error, Result};

/// The delivery path is a credential. This receipt cannot be serialized or cloned.
#[derive(Deserialize)]
pub struct HookReceipt {
    hook: Hook,
    path: String,
}

impl std::fmt::Debug for HookReceipt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HookReceipt(<redacted>)")
    }
}

impl HookReceipt {
    /// Metadata without the delivery path.
    pub fn hook(&self) -> &Hook {
        &self.hook
    }

    /// Supply only to a trusted integration. Never log this value.
    pub fn expose_path(&self) -> &str {
        &self.path
    }

    fn checked(self, channel: &MatadorId, id: Option<&MatadorId>) -> Result<Self> {
        if self.hook.channel_id != *channel
            || id.is_some_and(|id| id != &self.hook.id)
            || self.path.trim().is_empty()
            || self.path.chars().any(char::is_control)
        {
            return Err(Error::InvalidInput("invalid hook receipt"));
        }
        Ok(self)
    }
}

impl Server<'_> {
    /// Create a hook once. If the receipt is lost, inspect `hooks` before retrying.
    pub async fn create_hook(&self, channel: &MatadorId, name: &str) -> Result<HookReceipt> {
        let spec = RequestSpec::new(
            Method::POST,
            "/servers/{server}/hooks",
            format!("/servers/{}/hooks", self.id),
        );
        let spec = spec
            .private_once()
            .json(&json!({"name":checked_name(name)?,"channel_id":channel}))?;
        self.client
            .decode::<HookReceipt>(spec)
            .await?
            .checked(channel, None)
    }
}

impl Client {
    /// Rename without changing the destination or requesting a new key.
    pub async fn rename_hook(&self, hook: &Hook, name: &str) -> Result<Hook> {
        let spec = RequestSpec::new(
            Method::PATCH,
            "/hooks/{hook}",
            format!("/hooks/{}", hook.id),
        );
        let updated: Hook = self
            .decode(
                spec.private_once()
                    .json(&json!({"name":checked_name(name)?}))?,
            )
            .await?;
        if updated.id != hook.id || updated.channel_id != hook.channel_id {
            return Err(Error::InvalidInput("hook outside request scope"));
        }
        Ok(updated)
    }

    /// Invalidate the old address. A lost response does not prove the old key still works.
    pub async fn rotate_hook_key(&self, hook: &Hook) -> Result<HookReceipt> {
        let spec = RequestSpec::new(
            Method::POST,
            "/hooks/{hook}/key",
            format!("/hooks/{}/key", hook.id),
        );
        self.decode::<HookReceipt>(spec.private_once())
            .await?
            .checked(&hook.channel_id, Some(&hook.id))
    }

    /// Remove the hook and stop delivery through its address. Never retried.
    pub async fn delete_hook(&self, hook: &Hook) -> Result<()> {
        let spec = RequestSpec::new(
            Method::DELETE,
            "/hooks/{hook}",
            format!("/hooks/{}", hook.id),
        );
        self.execute(spec.private_once()).await
    }
}
