use std::collections::{HashMap, HashSet};

use reqwest::Method;
use serde_json::{Map, Value, json};

use super::delivery::distinct_ids;
use super::{Channel, RequestSpec, Server};
use crate::ids::{MatadorId, ServerId};
use crate::resources::{ChannelPlacement, checked_name};
use crate::{Error, Result};

/// A full native policy, including fields this SDK does not yet interpret.
pub struct FilterSettings {
    server: ServerId,
    fields: Map<String, Value>,
}

impl std::fmt::Debug for FilterSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FilterSettings")
            .field("fields", &self.fields.len())
            .finish()
    }
}

impl FilterSettings {
    /// Filter values may contain private words and exemptions. Do not log them.
    pub fn get(&self, field: &str) -> Option<&Value> {
        self.fields.get(field)
    }

    /// Replace a known field only if the current policy supplies its JSON type.
    pub fn replace(&mut self, field: &str, value: Value) -> Result<()> {
        let invalid = Error::InvalidInput("missing or incompatible filter field");
        if !matches!(
            field,
            "words" | "invites" | "links" | "mentions" | "quiet" | "exempt"
        ) {
            return Err(invalid);
        }
        let current = self
            .fields
            .get_mut(field)
            .ok_or(Error::InvalidInput("unavailable filter field"))?;
        if value.is_null() || std::mem::discriminant(current) != std::mem::discriminant(&value) {
            return Err(invalid);
        }
        *current = value;
        Ok(())
    }
}

impl Server<'_> {
    /// Change only the server name.
    pub async fn rename(&self, name: &str) -> Result<()> {
        let spec = RequestSpec::new(
            Method::PATCH,
            "/servers/{server}",
            format!("/servers/{}", self.id),
        );
        self.client
            .execute(
                spec.private_once()
                    .json(&json!({"name":checked_name(name)?}))?,
            )
            .await
    }

    /// Submit the entire role order once, without inferring which end ranks higher.
    pub async fn reorder_roles(&self, roles: &[MatadorId]) -> Result<()> {
        distinct_ids(roles)?;
        let spec = RequestSpec::new(
            Method::PUT,
            "/servers/{server}/roles",
            format!("/servers/{}/roles", self.id),
        );
        self.client.execute(spec.private_once().json(roles)?).await
    }

    /// Submit a complete order. Every parent must be in the list and no cycle is allowed.
    pub async fn reorder_channels(&self, channels: &[ChannelPlacement]) -> Result<()> {
        validate_tree(channels)?;
        let spec = RequestSpec::new(
            Method::PUT,
            "/servers/{server}/channels",
            format!("/servers/{}/channels", self.id),
        );
        self.client
            .execute(spec.private_once().json(channels)?)
            .await
    }

    /// Fetch the full policy before editing. Unlike `filters`, this keeps unknown fields.
    pub async fn filter_settings(&self) -> Result<FilterSettings> {
        let fields: Map<String, Value> = self.filters().await?;
        if fields.is_empty() {
            return Err(Error::InvalidInput("empty filter policy"));
        }
        Ok(FilterSettings {
            server: self.id.clone(),
            fields,
        })
    }

    /// Replace this server's complete policy once. Concurrent edits can be overwritten.
    pub async fn replace_filters(&self, settings: &FilterSettings) -> Result<()> {
        if &settings.server != self.id {
            return Err(Error::InvalidInput(
                "filter policy belongs to another server",
            ));
        }
        let spec = RequestSpec::new(
            Method::PUT,
            "/servers/{server}/filters",
            format!("/servers/{}/filters", self.id),
        );
        self.client
            .execute(spec.private_once().json(&settings.fields)?)
            .await
    }
}

impl Channel<'_> {
    /// Change only the name of this channel.
    pub async fn rename(&self, name: &str) -> Result<()> {
        let spec = RequestSpec::new(
            Method::PATCH,
            "/channels/{channel}",
            format!("/channels/{}", self.id),
        );
        self.client
            .execute(
                spec.private_once()
                    .json(&json!({"name":checked_name(name)?}))?,
            )
            .await
    }
}

fn validate_tree(channels: &[ChannelPlacement]) -> Result<()> {
    let parents: HashMap<_, _> = channels
        .iter()
        .map(|row| (&row.id, row.parent_id.as_ref()))
        .collect();
    if parents.is_empty() || parents.len() != channels.len() {
        return Err(Error::InvalidInput("expected distinct channels"));
    }
    // Mark completed chains so a deep tree needs neither recursion nor repeated walks.
    let mut done = HashSet::new();
    let mut path = HashSet::new();
    for row in channels {
        let mut next = Some(&row.id);
        while let Some(id) = next {
            if done.contains(id) {
                break;
            }
            if !path.insert(id) {
                return Err(Error::InvalidInput("channel parent cycle"));
            }
            next = *parents
                .get(id)
                .ok_or(Error::InvalidInput("unknown channel parent"))?;
        }
        done.extend(path.drain());
    }
    Ok(())
}
