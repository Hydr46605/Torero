use std::fmt;

use bytes::Bytes;
use reqwest::Method;
use serde::Deserialize;

use super::request::encode_path_segment;
use super::{Channel, Client, RequestSpec};
use crate::ids::MatadorId;
use crate::messages::Attachment;
use crate::profile::Avatar;
use crate::resources::checked_name;
use crate::{Error, Result};

const MAX_FILE_BYTES: usize = 25_000_000;

/// Untrusted binary data. Torero never writes a response to a server-selected path.
pub struct Download(Bytes);

impl Download {
    pub fn into_bytes(self) -> Bytes {
        self.0
    }
}

impl AsRef<[u8]> for Download {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Debug for Download {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Download")
            .field("length", &self.0.len())
            .finish()
    }
}

fn file_name(name: &str) -> Result<()> {
    checked_name(name)?;
    if name.contains(['/', '\\', ':']) || matches!(name, "." | "..") {
        return Err(Error::InvalidInput(
            "expected a file name without directories",
        ));
    }
    Ok(())
}

impl Client {
    /// Fetch one stored file with a caller-supplied ceiling of 1 to 25,000,000 bytes.
    pub async fn download_file(
        &self,
        file: &MatadorId,
        name: &str,
        limit: usize,
    ) -> Result<Download> {
        file_name(name)?;
        let path = format!("/files/{file}/{}", encode_path_segment(name));
        self.download("/files/{file}/{name}", path, limit).await
    }

    /// Accept a media key or an uploaded avatar name prefixed with `u-`.
    pub async fn download_media(&self, media: &Avatar, limit: usize) -> Result<Download> {
        let key = media.as_str().strip_prefix("u-").unwrap_or(media.as_str());
        file_name(key)?;
        let path = format!("/media/{}", encode_path_segment(key));
        self.download("/media/{media}", path, limit).await
    }

    async fn download(&self, route: &'static str, path: String, limit: usize) -> Result<Download> {
        if !(1..=MAX_FILE_BYTES).contains(&limit) {
            return Err(Error::InvalidInput("invalid download byte limit"));
        }
        let mut request = RequestSpec::new(Method::GET, route, path).private_once();
        request.policy.response_limit = limit;
        self.send(request).await.map(Download)
    }
}

#[derive(Deserialize)]
struct Upload {
    id: MatadorId,
}

impl Channel<'_> {
    /// Upload an attachment without sending a message. The name is a filename,
    /// not a local path. Unknown extensions use `application/octet-stream`.
    pub async fn upload(&self, name: &str, bytes: Vec<u8>) -> Result<Attachment> {
        file_name(name)?;
        if bytes.is_empty() || bytes.len() > MAX_FILE_BYTES {
            return Err(Error::InvalidInput("file must contain 1 to 25000000 bytes"));
        }
        let path = format!("/channels/{}/files", self.id);
        let mut request =
            RequestSpec::new(Method::POST, "/channels/{channel}/files", path).query("name", name);
        request = request.private_once();
        request.body = Some((mime_type(name), bytes.into()));
        let upload: Upload = self.client.decode(request).await?;
        Ok(Attachment::new(self.id.clone(), upload.id))
    }
}

fn mime_type(name: &str) -> &'static str {
    let extension = name.rsplit_once('.').map_or("", |(_, ext)| ext);
    match extension.to_ascii_lowercase().as_str() {
        "mp3" => "audio/mpeg",
        "ogg" | "opus" => "audio/ogg",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "m4a" => "audio/mp4",
        "mp4" => "video/mp4",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "txt" => "text/plain",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}
