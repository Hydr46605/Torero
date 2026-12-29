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

/// A poll with ordered choices. Vote indices start at zero.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Poll {
    question: String,
    choices: Vec<String>,
    hours: u32,
}

impl Poll {
    pub fn new(question: &str, choices: &[&str], hours: u32) -> Result<Self> {
        let mut unique = std::collections::HashSet::new();
        if question.trim().is_empty()
            || hours == 0
            || choices.len() < 2
            || choices
                .iter()
                .any(|s| s.trim().is_empty() || !unique.insert(s.trim()))
        {
            return Err(crate::Error::InvalidInput(
                "poll needs a question, distinct choices and a positive duration",
            ));
        }
        Ok(Self {
            question: question.to_owned(),
            choices: choices.iter().map(|s| s.to_string()).collect(),
            hours,
        })
    }
}

/// A file returned by a channel upload. Only the file ID goes on the wire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attachment {
    channel: MatadorId,
    id: MatadorId,
}

impl Attachment {
    pub(crate) fn new(channel: MatadorId, id: MatadorId) -> Self {
        Self { channel, id }
    }

    pub fn id(&self) -> &MatadorId {
        &self.id
    }
}

impl Serialize for Attachment {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(self.id.as_str())
    }
}

#[must_use]
#[derive(Clone, Default, PartialEq, Serialize)]
pub struct MessagePayload {
    #[serde(skip_serializing_if = "Option::is_none")]
    poll: Option<Poll>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    files: Vec<Attachment>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to: Option<MatadorId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    previews: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cards: Option<Vec<Card>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    buttons: Option<Vec<Button>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    menus: Option<Vec<Menu>>,
}

impl std::fmt::Debug for MessagePayload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MessagePayload")
            .field("files", &self.files.len())
            .field("cards", &self.cards.as_ref().map(Vec::len))
            .finish_non_exhaustive()
    }
}

impl MessagePayload {
    pub fn with_poll(mut self, poll: Poll) -> Self {
        self.poll = Some(poll);
        self
    }

    pub(crate) fn validate_edit(&self) -> Result<()> {
        if !self.files.is_empty() || self.reply_to.is_some() {
            return Err(crate::Error::InvalidInput(
                "edits cannot change files or reply targets",
            ));
        }
        self.validate()
    }

    pub fn with_file(mut self, file: Attachment) -> Self {
        self.files.push(file);
        self
    }

    pub(crate) fn validate_for(&self, channel: &MatadorId) -> Result<()> {
        if self.files.iter().any(|file| &file.channel != channel) {
            return Err(crate::Error::InvalidInput(
                "attachment belongs to another channel",
            ));
        }
        self.validate()
    }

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
        self.cards.get_or_insert_default().push(card);
        self
    }

    pub fn with_button(mut self, button: Button) -> Self {
        self.buttons.get_or_insert_default().push(button);
        self
    }

    pub fn with_menu(mut self, menu: Menu) -> Self {
        self.menus.get_or_insert_default().push(menu);
        self
    }

    /// Send `cards: []` on edit. Omitting this field preserves existing cards.
    pub fn clear_cards(mut self) -> Self {
        self.cards = Some(Vec::new());
        self
    }

    /// Send `buttons: []` on edit.
    pub fn clear_buttons(mut self) -> Self {
        self.buttons = Some(Vec::new());
        self
    }

    /// Send `menus: []` on edit.
    pub fn clear_menus(mut self) -> Self {
        self.menus = Some(Vec::new());
        self
    }

    pub fn validate(&self) -> Result<()> {
        let cards = self.cards.as_deref().unwrap_or_default();
        validate_component_count("cards", cards.len(), MAX_CARDS)?;
        validate_component_count(
            "buttons",
            self.buttons.as_ref().map_or(0, Vec::len),
            MAX_BUTTONS,
        )?;
        validate_component_count("menus", self.menus.as_ref().map_or(0, Vec::len), MAX_MENUS)?;
        validate_cards(cards)
    }
}
