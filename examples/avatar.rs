//! Apply a built-in picture or upload one local image to the bot's own account.

use std::fs::File;
use std::io::Read;

use torero::prelude::*;
use torero::profile::MAX_IMAGE_BYTES;

type Outcome<T> = std::result::Result<T, Box<dyn std::error::Error>>;

enum Source {
    Named(Avatar),
    Image(Vec<u8>),
}

fn source(kind: &str, value: &str) -> Outcome<Source> {
    match kind {
        "named" => Ok(Source::Named(Avatar::named(value)?)),
        "file" => {
            let mut image = Vec::new();
            let limit = u64::try_from(MAX_IMAGE_BYTES)? + 1;
            File::open(value)?.take(limit).read_to_end(&mut image)?;
            if image.is_empty() || image.len() > MAX_IMAGE_BYTES {
                return Err(Error::InvalidMedia.into());
            }
            Ok(Source::Image(image))
        }
        _ => Err("choose named or file".into()),
    }
}

#[tokio::main]
async fn main() -> Outcome<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (source, apply) = match args.as_slice() {
        [kind, value] => (source(kind, value)?, false),
        [kind, value, flag] if flag == "--apply" => (source(kind, value)?, true),
        _ => return Err("usage: avatar (named NAME | file PATH) [--apply]".into()),
    };
    if !apply {
        match source {
            Source::Named(_) => println!("Would change the bot avatar. No requests made."),
            Source::Image(bytes) => println!(
                "Would upload {} bytes and change the bot avatar. No requests made.",
                bytes.len()
            ),
        }
        return Ok(());
    }
    let client = Client::new(BotToken::from_env()?)?;
    let avatar = match source {
        Source::Named(avatar) => avatar,
        Source::Image(bytes) => client.upload_avatar(bytes).await?,
    };
    client.update_profile(&ProfilePatch::avatar(avatar)).await?;
    println!("Matador accepted the avatar change.");
    Ok(())
}
