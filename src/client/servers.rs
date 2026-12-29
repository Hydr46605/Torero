use reqwest::Method;
use serde_json::json;

use super::{Client, RequestSpec};
use crate::Result;
use crate::ids::{MatadorId, ServerId};
use crate::resources::{ChannelKind, Created, ScheduledEvent, checked_name};

/// Request scope only. Holding this value grants no server permissions.
pub struct Server<'a> {
    pub(super) client: &'a Client,
    pub(super) id: &'a ServerId,
}

impl Client {
    pub fn server<'a>(&'a self, id: &'a ServerId) -> Server<'a> {
        Server { client: self, id }
    }
}

impl Server<'_> {
    pub async fn create_channel(&self, name: &str, kind: ChannelKind) -> Result<MatadorId> {
        let path = format!("/servers/{}/channels", self.id);
        let body = json!({"name":checked_name(name)?, "kind":kind});
        let request = RequestSpec::new(Method::POST, "/servers/{server}/channels", path)
            .private_once()
            .json(&body)?;
        Ok(self.client.decode::<Created>(request).await?.id())
    }

    /// The next READY snapshot, not this response, carries the new event ID.
    pub async fn schedule(&self, event: &ScheduledEvent) -> Result<()> {
        let path = format!("/servers/{}/events", self.id);
        let request = RequestSpec::new(Method::POST, "/servers/{server}/events", path);
        self.client.execute(request.json(event)?).await
    }

    pub async fn replace_event(&self, id: &MatadorId, event: &ScheduledEvent) -> Result<()> {
        self.client
            .execute(self.event(Method::PUT, id).json(event)?)
            .await
    }

    pub async fn cancel_event(&self, id: &MatadorId) -> Result<()> {
        self.client.execute(self.event(Method::DELETE, id)).await
    }

    fn event(&self, method: Method, id: &MatadorId) -> RequestSpec {
        let path = format!("/servers/{}/events/{id}", self.id);
        RequestSpec::new(method, "/servers/{server}/events/{event}", path)
    }

    /// Set the bot's attendance, not another person's.
    pub async fn set_attendance(&self, id: &MatadorId, going: bool) -> Result<()> {
        let method = if going { Method::PUT } else { Method::DELETE };
        let path = format!("/servers/{}/events/{id}/going", self.id);
        let route = "/servers/{server}/events/{event}/going";
        self.client
            .execute(RequestSpec::new(method, route, path))
            .await
    }
}
