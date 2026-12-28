//! Inspect a local clip by default. Only `--play CHANNEL LOCAL_IP` joins a call.
use std::fs::File;
use std::io::Read;

use torero::prelude::*;
use torero::voice::OpusClip;

#[tokio::main]
async fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let usage = "usage: voice FILE.ogg [--play CHANNEL LOCAL_IP]";
    let mut data = Vec::new();
    File::open(args.first().ok_or(usage)?)?
        .take(25_000_001)
        .read_to_end(&mut data)?;
    let clip = OpusClip::from_ogg(&data)?;
    match args.as_slice() {
        [_] => println!("Opus duration: {:?}. No requests made.", clip.duration()),
        [_, flag, channel, ip] if flag == "--play" => {
            let client = Client::new(BotToken::from_env()?)?;
            client
                .voice()
                .play(&MatadorId::parse(channel)?, ip.parse()?, clip)
                .await?;
        }
        _ => return Err(usage.into()),
    }
    Ok(())
}
