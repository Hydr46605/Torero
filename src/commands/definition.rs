use std::collections::HashSet;

use serde::Serialize;

use crate::commands::{CommandOption, PermissionMask};
use crate::{Error, Result};

#[must_use]
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Command {
    name: String,
    about: String,
    #[serde(skip_serializing_if = "CommandKind::is_chat")]
    kind: CommandKind,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    options: Vec<CommandOption>,
    #[serde(skip_serializing_if = "PermissionMask::is_zero")]
    needs: PermissionMask,
}

// All constructors share the same wire object and validation rules.
impl Command {
    /// Validate names without assuming Discord's grammar or case rules.
    pub fn validate(&self) -> Result<()> {
        let mut seen = HashSet::new();
        let valid = |s: &str| !s.trim().is_empty() && !s.chars().any(char::is_control);
        if !valid(&self.name)
            || self
                .options
                .iter()
                .any(|o| !valid(o.name()) || !seen.insert(o.name()))
        {
            return Err(Error::InvalidCommand);
        }
        Ok(())
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn description(&self) -> &str {
        &self.about
    }

    pub fn kind(&self) -> CommandKind {
        self.kind
    }

    pub fn is_restricted(&self) -> bool {
        !self.needs.is_zero()
    }

    pub fn chat(name: impl Into<String>, about: impl Into<String>) -> Self {
        Self::new(name, about, CommandKind::Chat)
    }

    pub fn message(name: impl Into<String>, about: impl Into<String>) -> Self {
        Self::new(name, about, CommandKind::Message)
    }

    pub fn person(name: impl Into<String>, about: impl Into<String>) -> Self {
        Self::new(name, about, CommandKind::Person)
    }

    pub fn with_option(mut self, option: CommandOption) -> Self {
        self.options.push(option);
        self
    }

    pub fn needs(mut self, permissions: PermissionMask) -> Self {
        self.needs = permissions;
        self
    }

    fn new(name: impl Into<String>, about: impl Into<String>, kind: CommandKind) -> Self {
        Self {
            name: name.into(),
            about: about.into(),
            kind,
            options: Vec::new(),
            needs: PermissionMask::zero(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CommandKind {
    #[default]
    Chat,
    Message,
    Person,
}

impl CommandKind {
    fn is_chat(&self) -> bool {
        matches!(self, Self::Chat)
    }
}
