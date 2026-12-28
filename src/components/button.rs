use serde::Serialize;

use crate::components::{ComponentId, LinkUrl, validate_label};
use crate::error::Result;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Button {
    Action(ActionButton),
    Link(LinkButton),
}

/// Matador's named action colors are distinct from the `main` emphasis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ButtonColor {
    Red,
    Green,
    Blue,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
enum ActionStyle {
    Plain {},
    Main { main: bool },
    Colored { color: ButtonColor },
}

impl Button {
    pub fn action(id: ComponentId, label: impl Into<String>) -> Result<Self> {
        Self::styled(id, label, ActionStyle::Plain {})
    }

    pub fn main_action(id: ComponentId, label: impl Into<String>) -> Result<Self> {
        Self::styled(id, label, ActionStyle::Main { main: true })
    }

    pub fn colored_action(
        id: ComponentId,
        label: impl Into<String>,
        color: ButtonColor,
    ) -> Result<Self> {
        Self::styled(id, label, ActionStyle::Colored { color })
    }

    fn styled(id: ComponentId, label: impl Into<String>, style: ActionStyle) -> Result<Self> {
        let label = label.into();
        validate_label(&label)?;
        Ok(Self::Action(ActionButton { id, label, style }))
    }

    pub fn link(label: impl Into<String>, url: &str) -> Result<Self> {
        Ok(Self::Link(LinkButton::new(label, url)?))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ActionButton {
    id: ComponentId,
    label: String,
    #[serde(flatten)]
    style: ActionStyle,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LinkButton {
    label: String,
    url: LinkUrl,
}

impl LinkButton {
    fn new(label: impl Into<String>, url: &str) -> Result<Self> {
        let label = label.into();
        validate_label(&label)?;
        Ok(Self {
            label,
            url: LinkUrl::parse(url)?,
        })
    }
}
