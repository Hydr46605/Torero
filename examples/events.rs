//! Decode a local event without a runtime, token, network connection or Tokio executor.

use torero::events::{GatewayEvent, parse_gateway_event};
use torero::prelude::*;

fn main() -> Result<()> {
    let frame = r#"{"t":"MESSAGE_CREATE","d":{"id":"123","channel_id":"7"}}"#;
    if let GatewayEvent::MessageCreated(message) = parse_gateway_event(frame)? {
        let reply = MessagePayload::new("Received").replying_to(message.id);
        println!("{}", serde_json::to_string(&reply)?);
    }
    Ok(())
}
