use reqwest::Method;
use serde_json::json;

use super::{RequestSpec, Server};
use crate::commands::PermissionMask;
use crate::ids::MatadorId;
use crate::resources::{Created, RolePatch, checked_name};
use crate::{Error, Result};

impl Server<'_> {
    pub async fn create_role(&self, name: &str, permissions: PermissionMask) -> Result<MatadorId> {
        let path = format!("/servers/{}/roles", self.id);
        let body = json!({"name":checked_name(name)?, "permissions":permissions});
        let spec = RequestSpec::new(Method::POST, "/servers/{server}/roles", path)
            .private_once()
            .json(&body)?;
        Ok(self.client.decode::<Created>(spec).await?.id())
    }

    pub async fn rename_role(&self, role: &MatadorId, name: &str) -> Result<()> {
        self.edit_role(
            role,
            &RolePatch {
                name: Some(name.into()),
                ..Default::default()
            },
        )
        .await
    }

    /// Update a role in this server. A zero permission mask explicitly removes all bits.
    pub async fn edit_role(&self, role: &MatadorId, patch: &RolePatch) -> Result<()> {
        if let Some(name) = &patch.name {
            checked_name(name)?;
        } else if patch.permissions.is_none()
            && patch.hoist.is_none()
            && patch.mentionable.is_none()
        {
            return Err(Error::InvalidInput("empty role edit"));
        }
        self.client
            .execute(self.role(Method::PATCH, role).private_once().json(patch)?)
            .await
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
    /// Fresh role evidence from the server, not a cached snapshot. Requires
    /// the server members toggle; hidden or mismatched evidence is an error.
    pub async fn roles(&self) -> Result<Vec<MatadorId>> {
        let path = format!("/servers/{}/members/{}", self.server.id, self.person);
        let raw: Box<serde_json::value::RawValue> = self
            .server
            .client
            .decode(
                RequestSpec::new(Method::GET, "/servers/{server}/members/{person}", path)
                    .private_once(),
            )
            .await?;
        crate::events::member_roles(self.server.id, &self.person, &raw)
    }

    /// Set a nonempty server nickname without changing account profile fields.
    pub async fn set_nickname(&self, nick: &str) -> Result<()> {
        let path = format!("/servers/{}/members/{}", self.server.id, self.person);
        let spec = RequestSpec::new(Method::PATCH, "/servers/{server}/members/{person}", path);
        self.server
            .client
            .execute(
                spec.private_once()
                    .json(&json!({"nick":checked_name(nick)?}))?,
            )
            .await
    }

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
            .execute(RequestSpec::new(method, route, path).private_once())
            .await
    }

    pub async fn kick(&self) -> Result<()> {
        let path = format!("/servers/{}/members/{}", self.server.id, self.person);
        let request = RequestSpec::new(Method::DELETE, "/servers/{server}/members/{person}", path);
        self.server.client.execute(request.private_once()).await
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
        self.server.client.execute(request.private_once()).await
    }
}
