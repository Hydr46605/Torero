use std::collections::HashSet;

use reqwest::Method;
use serde_json::json;

use super::{Channel, RequestSpec};
use crate::ids::MatadorId;
use crate::messages::Message;
use crate::{Error, Result};

pub(super) fn distinct_ids(ids: &[MatadorId]) -> Result<()> {
    if ids.is_empty() || ids.iter().collect::<HashSet<_>>().len() != ids.len() {
        return Err(Error::InvalidInput(
            "expected a nonempty list of distinct IDs",
        ));
    }
    Ok(())
}

impl Channel<'_> {
    /// Return one page of results in this channel only.
    pub async fn search(&self, query: &str, before: Option<&MatadorId>) -> Result<Vec<Message>> {
        if query.trim().is_empty() {
            return Err(Error::InvalidInput("empty search"));
        }
        let mut spec = RequestSpec::new(Method::GET, "/search", "/search")
            .query("q", query)
            .query("channel", self.id.as_str())
            .private_once();
        if let Some(cursor) = before {
            spec = spec.query("before", cursor.as_str());
        }
        self.client.decode(spec).await
    }

    pub async fn forward(&self, message: &MatadorId, destinations: &[MatadorId]) -> Result<()> {
        distinct_ids(destinations)?;
        let path = format!("/channels/{}/messages/{message}/forward", self.id);
        let route = "/channels/{channel}/messages/{message}/forward";
        let spec = RequestSpec::new(Method::POST, route, path).json(&json!({"to":destinations}))?;
        self.client.execute(spec).await
    }

    /// Replace the bot's selection in a poll using zero-based positions.
    pub async fn vote(&self, message: &MatadorId, choices: &[u32]) -> Result<()> {
        if choices.iter().collect::<HashSet<_>>().len() != choices.len() {
            return Err(Error::InvalidInput("repeated poll position"));
        }
        let path = format!("/channels/{}/messages/{message}/votes", self.id);
        let route = "/channels/{channel}/messages/{message}/votes";
        let spec = RequestSpec::new(Method::PUT, route, path).json(&json!({"choices":choices}))?;
        self.client.execute(spec).await
    }

    pub async fn follow_into(&self, target: &MatadorId) -> Result<()> {
        if self.id == target {
            return Err(Error::InvalidInput("channel cannot follow itself"));
        }
        let path = format!("/channels/{}/follow", self.id);
        let spec = RequestSpec::new(Method::POST, "/channels/{channel}/follow", path);
        self.client
            .execute(spec.json(&json!({"target":target}))?)
            .await
    }
}
