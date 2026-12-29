use super::*;

pub(super) fn gateway_websocket_config() -> WebSocketConfig {
    WebSocketConfig::default()
        .read_buffer_size(16 * 1024)
        .write_buffer_size(4 * 1024)
        .max_message_size(Some(MAX_GATEWAY_MESSAGE_BYTES))
        .max_frame_size(Some(MAX_GATEWAY_FRAME_BYTES))
        .max_write_buffer_size(MAX_GATEWAY_WRITE_BUFFER_BYTES)
}

pub(super) fn gateway_url_for(base_url: &Url, shard: Option<GatewayShard>) -> Result<Url> {
    validate_origin(base_url).map_err(Error::InvalidOrigin)?;
    let scheme = if base_url.scheme() == "https" {
        "wss"
    } else {
        "ws"
    };
    let mut url = base_url.clone();
    url.set_scheme(scheme)
        .map_err(|_| Error::GatewayConfiguration("cannot use the WebSocket scheme".to_owned()))?;
    url.set_path("/api/v1/gateway");
    if let Some(shard) = shard {
        url.set_query(Some(&format!("shard={shard}")));
    }
    Ok(url)
}
