use bytes::Bytes;
use reqwest::Method;

use super::{Channel, Client, RequestSpec};
use crate::ids::MatadorId;
use crate::messages::{Message, MessagePayload};
use crate::{Error, Result};

impl Channel<'_> {
    /// Return the message when supplied, or `None` for an empty success body.
    /// A malformed receipt does not mean the write failed. Never resend blindly.
    pub async fn send(&self, payload: &MessagePayload) -> Result<Option<Message>> {
        let body = self.client.post_message(self.id, payload).await?;
        self.receipt(&body, None)
    }

    /// Edit an existing message and check any returned channel and message IDs.
    pub async fn edit_message(
        &self,
        id: &MatadorId,
        payload: &MessagePayload,
    ) -> Result<Option<Message>> {
        let body = self.client.patch_message(self.id, id, payload).await?;
        self.receipt(&body, Some(id))
    }

    fn receipt(&self, body: &[u8], expected: Option<&MatadorId>) -> Result<Option<Message>> {
        if body.is_empty() {
            return Ok(None);
        }
        if !body.trim_ascii_start().starts_with(b"{") {
            return Err(Error::InvalidInput("expected a message receipt object"));
        }
        let message: Message = serde_json::from_slice(body)?;
        if message.channel_id != *self.id || expected.is_some_and(|id| id != &message.id) {
            return Err(Error::InvalidInput("message receipt outside request scope"));
        }
        Ok(Some(message))
    }
}

impl Client {
    pub async fn send_message(
        &self,
        channel_id: &MatadorId,
        message: &MessagePayload,
    ) -> Result<()> {
        self.post_message(channel_id, message).await.map(drop)
    }

    async fn post_message(
        &self,
        channel_id: &MatadorId,
        message: &MessagePayload,
    ) -> Result<Bytes> {
        message.validate_for(channel_id)?;
        self.channel_messages.wait_for_slot(channel_id).await;
        let path = format!("/channels/{channel_id}/messages");
        let request =
            RequestSpec::new(Method::POST, "/channels/{channel}/messages", path).json(message)?;
        self.send(request).await
    }

    /// Patch a channel message. Omitted fields keep their current values.
    pub async fn edit_message(
        &self,
        channel_id: &MatadorId,
        message_id: &MatadorId,
        message: &MessagePayload,
    ) -> Result<()> {
        self.patch_message(channel_id, message_id, message)
            .await
            .map(drop)
    }

    async fn patch_message(
        &self,
        channel_id: &MatadorId,
        message_id: &MatadorId,
        message: &MessagePayload,
    ) -> Result<Bytes> {
        message.validate_edit()?;
        let path = format!("/channels/{channel_id}/messages/{message_id}");
        let request = RequestSpec::new(
            Method::PATCH,
            "/channels/{channel}/messages/{message}",
            path,
        )
        .json(message)?;
        self.send(request).await
    }

    /// Submit one deletion. Check the channel before deciding whether to try again.
    pub async fn delete_message(
        &self,
        channel_id: &MatadorId,
        message_id: &MatadorId,
    ) -> Result<()> {
        let path = format!("/channels/{channel_id}/messages/{message_id}");
        let request = RequestSpec::new(
            Method::DELETE,
            "/channels/{channel}/messages/{message}",
            path,
        );
        self.execute(request.private_once()).await
    }
}
