use serde::Serialize;

#[must_use]
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CommandOption {
    name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    about: String,
    #[serde(skip_serializing_if = "CommandOptionKind::is_text")]
    kind: CommandOptionKind,
    #[serde(skip_serializing_if = "is_false")]
    required: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    choices: Vec<String>,
    #[serde(skip_serializing_if = "is_false")]
    suggest: bool,
}

impl CommandOption {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn new(name: impl Into<String>, kind: CommandOptionKind) -> Self {
        Self {
            name: name.into(),
            about: String::new(),
            kind,
            required: false,
            choices: Vec::new(),
            suggest: false,
        }
    }

    pub fn text(name: impl Into<String>) -> Self {
        Self::new(name, CommandOptionKind::Text)
    }

    pub fn about(mut self, about: impl Into<String>) -> Self {
        self.about = about.into();
        self
    }

    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    pub fn choices(mut self, choices: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.choices = choices.into_iter().map(Into::into).collect();
        self
    }

    pub fn suggested(mut self) -> Self {
        self.suggest = true;
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CommandOptionKind {
    #[default]
    Text,
    Number,
    Flag,
    Person,
    Channel,
    Role,
}

impl CommandOptionKind {
    fn is_text(&self) -> bool {
        matches!(self, Self::Text)
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}
