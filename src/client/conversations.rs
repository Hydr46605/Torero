use reqwest::Method;
use serde_json::json;

use super::{Client, RequestSpec};
use crate::Result;
use crate::ids::MatadorId;
use crate::messages::Message;
use crate::resources::Overwrite;

pub struct Channel<'a> {
    pub(super) client: &'a Client,
    pub(super) id: &'a MatadorId,
}

impl Client {
    pub fn channel<'a>(&'a self, id: &'a MatadorId) -> Channel<'a> {
        Channel { client: self, id }
    }
}

impl Channel<'_> {
    pub async fn set_topic(&self, topic: &str) -> Result<()> {
        let path = format!("/channels/{}", self.id);
        let spec = RequestSpec::new(Method::PATCH, "/channels/{channel}", path);
        self.client
            .execute(spec.json(&json!({"topic":topic}))?)
            .await
    }

    pub async fn delete(&self) -> Result<()> {
        let path = format!("/channels/{}", self.id);
        self.client
            .execute(RequestSpec::new(
                Method::DELETE,
                "/channels/{channel}",
                path,
            ))
            .await
    }

    pub async fn pins(&self) -> Result<Vec<Message>> {
        let path = format!("/channels/{}/pins", self.id);
        self.client
            .decode(RequestSpec::new(
                Method::GET,
                "/channels/{channel}/pins",
                path,
            ))
            .await
    }

    pub async fn set_overwrite(&self, rule: &Overwrite) -> Result<()> {
        let spec = self.overwrite(Method::PUT, &rule.target).json(rule)?;
        self.client.execute(spec).await
    }

    pub async fn delete_overwrite(&self, target: &MatadorId) -> Result<()> {
        self.client
            .execute(self.overwrite(Method::DELETE, target))
            .await
    }

    fn overwrite(&self, method: Method, target: &MatadorId) -> RequestSpec {
        let path = format!("/channels/{}/overwrites/{target}", self.id);
        RequestSpec::new(method, "/channels/{channel}/overwrites/{target}", path)
    }

    /// Publish an existing announcement to channels that follow this channel.
    pub async fn publish(&self, id: &MatadorId) -> Result<()> {
        let path = format!("/channels/{}/messages/{id}/publish", self.id);
        let route = "/channels/{channel}/messages/{message}/publish";
        self.client
            .execute(RequestSpec::new(Method::POST, route, path))
            .await
    }

    pub async fn remove_previews(&self, id: &MatadorId) -> Result<()> {
        let path = format!("/channels/{}/messages/{id}/previews", self.id);
        let route = "/channels/{channel}/messages/{message}/previews";
        self.client
            .execute(RequestSpec::new(Method::DELETE, route, path))
            .await
    }
}
