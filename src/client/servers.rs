use std::collections::HashSet;

use reqwest::Method;
use serde::Deserialize;
use serde_json::json;

use super::{Client, RequestSpec};
use crate::commands::PermissionMask;
use crate::ids::{MatadorId, ServerId};
use crate::resources::{ChannelKind, Created, Overwrite, ScheduledEvent, checked_name};
use crate::{Error, Result};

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

    /// Create a text channel with its permission overwrites from the first
    /// moment. An unexpected or uncertain receipt is an error, never a retry:
    /// check the server before trying again.
    pub async fn create_text_channel(
        &self,
        name: &str,
        parent: &MatadorId,
        rules: &[Overwrite],
    ) -> Result<MatadorId> {
        let mut targets = HashSet::new();
        if rules.is_empty()
            || rules
                .iter()
                .any(|rule| !targets.insert((rule.member, &rule.target)))
        {
            return Err(Error::InvalidInput("expected distinct channel overwrites"));
        }
        let path = format!("/servers/{}/channels", self.id);
        let body = json!({"name":checked_name(name)?, "kind":ChannelKind::Text,"parent_id":parent,"overwrites":rules});
        let request = RequestSpec::new(Method::POST, "/servers/{server}/channels", path)
            .private_once()
            .json(&body)?;
        let created: TextReceipt = self.client.decode(request).await?;
        let granted = |rule: &Overwrite| {
            created.overwrites.iter().any(|wire| {
                wire.target == rule.target
                    && wire.member == rule.member
                    && wire.allow == rule.allow
                    && wire.deny == rule.deny
            })
        };
        if &created.server_id != self.id
            || &created.parent_id != parent
            || created.kind != "text"
            || &created.id == parent
            || created.overwrites.len() != rules.len()
            || !rules.iter().all(granted)
        {
            return Err(Error::InvalidInput("unexpected channel receipt"));
        }
        Ok(created.id)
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

#[derive(Deserialize)]
struct TextReceipt {
    id: MatadorId,
    server_id: ServerId,
    parent_id: MatadorId,
    kind: String,
    overwrites: Vec<OverwriteRule>,
}

/// Wire shape only. `Overwrite::new` remains the single validated constructor.
#[derive(Deserialize)]
struct OverwriteRule {
    target: MatadorId,
    member: bool,
    allow: PermissionMask,
    deny: PermissionMask,
}
