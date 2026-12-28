use serde::Serialize;

use crate::components::{ComponentId, validate_label};
use crate::error::{Error, Result};

const MAX_MENU_CHOICES: usize = 25;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Menu {
    id: ComponentId,
    #[serde(skip_serializing_if = "Option::is_none")]
    hint: Option<String>,
    choices: Vec<MenuChoice>,
}

impl Menu {
    pub fn new(id: ComponentId, hint: Option<String>, choices: Vec<MenuChoice>) -> Result<Self> {
        if choices.is_empty() || choices.len() > MAX_MENU_CHOICES {
            return Err(Error::InvalidMenuChoices);
        }
        Ok(Self { id, hint, choices })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MenuChoice {
    value: String,
    label: String,
}

impl MenuChoice {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Result<Self> {
        let value = value.into();
        let label = label.into();
        validate_label(&value)?;
        validate_label(&label)?;
        Ok(Self { value, label })
    }
}
