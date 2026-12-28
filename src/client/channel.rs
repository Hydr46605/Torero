use reqwest::Method;

use super::request::encode_path_segment;
use super::{Client, RequestSpec};
use crate::ids::MatadorId;
use crate::messages::{Message, MessagePage};
use crate::{Error, Result};

impl Client {
    /// Fetch one page. Do not assume every message includes readable content.
    pub async fn messages(&self, channel: &MatadorId, page: MessagePage) -> Result<Vec<Message>> {
        let path = format!("/channels/{channel}/messages");
        let request = RequestSpec::new(Method::GET, "/channels/{channel}/messages", path);
        let request = match page {
            MessagePage::Latest => request,
            MessagePage::Before(id) => request.query("before", id.as_str()),
            MessagePage::After(id) => request.query("after", id.as_str()),
            MessagePage::Around(id) => request.query("around", id.as_str()),
        };
        Ok(serde_json::from_slice(&self.send(request).await?)?)
    }

    /// Send a single typing indicator. Does not start a background task.
    pub async fn typing(&self, channel: &MatadorId) -> Result<()> {
        let path = format!("/channels/{channel}/typing");
        self.send(RequestSpec::new(
            Method::POST,
            "/channels/{channel}/typing",
            path,
        ))
        .await?;
        Ok(())
    }

    pub async fn pin(&self, message: &Message) -> Result<()> {
        self.change_pin(Method::PUT, message).await
    }

    pub async fn unpin(&self, message: &Message) -> Result<()> {
        self.change_pin(Method::DELETE, message).await
    }

    async fn change_pin(&self, method: Method, message: &Message) -> Result<()> {
        let path = format!("/channels/{}/pins/{}", message.channel_id, message.id);
        self.send(RequestSpec::new(
            method,
            "/channels/{channel}/pins/{message}",
            path,
        ))
        .await?;
        Ok(())
    }

    pub async fn react(&self, message: &Message, emoji: &str) -> Result<()> {
        self.change_reaction(Method::PUT, message, emoji).await
    }

    pub async fn unreact(&self, message: &Message, emoji: &str) -> Result<()> {
        self.change_reaction(Method::DELETE, message, emoji).await
    }

    async fn change_reaction(&self, method: Method, message: &Message, emoji: &str) -> Result<()> {
        if matches!(emoji, "" | "." | "..")
            || emoji.chars().any(|c| c.is_control() || c.is_whitespace())
        {
            return Err(Error::InvalidReaction);
        }
        let path = format!(
            "/channels/{}/messages/{}/reactions/{}",
            message.channel_id,
            message.id,
            encode_path_segment(emoji)
        );
        let route = "/channels/{channel}/messages/{message}/reactions/{emoji}";
        self.send(RequestSpec::new(method, route, path)).await?;
        Ok(())
    }
}
