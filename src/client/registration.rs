use std::collections::HashSet;

use reqwest::Method;

use super::{Client, RequestSpec};
use crate::commands::{Command, RegisteredCommand, Scope};
use crate::ids::MatadorId;
use crate::{Error, Result};

fn validate_catalog(commands: &[Command]) -> Result<()> {
    let mut seen = HashSet::new();
    for command in commands {
        command.validate()?;
        if !seen.insert((command.kind(), command.name())) {
            return Err(Error::InvalidCommand);
        }
    }
    Ok(())
}

impl Client {
    /// Add one command without replacing the rest of the scope. Not retried.
    pub async fn create_command(
        &self,
        app: &MatadorId,
        command: &Command,
        scope: &Scope,
    ) -> Result<()> {
        command.validate()?;
        let path = format!("/apps/{app}/commands");
        let mut request =
            RequestSpec::new(Method::POST, "/apps/{app}/commands", path).json(command)?;
        if let Scope::Server(server) = scope {
            request = request.query("server", server.as_str());
        }
        self.execute(request).await
    }

    /// Replace the entire command list in one scope. An empty slice clears it.
    pub async fn replace_commands(
        &self,
        application_id: &MatadorId,
        commands: &[Command],
        scope: &Scope,
    ) -> Result<()> {
        validate_catalog(commands)?;
        let path = format!("/apps/{application_id}/commands");
        let mut request =
            RequestSpec::new(Method::PUT, "/apps/{app}/commands", path).json(commands)?;
        if let Scope::Server(server_id) = scope {
            request = request.query("server", server_id.as_str());
        }
        self.send(request).await?;
        Ok(())
    }

    pub async fn fetch_commands(
        &self,
        application_id: &MatadorId,
    ) -> Result<Vec<RegisteredCommand>> {
        let path = format!("/apps/{application_id}/commands");
        let request = RequestSpec::new(Method::GET, "/apps/{app}/commands", path);
        let body = self.send(request).await?;
        Ok(serde_json::from_slice(&body)?)
    }

    pub async fn delete_command(
        &self,
        application_id: &MatadorId,
        command_id: &MatadorId,
    ) -> Result<()> {
        let path = format!("/apps/{application_id}/commands/{command_id}");
        let request = RequestSpec::new(Method::DELETE, "/apps/{app}/commands/{command}", path);
        self.send(request).await?;
        Ok(())
    }
}
