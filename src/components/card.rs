use serde::{Serialize, Serializer};

use crate::components::LinkUrl;
use crate::error::{Error, Result};

#[must_use]
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Card {
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<LinkUrl>,
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<CardColor>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    fields: Vec<CardField>,
    #[serde(skip_serializing_if = "Option::is_none")]
    footer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    picture: Option<CardPicture>,
}

// Build a card in wire order; validate cross-field rules only once it is complete.
impl Card {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    pub fn url(mut self, url: &str) -> Result<Self> {
        self.url = Some(LinkUrl::parse(url)?);
        Ok(self)
    }

    pub fn color(mut self, color: &str) -> Result<Self> {
        self.color = Some(CardColor::parse(color)?);
        Ok(self)
    }

    pub fn field(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.fields.push(CardField::new(name, value));
        self
    }

    pub fn footer(mut self, footer: impl Into<String>) -> Self {
        self.footer = Some(footer.into());
        self
    }

    pub fn picture(mut self, picture: &str) -> Result<Self> {
        self.picture = Some(CardPicture::parse(picture)?);
        Ok(self)
    }

    pub fn validate(&self) -> Result<()> {
        if self
            .title
            .as_ref()
            .is_some_and(|title| !title.trim().is_empty())
            || self
                .text
                .as_ref()
                .is_some_and(|text| !text.trim().is_empty())
            || self.picture.is_some()
            || !self.fields.is_empty()
        {
            return Ok(());
        }
        Err(Error::InvalidCard)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CardField {
    pub name: String,
    pub value: String,
}

impl CardField {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardColor(String);

impl CardColor {
    pub fn parse(value: &str) -> Result<Self> {
        if !is_card_color(value) {
            return Err(Error::InvalidCardColor);
        }
        Ok(Self(value.to_owned()))
    }
}

impl Serialize for CardColor {
    fn serialize<SerializerType>(
        &self,
        serializer: SerializerType,
    ) -> std::result::Result<SerializerType::Ok, SerializerType::Error>
    where
        SerializerType: Serializer,
    {
        serializer.serialize_str(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardPicture(String);

impl CardPicture {
    pub fn parse(value: &str) -> Result<Self> {
        if value.trim().is_empty() || value.chars().any(char::is_control) {
            return Err(Error::InvalidCardPicture);
        }
        Ok(Self(value.to_owned()))
    }
}

impl Serialize for CardPicture {
    fn serialize<SerializerType>(
        &self,
        serializer: SerializerType,
    ) -> std::result::Result<SerializerType::Ok, SerializerType::Error>
    where
        SerializerType: Serializer,
    {
        serializer.serialize_str(&self.0)
    }
}

fn is_card_color(value: &str) -> bool {
    let Some(hex) = value.strip_prefix('#') else {
        return false;
    };
    hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
}
