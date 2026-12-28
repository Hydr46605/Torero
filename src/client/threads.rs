use reqwest::Method;
use serde_json::json;

use super::{Channel, Client, RequestSpec};
use crate::Result;
use crate::ids::MatadorId;
use crate::messages::MessagePayload;
use crate::resources::{Created, ThreadSummary, checked_name};

impl Channel<'_> {
    pub async fn threads(&self) -> Result<Vec<ThreadSummary>> {
        self.client.decode(self.thread_list(Method::GET)).await
    }

    pub async fn start_thread(&self, title: &str, first: &MessagePayload) -> Result<MatadorId> {
        first.validate_for(self.id)?;
        let body = json!({"name":checked_name(title)?, "first":first});
        let spec = self.thread_list(Method::POST).json(&body)?;
        Ok(self.client.decode::<Created>(spec).await?.id())
    }

    fn thread_list(&self, method: Method) -> RequestSpec {
        let path = format!("/channels/{}/threads", self.id);
        RequestSpec::new(method, "/channels/{channel}/threads", path)
    }

    pub async fn thread_from_message(&self, id: &MatadorId, title: &str) -> Result<MatadorId> {
        let path = format!("/channels/{}/messages/{id}/thread", self.id);
        let route = "/channels/{channel}/messages/{message}/thread";
        let spec = RequestSpec::new(Method::POST, route, path)
            .json(&json!({"name":checked_name(title)?}))?;
        Ok(self.client.decode::<Created>(spec).await?.id())
    }
}

pub struct Thread<'a> {
    client: &'a Client,
    id: &'a MatadorId,
}

impl Client {
    pub fn thread<'a>(&'a self, id: &'a MatadorId) -> Thread<'a> {
        Thread { client: self, id }
    }
}

impl Thread<'_> {
    pub async fn join(&self) -> Result<()> {
        self.membership(Method::PUT).await
    }

    pub async fn leave(&self) -> Result<()> {
        self.membership(Method::DELETE).await
    }

    async fn membership(&self, method: Method) -> Result<()> {
        let path = format!("/threads/{}/me", self.id);
        self.client
            .execute(RequestSpec::new(method, "/threads/{thread}/me", path))
            .await
    }

    pub async fn rename(&self, title: &str) -> Result<()> {
        let path = format!("/threads/{}", self.id);
        let request = RequestSpec::new(Method::PATCH, "/threads/{thread}", path);
        self.client
            .execute(request.json(&json!({"name":checked_name(title)?}))?)
            .await
    }

    pub async fn delete(&self) -> Result<()> {
        let path = format!("/threads/{}", self.id);
        self.client
            .execute(RequestSpec::new(Method::DELETE, "/threads/{thread}", path))
            .await
    }
}
