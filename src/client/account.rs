use reqwest::Method;

use super::{Client, RequestSpec};
use crate::profile::{Avatar, MAX_IMAGE_BYTES, Profile, ProfilePatch};
use crate::{Error, Result};

impl Client {
    /// Read the signed-in bot's profile, not the developer application.
    pub async fn profile(&self) -> Result<Profile> {
        let body = self
            .send(RequestSpec::new(Method::GET, "/me", "/me"))
            .await?;
        Ok(serde_json::from_slice(&body)?)
    }

    /// Apply only the supplied fields to the bot account. Never retried.
    pub async fn update_profile(&self, patch: &ProfilePatch) -> Result<()> {
        patch.validate()?;
        let request = RequestSpec::new(Method::PATCH, "/me", "/me")
            .private_once()
            .json(patch)?;
        self.send(request).await?;
        Ok(())
    }

    /// Set only the signed-in bot's profile banner from a media receipt.
    /// This does not edit a server or the application listing. Never retried.
    pub async fn set_profile_banner(&self, media: &Avatar) -> Result<()> {
        let request = RequestSpec::new(Method::PATCH, "/me", "/me")
            .private_once()
            .json(&serde_json::json!({"banner": media}))?;
        self.send(request).await?;
        Ok(())
    }

    /// Upload image bytes without changing the current avatar. Format detection
    /// checks the file signature only; Matador validates the image itself.
    pub async fn upload_avatar(&self, image: Vec<u8>) -> Result<Avatar> {
        let mime = image_type(&image)?;
        let mut request = RequestSpec::new(Method::POST, "/media", "/media").private_once();
        request.body = Some((mime, image.into()));
        let body = self.send(request).await?;
        let name: String = serde_json::from_slice(&body)?;
        Avatar::named(name)
    }
}

fn image_type(image: &[u8]) -> Result<&'static str> {
    if image.len() > MAX_IMAGE_BYTES {
        return Err(Error::InvalidMedia);
    }
    match image {
        [0x89, b'P', b'N', b'G', 13, 10, 26, 10, ..] => Ok("image/png"),
        [0xff, 0xd8, 0xff, ..] => Ok("image/jpeg"),
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Ok("image/gif"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Ok("image/webp"),
        _ => Err(Error::InvalidMedia),
    }
}
