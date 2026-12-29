use reqwest::Method;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::{Client, RequestSpec};
use crate::ids::MatadorId;
use crate::messages::Author;
use crate::{Error, Result};

/// One-page reads. None of these requests marks activity as seen.
pub struct Home<'a>(&'a Client);

/// A projection of a Home post, distinct from a channel message.
#[derive(Deserialize)]
#[non_exhaustive]
pub struct HomePost {
    pub id: MatadorId,
    pub author: Option<Author>,
    pub content: Option<String>,
}

impl std::fmt::Debug for HomePost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HomePost(<redacted>)")
    }
}

/// One requested post with the replies supplied by Matador.
#[derive(Deserialize)]
#[non_exhaustive]
pub struct PostThread {
    pub post: HomePost,
    pub replies: Vec<HomePost>,
}

impl std::fmt::Debug for PostThread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PostThread")
            .field("replies", &self.replies.len())
            .finish()
    }
}

impl Client {
    /// Borrow the signed-in bot's Home and activity endpoints.
    pub fn home(&self) -> Home<'_> {
        Home(self)
    }
}

impl Home<'_> {
    /// Read one post. A response naming a different root post is rejected.
    pub async fn post(&self, id: &MatadorId) -> Result<PostThread> {
        let spec = RequestSpec::new(Method::GET, "/posts/{post}", format!("/posts/{id}"));
        let thread: PostThread = self.0.decode(spec.private_once()).await?;
        if thread.post.id != *id {
            return Err(Error::InvalidInput("post outside request scope"));
        }
        Ok(thread)
    }

    /// Project the people who liked the post into a caller-selected type.
    pub async fn likes<T: DeserializeOwned>(&self, id: &MatadorId) -> Result<T> {
        let spec = RequestSpec::new(
            Method::GET,
            "/posts/{post}/likes",
            format!("/posts/{id}/likes"),
        );
        self.0.decode(spec.private_once()).await
    }

    /// The feed can mix posts, people and servers. Treat `after` as an opaque cursor.
    pub async fn feed<T: DeserializeOwned>(
        &self,
        view: Option<&str>,
        after: Option<&str>,
    ) -> Result<T> {
        let mut spec = RequestSpec::new(Method::GET, "/feed", "/feed");
        if let Some(view) = view {
            spec = spec.query("view", view);
        }
        if let Some(after) = after {
            spec = spec.query("after", after);
        }
        self.0.decode(spec.private_once()).await
    }

    /// Read activity without acknowledging it.
    pub async fn activity<T: DeserializeOwned>(&self, only: Option<&str>) -> Result<T> {
        let mut spec = RequestSpec::new(Method::GET, "/activity", "/activity");
        if let Some(only) = only {
            spec = spec.query("only", only);
        }
        self.0.decode(spec.private_once()).await
    }

    /// Decode the unread count using the server's response shape.
    pub async fn unread<T: DeserializeOwned>(&self) -> Result<T> {
        self.0
            .decode(
                RequestSpec::new(Method::GET, "/activity/unread", "/activity/unread")
                    .private_once(),
            )
            .await
    }
}
