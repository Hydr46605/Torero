use reqwest::Method;
use serde_json::json;

use super::delivery::distinct_ids;
use super::{Client, RequestSpec};
use crate::Result;
use crate::ids::MatadorId;
use crate::resources::Created;

/// An existing DM or group conversation, independent of server membership.
pub struct Conversation<'a> {
    client: &'a Client,
    id: &'a MatadorId,
}

impl Client {
    /// Open a conversation without sending a message or ringing the recipients.
    pub async fn open_dm(&self, users: &[MatadorId]) -> Result<MatadorId> {
        distinct_ids(users)?;
        let spec = RequestSpec::new(Method::POST, "/dms", "/dms")
            .private_once()
            .json(&json!({"users":users}))?;
        Ok(self.decode::<Created>(spec).await?.id())
    }

    pub fn dm<'a>(&'a self, id: &'a MatadorId) -> Conversation<'a> {
        Conversation { client: self, id }
    }
}

impl Conversation<'_> {
    pub async fn add_person(&self, person: &MatadorId) -> Result<()> {
        self.membership(Method::PUT, person).await
    }

    pub async fn remove_person(&self, person: &MatadorId) -> Result<()> {
        self.membership(Method::DELETE, person).await
    }

    async fn membership(&self, method: Method, person: &MatadorId) -> Result<()> {
        let path = format!("/dms/{}/users/{person}", self.id);
        let spec = RequestSpec::new(method, "/dms/{dm}/users/{person}", path);
        self.client.execute(spec).await
    }

    pub async fn leave(&self) -> Result<()> {
        let path = format!("/dms/{}", self.id);
        self.client
            .execute(RequestSpec::new(Method::DELETE, "/dms/{dm}", path))
            .await
    }
}
