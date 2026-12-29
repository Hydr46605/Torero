use serde::Deserialize;
use serde_json::value::RawValue;

use super::{Channel, RequestSpec};
use crate::ids::MatadorId;
use crate::messages::Message;
use crate::resources::ThreadSummary;
use crate::{Error, Result};

#[derive(Deserialize)]
struct SearchHit<'a> {
    id: Option<MatadorId>,
    channel_id: Option<MatadorId>,
    #[serde(borrow)]
    message: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct ThreadRow<'a> {
    id: Option<MatadorId>,
    parent_id: Option<MatadorId>,
    #[serde(borrow)]
    channel: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct ThreadChannel {
    id: MatadorId,
    name: Option<String>,
    parent_id: Option<MatadorId>,
}

// Require named fields and preserve duplicate-key errors in nested objects.
fn row<'a, T: Deserialize<'a>>(raw: &'a RawValue) -> Result<T> {
    if !raw.get().starts_with('{') {
        return Err(Error::InvalidInput("expected a channel result object"));
    }
    Ok(serde_json::from_str(raw.get())?)
}

impl Channel<'_> {
    pub(super) async fn message_page(&self, spec: RequestSpec) -> Result<Vec<Message>> {
        let messages: Vec<Message> = self.client.decode(spec).await?;
        if messages
            .iter()
            .any(|message| message.channel_id != *self.id)
        {
            return Err(Error::InvalidInput("message page outside request scope"));
        }
        Ok(messages)
    }

    pub(super) async fn search_page(&self, spec: RequestSpec) -> Result<Vec<Message>> {
        let body = self.client.send(spec).await?;
        let hits: Vec<&RawValue> = serde_json::from_slice(&body)?;
        hits.into_iter()
            .map(|raw| {
                let hit: SearchHit<'_> = row(raw)?;
                let message: Message = row(hit.message.unwrap_or(raw))?;
                if message.channel_id != *self.id
                    || hit.channel_id.is_some_and(|id| id != *self.id)
                    || hit.id.is_some_and(|id| id != message.id)
                {
                    return Err(Error::InvalidInput("search result outside request scope"));
                }
                Ok(message)
            })
            .collect()
    }

    pub(super) async fn thread_page(&self, spec: RequestSpec) -> Result<Vec<ThreadSummary>> {
        let body = self.client.send(spec).await?;
        let threads: Vec<&RawValue> = serde_json::from_slice(&body)?;
        threads
            .into_iter()
            .map(|raw| {
                let outer: ThreadRow<'_> = row(raw)?;
                let thread: ThreadChannel = row(outer.channel.unwrap_or(raw))?;
                if outer.id.is_some_and(|id| id != thread.id)
                    || [outer.parent_id, thread.parent_id]
                        .into_iter()
                        .flatten()
                        .any(|parent| parent != *self.id)
                {
                    return Err(Error::InvalidInput("thread outside request scope"));
                }
                Ok(ThreadSummary {
                    id: thread.id,
                    name: thread.name,
                })
            })
            .collect()
    }
}
