use serde::{Deserialize, Serialize};

use crate::components::{
    Button, Card, MAX_BUTTONS, MAX_CARDS, MAX_MENUS, Menu, validate_cards, validate_component_count,
};
use crate::error::Result;
use crate::ids::MatadorId;

/// A channel message. Content may be absent without the message-content switch.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct Message {
    pub id: MatadorId,
    pub channel_id: MatadorId,
    pub content: Option<String>,
    pub author: Option<Author>,
}

impl std::fmt::Debug for Message {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Message")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[non_exhaustive]
pub struct Author {
    pub id: MatadorId,
}

/// Choose a single pagination direction. The SDK never auto-fetches more pages.
#[derive(Debug, Default)]
pub enum MessagePage {
    #[default]
    Latest,
    Before(MatadorId),
    After(MatadorId),
    Around(MatadorId),
}

#[must_use]
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct MessagePayload {
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to: Option<MatadorId>,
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
}

impl MessagePayload {
    pub fn replying_to(mut self, id: MatadorId) -> Self {
        self.reply_to = Some(id);
        self
    }

    pub fn new(content: impl Into<String>) -> Self {
        Self::default().with_content(content)
    }

    pub fn with_content(mut self, content: impl Into<String>) -> Self {
        self.content = Some(content.into());
        self
    }

    /// On PATCH, `false` removes existing automatic link previews.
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

    pub fn validate(&self) -> Result<()> {
        validate_component_count("cards", self.cards.len(), MAX_CARDS)?;
        validate_component_count("buttons", self.buttons.len(), MAX_BUTTONS)?;
        validate_component_count("menus", self.menus.len(), MAX_MENUS)?;
        validate_cards(&self.cards)
    }
}
