mod account;
mod admin;
mod answers;
mod channel;
mod conversations;
mod delivery;
mod direct;
mod files;
mod home;
mod hooks;
mod inspection;
mod integrations;
mod members;
mod messages;
mod pages;
mod registration;
pub(super) mod request;
mod servers;
mod threads;
mod voice;

pub use admin::FilterSettings;
pub use conversations::Channel;
pub use direct::Conversation;
pub use files::Download;
pub use home::{Home, HomePost, PostThread};
pub use hooks::HookReceipt;
pub use members::Member;
pub use servers::Server;
pub use threads::Thread;

use std::sync::Arc;

use bytes::Bytes;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap};
use reqwest::{Client as HttpClient, Method, Response, Url};

use crate::error::{Error, Result};
use crate::gateway::Gateway;
use crate::ids::MatadorId;
use crate::origin::{official_origin, validate_origin};
use crate::rate_limit::ChannelMessageLimiter;
use crate::response::read_api_response;
use crate::token::BotToken;
use request::{DEFAULT_TIMEOUT, RequestSpec, retry_delay};

const API_BASE_PATH: &str = "/api/v1";

/// Authenticated Matador REST client. Clones share the connection pool and channel limits.
#[derive(Clone)]
pub struct Client {
    http: HttpClient,
    base_url: Url,
    token: Arc<BotToken>,
    channel_messages: Arc<ChannelMessageLimiter>,
    #[cfg(feature = "voice")]
    pub(crate) playback: Arc<tokio::sync::Semaphore>,
}

#[derive(Debug, serde::Deserialize)]
pub struct BotApplication {
    pub id: MatadorId,
}

impl Client {
    /// Configure the official Matador service without making a request.
    pub fn new(token: BotToken) -> Result<Self> {
        Self::with_origin(official_origin(), token)
    }

    /// Use only a trusted origin: the bot credential is sent to this host.
    pub fn with_origin(base_url: Url, token: impl Into<Arc<BotToken>>) -> Result<Self> {
        validate_origin(&base_url).map_err(Error::InvalidOrigin)?;
        let token = token.into();
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, token.authorization()?);
        let http = HttpClient::builder()
            .default_headers(headers)
            .timeout(DEFAULT_TIMEOUT)
            .retry(reqwest::retry::never())
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(concat!("torero/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self {
            http,
            base_url,
            token,
            channel_messages: Arc::new(ChannelMessageLimiter::default()),
            #[cfg(feature = "voice")]
            playback: Arc::new(tokio::sync::Semaphore::new(1)),
        })
    }

    /// Configure a separate event stream using the same origin and bot identity.
    pub fn gateway(&self) -> Gateway {
        Gateway::from_client(self.base_url.clone(), Arc::clone(&self.token))
    }

    pub async fn fetch_bot_application(&self) -> Result<BotApplication> {
        let request = RequestSpec::new(Method::GET, "/bot", "/bot");
        let body = self.send(request).await?;
        Ok(serde_json::from_slice(&body)?)
    }

    /// Validate the bot identity once without retrying or returning the application ID.
    pub async fn probe_identity(&self) -> Result<()> {
        let mut request = RequestSpec::new(Method::GET, "/bot", "/bot");
        request.policy.rate_limit_retries = 0;
        let body = self.send(request).await?;
        serde_json::from_slice::<BotApplication>(&body)?;
        Ok(())
    }

    async fn execute(&self, spec: RequestSpec) -> Result<()> {
        self.send(spec).await.map(drop)
    }

    async fn decode<T: serde::de::DeserializeOwned>(&self, spec: RequestSpec) -> Result<T> {
        Ok(serde_json::from_slice(&self.send(spec).await?)?)
    }

    async fn send(&self, spec: RequestSpec) -> Result<Bytes> {
        let url = self.build_api_url(&spec);
        let mut attempt = 0;
        loop {
            let response = self.send_once(&spec, &url).await?;
            let Some(delay) = retry_delay(&response, &spec, attempt) else {
                return read_api_response(response, &spec, &self.token).await;
            };
            drop(response);
            attempt += 1;
            tracing::warn!(
                route = spec.route.pattern(),
                attempt,
                delay_ms = delay.as_millis(),
                "Matador rate limited the request; retrying"
            );
            tokio::time::sleep(delay).await;
        }
    }

    async fn send_once(&self, spec: &RequestSpec, url: &Url) -> Result<Response> {
        let mut request = self
            .http
            .request(spec.method.clone(), url.clone())
            .timeout(spec.policy.timeout);
        if let Some((content_type, bytes)) = &spec.body {
            request = request
                .header(CONTENT_TYPE, *content_type)
                .body(bytes.clone());
        }
        Ok(request.send().await.map_err(|error| error.without_url())?)
    }

    fn build_api_url(&self, spec: &RequestSpec) -> Url {
        let mut url = self.base_url.clone();
        url.set_path(&format!("{API_BASE_PATH}{}", spec.path));
        if !spec.query.is_empty() {
            let mut pairs = url.query_pairs_mut();
            for (key, value) in &spec.query {
                pairs.append_pair(key, value);
            }
        }
        url
    }
}
