use reqwest::Method;
use serde_json::json;

use super::request::encode_path_segment;
use super::{Client, RequestSpec, Server};
use crate::Result;
use crate::ids::MatadorId;
use crate::profile::Avatar;
use crate::resources::{Hook, Invite, checked_name};

impl Server<'_> {
    pub async fn invites(&self) -> Result<Vec<Invite>> {
        self.client.decode(self.invite_request(Method::GET)).await
    }

    pub async fn create_invite(&self) -> Result<Invite> {
        self.client
            .decode(self.invite_request(Method::POST).json(&json!({}))?)
            .await
    }

    fn invite_request(&self, method: Method) -> RequestSpec {
        let path = format!("/servers/{}/invites", self.id);
        RequestSpec::new(method, "/servers/{server}/invites", path).private_once()
    }

    /// List hook metadata only. Torero discards webhook keys and addresses.
    pub async fn hooks(&self) -> Result<Vec<Hook>> {
        let path = format!("/servers/{}/hooks", self.id);
        let spec = RequestSpec::new(Method::GET, "/servers/{server}/hooks", path);
        self.client.decode(spec.private_once()).await
    }

    /// Use the media name returned by `Client::upload_avatar`. Uploading does
    /// not change the account, and adding emoji does not edit a profile.
    pub async fn add_emoji(&self, name: &str, picture: &Avatar) -> Result<()> {
        let path = format!("/servers/{}/emoji", self.id);
        let spec = RequestSpec::new(Method::POST, "/servers/{server}/emoji", path);
        self.client
            .execute(spec.json(&json!({"name":checked_name(name)?,"picture":picture}))?)
            .await
    }

    pub async fn delete_emoji(&self, id: &MatadorId) -> Result<()> {
        let path = format!("/servers/{}/emoji/{id}", self.id);
        let spec = RequestSpec::new(Method::DELETE, "/servers/{server}/emoji/{emoji}", path);
        self.client.execute(spec).await
    }
}

impl Client {
    pub async fn revoke_invite(&self, invite: &Invite) -> Result<()> {
        let path = format!("/invites/{}", encode_path_segment(invite.code()));
        self.execute(RequestSpec::new(Method::DELETE, "/invites/{code}", path).private_once())
            .await
    }
}
