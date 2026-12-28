use serde::Serialize;

use crate::components::{ComponentId, validate_label};
use crate::error::{Error, Result};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Form {
    id: ComponentId,
    title: String,
    fields: Vec<FormField>,
}

impl Form {
    pub fn new(id: ComponentId, title: impl Into<String>, fields: Vec<FormField>) -> Result<Self> {
        let title = title.into();
        validate_label(&title)?;
        if fields.is_empty() {
            return Err(Error::InvalidForm);
        }
        Ok(Self { id, title, fields })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FormField {
    id: ComponentId,
    label: String,
    #[serde(skip_serializing_if = "is_false")]
    long: bool,
}

impl FormField {
    pub fn new(id: ComponentId, label: impl Into<String>, long: bool) -> Result<Self> {
        let label = label.into();
        validate_label(&label)?;
        Ok(Self { id, label, long })
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}
