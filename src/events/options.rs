use std::fmt;

use serde::de::value::MapAccessDeserializer;
use serde::de::{DeserializeSeed, Error, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};

#[derive(Clone, PartialEq)]
pub enum InteractionOptionValue {
    Text(String),
    Number(f64),
    Flag(bool),
}

impl fmt::Debug for InteractionOptionValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("InteractionOptionValue(<redacted>)")
    }
}

impl<'de> Deserialize<'de> for InteractionOptionValue {
    fn deserialize<D: Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        decoder.deserialize_any(Scalar)
    }
}

// Dispatch directly on the wire type instead of attempting each enum variant.
struct Scalar;

impl Visitor<'_> for Scalar {
    type Value = InteractionOptionValue;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a scalar option")
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
        Ok(InteractionOptionValue::Text(value.to_owned()))
    }

    fn visit_bool<E: Error>(self, value: bool) -> Result<Self::Value, E> {
        Ok(InteractionOptionValue::Flag(value))
    }

    fn visit_f64<E: Error>(self, value: f64) -> Result<Self::Value, E> {
        Ok(InteractionOptionValue::Number(value))
    }

    fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
        self.visit_f64(value as f64)
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
        self.visit_f64(value as f64)
    }
}

/// Normalized options from a command or form. Explicit nulls count as absent.
#[derive(Clone, Default, PartialEq)]
pub struct InteractionOptions {
    values: Vec<NamedOption>,
}

impl fmt::Debug for InteractionOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InteractionOptions")
            .field("len", &self.len())
            .finish_non_exhaustive()
    }
}

impl InteractionOptions {
    pub fn get(&self, name: &str) -> Option<&InteractionOptionValue> {
        let index = self
            .values
            .binary_search_by(|item| item.name.as_str().cmp(name))
            .ok()?;
        self.values[index].value.as_ref()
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

#[derive(Clone, Deserialize, PartialEq)]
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
        options.finish()
    }

    fn visit_seq<S: SeqAccess<'de>>(self, mut entries: S) -> Result<Self::Value, S::Error> {
        let mut options = OptionEntries::default();
        while let Some(entry) = entries.next_element_seed(OptionObject)? {
            options.insert(entry)?;
        }
        options.finish()
    }
}

#[derive(Default)]
struct OptionEntries(Vec<NamedOption>);

impl OptionEntries {
    fn insert<E: Error>(&mut self, entry: NamedOption) -> Result<(), E> {
        if self.0.len() == super::MAX_INTERACTION_ITEMS {
            return Err(E::custom("too many interaction options"));
        }
        if entry.name.trim().is_empty() || entry.name.chars().any(char::is_control) {
            return Err(E::custom("invalid option name"));
        }
        self.0.push(entry);
        Ok(())
    }

    fn finish<E: Error>(mut self) -> Result<InteractionOptions, E> {
        // Sort once for lookup; reject duplicate names before discarding nulls.
        self.0.sort_unstable_by(|a, b| a.name.cmp(&b.name));
        if self.0.windows(2).any(|pair| pair[0].name == pair[1].name) {
            return Err(E::custom("duplicate option name"));
        }
        self.0.retain(|entry| entry.value.is_some());
        Ok(InteractionOptions { values: self.0 })
    }
}
