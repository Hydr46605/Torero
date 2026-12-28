mod button;
mod card;
mod form;
mod link;
mod menu;

pub use button::{Button, ButtonColor};
pub use card::{Card, CardColor, CardField, CardPicture};
pub use form::{Form, FormField};
pub use link::LinkUrl;
pub use menu::{Menu, MenuChoice};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

pub(crate) const MAX_CARDS: usize = 10;
pub(crate) const MAX_BUTTONS: usize = 25;
pub(crate) const MAX_MENUS: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ComponentId(String);

impl ComponentId {
    pub fn parse(value: &str) -> Result<Self> {
        if value.trim().is_empty() || value.chars().any(char::is_control) {
            return Err(Error::InvalidComponentId);
        }
        Ok(Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ComponentId {
    type Error = Error;

    fn try_from(value: String) -> Result<Self> {
        Self::parse(&value)
    }
}

impl From<ComponentId> for String {
    fn from(value: ComponentId) -> Self {
        value.0
    }
}

pub(crate) fn validate_label(value: &str) -> Result<()> {
    if value.trim().is_empty() || value.chars().any(char::is_control) {
        return Err(Error::InvalidComponentLabel);
    }
    Ok(())
}

pub(crate) fn validate_component_count(
    component: &'static str,
    count: usize,
    limit: usize,
) -> Result<()> {
    if count > limit {
        return Err(Error::InteractionComponentLimit {
            component,
            count,
            limit,
        });
    }
    Ok(())
}

pub(crate) fn validate_cards(cards: &[Card]) -> Result<()> {
    for card in cards {
        card.validate()?;
    }
    Ok(())
}
