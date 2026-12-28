use std::collections::BTreeMap;
use std::fmt;

use serde::de::value::MapAccessDeserializer;
use serde::de::{DeserializeSeed, Error, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum InteractionOptionValue {
    Text(String),
    Number(f64),
    Flag(bool),
}

/// Normalized options from a command or form. Explicit nulls count as absent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InteractionOptions {
    values: BTreeMap<String, InteractionOptionValue>,
}

impl InteractionOptions {
    pub fn get(&self, name: &str) -> Option<&InteractionOptionValue> {
        self.values.get(name)
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

impl<'de> Deserialize<'de> for InteractionOptions {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(OptionsVisitor)
    }
}

#[derive(Deserialize)]
struct NamedOption {
    #[serde(alias = "id")]
    name: String,
    #[serde(deserialize_with = "Option::deserialize")]
    value: Option<InteractionOptionValue>,
}

// Serde's struct decoder also accepts positional arrays. Matador entries must be objects.
struct OptionObject;

impl<'de> DeserializeSeed<'de> for OptionObject {
    type Value = NamedOption;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<NamedOption, D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for OptionObject {
    type Value = NamedOption;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a named option object")
    }

    fn visit_map<M: MapAccess<'de>>(self, fields: M) -> Result<NamedOption, M::Error> {
        NamedOption::deserialize(MapAccessDeserializer::new(fields))
    }
}

// Read keys directly: serde_json::Value would silently overwrite duplicate keys.
struct OptionsVisitor;

impl<'de> Visitor<'de> for OptionsVisitor {
    type Value = InteractionOptions;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an option map, an array of named options or null")
    }

    fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
        Ok(InteractionOptions::default())
    }

    fn visit_map<M: MapAccess<'de>>(self, mut entries: M) -> Result<Self::Value, M::Error> {
        let mut options = OptionEntries::default();
        while let Some((name, value)) = entries.next_entry()? {
            options.insert(NamedOption { name, value })?;
        }
        Ok(options.finish())
    }

    fn visit_seq<S: SeqAccess<'de>>(self, mut entries: S) -> Result<Self::Value, S::Error> {
        let mut options = OptionEntries::default();
        while let Some(entry) = entries.next_element_seed(OptionObject)? {
            options.insert(entry)?;
        }
        Ok(options.finish())
    }
}

#[derive(Default)]
struct OptionEntries(BTreeMap<String, Option<InteractionOptionValue>>);

impl OptionEntries {
    fn insert<E: Error>(&mut self, entry: NamedOption) -> Result<(), E> {
        if entry.name.trim().is_empty() || entry.name.chars().any(char::is_control) {
            return Err(E::custom("invalid option name"));
        }
        if self.0.insert(entry.name, entry.value).is_some() {
            return Err(E::custom("duplicate option name"));
        }
        Ok(())
    }

    fn finish(self) -> InteractionOptions {
        let values = self
            .0
            .into_iter()
            .filter_map(|(name, value)| value.map(|value| (name, value)))
            .collect();
        InteractionOptions { values }
    }
}
