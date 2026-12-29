use reqwest::Method;
use serde::de::DeserializeOwned;

use super::{Channel, RequestSpec, Server};
use crate::Result;
use crate::ids::MatadorId;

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

    /// Close a single native report. Does not ban or otherwise sanction the author.
    pub async fn close_report(&self, report: &MatadorId) -> Result<()> {
        let path = format!("/servers/{}/reports/{report}", self.id);
        let spec = RequestSpec::new(Method::DELETE, "/servers/{server}/reports/{report}", path);
        self.client.execute(spec.private_once()).await
    }
}

impl Channel<'_> {
    /// Inspect channel-visible commands, not the bot application's registration catalog.
    pub async fn commands<T: DeserializeOwned>(&self) -> Result<T> {
        let path = format!("/channels/{}/commands", self.id);
        let spec = RequestSpec::new(Method::GET, "/channels/{channel}/commands", path);
        self.client.decode(spec.private_once()).await
    }
}
