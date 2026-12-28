use reqwest::Method;
use serde::Deserialize;

use super::{Channel, RequestSpec};
use crate::ids::MatadorId;
use crate::messages::Attachment;
use crate::resources::checked_name;
use crate::{Error, Result};

const MAX_UPLOAD_BYTES: usize = 25_000_000;

#[derive(Deserialize)]
struct Upload {
    id: MatadorId,
}

impl Channel<'_> {
    /// Upload an attachment without sending a message. The name is a filename,
    /// not a local path. Unknown extensions use `application/octet-stream`.
    pub async fn upload(&self, name: &str, bytes: Vec<u8>) -> Result<Attachment> {
        checked_name(name)?;
        if name.contains(['/', '\\', ':']) || matches!(name, "." | "..") {
            return Err(Error::InvalidInput(
                "expected a file name without directories",
            ));
        }
        if bytes.is_empty() || bytes.len() > MAX_UPLOAD_BYTES {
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
