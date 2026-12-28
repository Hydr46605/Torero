use std::fmt;

use serde::Serialize;

use crate::components::{
    Button, Card, Form, MAX_BUTTONS, MAX_CARDS, MAX_MENUS, Menu, validate_cards,
    validate_component_count,
};
use crate::error::Result;

#[must_use]
#[derive(Clone, Default, PartialEq, Serialize)]
pub struct Reply {
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    previews: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    cards: Vec<Card>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    buttons: Vec<Button>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    menus: Vec<Menu>,
    #[serde(skip_serializing_if = "is_false")]
    private: bool,
    #[serde(skip_serializing_if = "is_false")]
    wait: bool,
    #[serde(skip_serializing_if = "is_false")]
    update: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    form: Option<Form>,
    #[serde(skip_serializing_if = "Option::is_none")]
    choices: Option<Vec<String>>,
}

impl fmt::Debug for Reply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reply")
            .field("private", &self.private)
            .field("wait", &self.wait)
            .field("update", &self.update)
            .finish_non_exhaustive()
    }
}

impl Reply {
    pub fn public_message(content: impl Into<String>) -> Self {
        Self::default().with_content(content)
    }

    pub fn private_message(content: impl Into<String>) -> Self {
        Self::public_message(content).private()
    }

    pub fn working() -> Self {
        Self::default().wait()
    }

    pub fn suggestions<Choice>(choices: impl IntoIterator<Item = Choice>) -> Self
    where
        Choice: Into<String>,
    {
        Self {
            choices: Some(choices.into_iter().map(Into::into).collect()),
            ..Self::default()
        }
    }

    pub fn with_content(mut self, content: impl Into<String>) -> Self {
        self.content = Some(content.into());
        self
    }

    pub fn without_previews(mut self) -> Self {
        self.previews = Some(false);
        self
    }

    pub fn with_card(mut self, card: Card) -> Self {
        self.cards.push(card);
        self
    }

    pub fn with_button(mut self, button: Button) -> Self {
        self.buttons.push(button);
        self
    }

    pub fn with_menu(mut self, menu: Menu) -> Self {
        self.menus.push(menu);
        self
    }

    pub fn with_form(mut self, form: Form) -> Self {
        self.form = Some(form);
        self
    }

    pub fn private(mut self) -> Self {
        self.private = true;
        self
    }

    pub fn wait(mut self) -> Self {
        self.wait = true;
        self
    }

    pub fn update(mut self) -> Self {
        self.update = true;
        self
    }

    pub fn content(&self) -> Option<&str> {
        self.content.as_deref()
    }

    pub fn is_private(&self) -> bool {
        self.private
    }

    pub fn validate(&self) -> Result<()> {
        validate_component_count("cards", self.cards.len(), MAX_CARDS)?;
        validate_component_count("buttons", self.buttons.len(), MAX_BUTTONS)?;
        validate_component_count("menus", self.menus.len(), MAX_MENUS)?;
        validate_cards(&self.cards)
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}
