use reqwest::Method;
use serde::de::DeserializeOwned;
use serde_json::json;

use super::{Channel, RequestSpec, Server};
use crate::ids::MatadorId;
use crate::{Error, Result};

/// Community bot routes. Supply a response type matching the server's JSON.
/// These reads use a single attempt and suppress server text on errors.
impl Server<'_> {
    async fn inspect<T: DeserializeOwned>(&self, route: &'static str) -> Result<T> {
        let path = route.replace("{server}", self.id.as_str());
        self.client
            .decode(RequestSpec::new(Method::GET, route, path).private_once())
            .await
    }

    pub async fn audit_log<T: DeserializeOwned>(&self) -> Result<T> {
        self.inspect("/servers/{server}/audit").await
    }

    pub async fn apps<T: DeserializeOwned>(&self) -> Result<T> {
        self.inspect("/servers/{server}/apps").await
    }

    pub async fn bans<T: DeserializeOwned>(&self) -> Result<T> {
        self.inspect("/servers/{server}/bans").await
    }

    pub async fn reports<T: DeserializeOwned>(&self) -> Result<T> {
        self.inspect("/servers/{server}/reports").await
    }

    pub async fn filters<T: DeserializeOwned>(&self) -> Result<T> {
        self.inspect("/servers/{server}/filters").await
    }

    /// Read how this server appears in discovery without changing its visibility.
    pub async fn listing<T: DeserializeOwned>(&self) -> Result<T> {
        self.inspect("/servers/{server}/listing").await
    }

    /// Close a single native report. Does not ban or otherwise sanction the author.
    pub async fn close_report(&self, report: &MatadorId) -> Result<()> {
        let path = format!("/servers/{}/reports/{report}", self.id);
        let spec = RequestSpec::new(Method::DELETE, "/servers/{server}/reports/{report}", path);
        self.client.execute(spec.private_once()).await
    }
}

impl Channel<'_> {
    /// Read only the earlier versions of one message. Keep this data private.
    pub async fn message_edits<T: DeserializeOwned>(&self, message: &MatadorId) -> Result<T> {
        self.message_info(message, "/channels/{channel}/messages/{message}/edits")
            .await
    }

    /// Read the native repost metadata for one announcement.
    pub async fn repost_info<T: DeserializeOwned>(&self, message: &MatadorId) -> Result<T> {
        self.message_info(message, "/channels/{channel}/messages/{message}/repost")
            .await
    }

    async fn message_info<T: DeserializeOwned>(
        &self,
        message: &MatadorId,
        route: &'static str,
    ) -> Result<T> {
        let path = route
            .replace("{channel}", self.id.as_str())
            .replace("{message}", message.as_str());
        let spec = RequestSpec::new(Method::GET, route, path);
        self.client.decode(spec.private_once()).await
    }

    /// Submit one native moderation report without automatic retries.
    pub async fn report_message(&self, message: &MatadorId, reason: &str) -> Result<()> {
        if reason.trim().is_empty() {
            return Err(Error::InvalidInput("missing report reason"));
        }
        let path = format!("/channels/{}/messages/{message}/report", self.id);
        let spec = RequestSpec::new(
            Method::POST,
            "/channels/{channel}/messages/{message}/report",
            path,
        );
        self.client
            .execute(spec.private_once().json(&json!({"reason":reason}))?)
            .await
    }

    /// Inspect channel-visible commands, not the bot application's registration catalog.
    pub async fn commands<T: DeserializeOwned>(&self) -> Result<T> {
        let path = format!("/channels/{}/commands", self.id);
        let spec = RequestSpec::new(Method::GET, "/channels/{channel}/commands", path);
        self.client.decode(spec.private_once()).await
    }
}
