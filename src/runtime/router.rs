use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use super::Context;
use crate::commands::CommandKind;
use crate::components::ComponentId;
use crate::events::{InteractionEvent, InteractionKind};
use crate::{Command, Error, Reply, Result};

type Answer = Pin<Box<dyn Future<Output = Result<Reply>> + Send>>;
type Handler = Arc<dyn Fn(Context) -> Answer + Send + Sync>;

/// A route table and its matching registration payload. Clones share handlers.
#[derive(Clone, Default)]
pub struct Router {
    commands: Vec<Command>,
    routes: HashMap<InteractionKind, HashMap<String, Handler>>,
}

impl Router {
    pub fn new() -> Self {
        Self::default()
    }

    /// Define a chat command and handler together. Use `command` for typed options.
    pub fn chat<F, Fut>(&mut self, name: &str, about: &str, handler: F) -> Result<&mut Self>
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Reply>> + Send + 'static,
    {
        self.command(Command::chat(name, about), handler)
    }

    /// Commands in registration order. Component routes are not commands.
    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    /// Register one chat, person or message handler. A failed registration
    /// leaves both the original handler and command list intact.
    pub fn command<F, Fut>(&mut self, command: Command, handler: F) -> Result<&mut Self>
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Reply>> + Send + 'static,
    {
        command.validate()?;
        let kind = match command.kind() {
            CommandKind::Chat => InteractionKind::Chat,
            CommandKind::Person => InteractionKind::Person,
            CommandKind::Message => InteractionKind::Message,
        };
        self.bind(kind, command.name(), handler)?;
        self.commands.push(command);
        Ok(self)
    }

    /// Bind an exact button ID or a prefix such as `vote` for `vote:yes`.
    pub fn button<F, Fut>(&mut self, id: &str, handler: F) -> Result<&mut Self>
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Reply>> + Send + 'static,
    {
        self.bind(InteractionKind::Button, id, handler)
    }

    /// Read selected values with [`Context::values`].
    pub fn menu<F, Fut>(&mut self, id: &str, handler: F) -> Result<&mut Self>
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Reply>> + Send + 'static,
    {
        self.bind(InteractionKind::Menu, id, handler)
    }

    /// Read submitted fields with [`Context::text_option`].
    pub fn form<F, Fut>(&mut self, id: &str, handler: F) -> Result<&mut Self>
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Reply>> + Send + 'static,
    {
        self.bind(InteractionKind::Form, id, handler)
    }

    /// Suggestions use the full command name, never a component prefix.
    pub fn suggest<F, Fut>(&mut self, name: &str, handler: F) -> Result<&mut Self>
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Reply>> + Send + 'static,
    {
        self.bind(InteractionKind::Suggest, name, handler)
    }

    fn bind<F, Fut>(&mut self, kind: InteractionKind, name: &str, handler: F) -> Result<&mut Self>
    where
        F: Fn(Context) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Reply>> + Send + 'static,
    {
        let key = ComponentId::parse(name)?;
        match self.routes.entry(kind).or_default().entry(key.into()) {
            Entry::Occupied(_) => {
                return Err(Error::DuplicateRoute {
                    kind,
                    name: name.to_owned(),
                });
            }
            Entry::Vacant(entry) => entry.insert(Arc::new(move |ctx| Box::pin(handler(ctx)))),
        };
        Ok(self)
    }

    /// Dispatch locally without HTTP or a deadline. `None` lets an external
    /// event loop handle unmatched interactions without a second answer.
    pub async fn route(&self, event: &InteractionEvent) -> Result<Option<Reply>> {
        let Some(handler) = self.lookup(event) else {
            return Ok(None);
        };
        Self::invoke(handler, Context::new(event.clone())).await
    }

    /// Dispatch without copying the event's option map or selected values.
    pub async fn route_owned(&self, event: InteractionEvent) -> Result<Option<Reply>> {
        self.route_shared(Arc::new(event)).await
    }

    pub(super) async fn route_shared(&self, event: Arc<InteractionEvent>) -> Result<Option<Reply>> {
        let Some(handler) = self.lookup(&event) else {
            return Ok(None);
        };
        Self::invoke(handler, Context::shared(event)).await
    }

    async fn invoke(handler: &Handler, context: Context) -> Result<Option<Reply>> {
        let reply = handler(context).await?;
        reply.validate()?;
        Ok(Some(reply))
    }

    fn lookup(&self, event: &InteractionEvent) -> Option<&Handler> {
        let kind = event.kind?;
        let name = event.name.as_deref()?;
        let routes = self.routes.get(&kind)?;
        routes.get(name).or_else(|| match kind {
            InteractionKind::Button | InteractionKind::Menu | InteractionKind::Form => {
                routes.get(name.split_once(':')?.0)
            }
            _ => None,
        })
    }
}
