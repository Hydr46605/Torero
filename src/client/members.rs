use reqwest::Method;
use serde_json::json;

use super::{RequestSpec, Server};
use crate::Result;
use crate::commands::PermissionMask;
use crate::ids::MatadorId;
use crate::resources::{Created, checked_name};

impl Server<'_> {
    pub async fn create_role(&self, name: &str, permissions: PermissionMask) -> Result<MatadorId> {
        let path = format!("/servers/{}/roles", self.id);
        let body = json!({"name":checked_name(name)?, "permissions":permissions});
        let spec = RequestSpec::new(Method::POST, "/servers/{server}/roles", path).json(&body)?;
        Ok(self.client.decode::<Created>(spec).await?.id())
    }

    pub async fn rename_role(&self, role: &MatadorId, name: &str) -> Result<()> {
        let request = self
            .role(Method::PATCH, role)
            .json(&json!({"name":checked_name(name)?}))?;
        self.client.execute(request).await
    }

    pub async fn delete_role(&self, role: &MatadorId) -> Result<()> {
        self.client.execute(self.role(Method::DELETE, role)).await
    }

    fn role(&self, method: Method, role: &MatadorId) -> RequestSpec {
        let path = format!("/servers/{}/roles/{role}", self.id);
        RequestSpec::new(method, "/servers/{server}/roles/{role}", path)
    }

    /// Bind the member to this server before granting or removing a role.
    pub fn member(&self, person: MatadorId) -> Member<'_> {
        Member {
            server: self,
            person,
        }
    }
}

pub struct Member<'a> {
    server: &'a Server<'a>,
    person: MatadorId,
}

impl Member<'_> {
    pub async fn grant_role(&self, role: &MatadorId) -> Result<()> {
        self.change_role(Method::PUT, role).await
    }

    pub async fn revoke_role(&self, role: &MatadorId) -> Result<()> {
        self.change_role(Method::DELETE, role).await
    }

    async fn change_role(&self, method: Method, role: &MatadorId) -> Result<()> {
        let path = format!(
            "/servers/{}/members/{}/roles/{role}",
            self.server.id, self.person
        );
        let route = "/servers/{server}/members/{person}/roles/{role}";
        self.server
            .client
            .execute(RequestSpec::new(method, route, path))
            .await
    }

    pub async fn kick(&self) -> Result<()> {
        let path = format!("/servers/{}/members/{}", self.server.id, self.person);
        let request = RequestSpec::new(Method::DELETE, "/servers/{server}/members/{person}", path);
        self.server.client.execute(request).await
    }

    pub async fn ban(&self) -> Result<()> {
        self.change_ban(Method::PUT).await
    }

    pub async fn unban(&self) -> Result<()> {
        self.change_ban(Method::DELETE).await
    }

    async fn change_ban(&self, method: Method) -> Result<()> {
        let path = format!("/servers/{}/bans/{}", self.server.id, self.person);
        let request = RequestSpec::new(method, "/servers/{server}/bans/{person}", path);
        self.server.client.execute(request).await
    }
}
