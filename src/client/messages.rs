use super::{Client, RequestSpec};
use crate::Result;
use crate::ids::MatadorId;
use crate::messages::MessagePayload;
use reqwest::Method;

impl Client {
    pub async fn send_message(
        &self,
        channel_id: &MatadorId,
        message: &MessagePayload,
    ) -> Result<()> {
        message.validate_for(channel_id)?;
        self.channel_messages.wait_for_slot(channel_id).await;
        let path = format!("/channels/{channel_id}/messages");
        let request =
            RequestSpec::new(Method::POST, "/channels/{channel}/messages", path).json(message)?;
        self.send(request).await?;
        Ok(())
    }

    /// Patch a channel message. Omitted fields keep their current values.
    pub async fn edit_message(
        &self,
        channel_id: &MatadorId,
        message_id: &MatadorId,
        message: &MessagePayload,
    ) -> Result<()> {
        message.validate_for(channel_id)?;
        let path = format!("/channels/{channel_id}/messages/{message_id}");
        let request = RequestSpec::new(
            Method::PATCH,
            "/channels/{channel}/messages/{message}",
            path,
        )
        .json(message)?;
        self.send(request).await?;
        Ok(())
    }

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
        self.send(request).await?;
        Ok(())
    }
}
