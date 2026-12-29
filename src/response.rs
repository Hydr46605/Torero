use bytes::{Bytes, BytesMut};
use reqwest::{Response, StatusCode};

use crate::client::request::{RequestSpec, Route};
use crate::error::{Error, Result};
use crate::token::BotToken;

pub(crate) const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
const UNKNOWN_ERROR_CODE: &str = "unknown";

#[derive(Default, serde::Deserialize)]
struct ApiErrorBody {
    code: Option<String>,
    message: Option<String>,
}

pub(crate) async fn read_api_response(
    response: Response,
    request: &RequestSpec,
    token: &BotToken,
) -> Result<Bytes> {
    let status = response.status();
    let mut limit = request.policy.response_limit;
    if !status.is_success() {
        limit = limit.min(MAX_RESPONSE_BYTES);
    }
    let body = read_response_body(response, limit).await?;
    if status.is_success() {
        return Ok(body);
    }
    // The server may echo a secret path, an SDP offer or a private query.
    let details = match request.route {
        Route::Standard(_) if request.method == reqwest::Method::GET => {
            safe_error_details(&body, token)
        }
        _ => ApiErrorBody::default(),
    };
    Err(matador_api_error(request, status, details))
}

fn matador_api_error(request: &RequestSpec, status: StatusCode, details: ApiErrorBody) -> Error {
    Error::MatadorApi {
        method: request.method.to_string(),
        route: request.route.pattern(),
        status: status.as_u16(),
        code: details
            .code
            .unwrap_or_else(|| UNKNOWN_ERROR_CODE.to_owned()),
        message: details
            .message
            .unwrap_or_else(|| status.canonical_reason().unwrap_or("HTTP error").to_owned()),
    }
}

fn safe_error_details(body: &[u8], token: &BotToken) -> ApiErrorBody {
    let parsed = serde_json::from_slice::<ApiErrorBody>(body).unwrap_or_default();
    let safe = |value: String| {
        if value.contains(token.as_str()) || value.contains("/interactions/") {
            return None;
        }
        Some(sanitize_error_text(value))
    };
    ApiErrorBody {
        code: parsed.code.and_then(safe),
        message: parsed.message.and_then(safe),
    }
}

async fn read_response_body(mut response: Response, limit: usize) -> Result<Bytes> {
    let length = response.content_length().unwrap_or(0);
    if length > limit as u64 {
        return Err(Error::ResponseBodyTooLarge { limit });
    }
    let Some(first) = next_chunk(&mut response, 0, limit).await? else {
        return Ok(Bytes::new());
    };
    // Most API responses fit in one network buffer. Only copy fragmented bodies.
    let Some(second) = next_chunk(&mut response, first.len(), limit).await? else {
        return Ok(first);
    };
    let mut body = BytesMut::with_capacity((length as usize).max(first.len() + second.len()));
    body.extend_from_slice(&first);
    body.extend_from_slice(&second);
    while let Some(chunk) = next_chunk(&mut response, body.len(), limit).await? {
        body.extend_from_slice(&chunk);
    }
    Ok(body.freeze())
}

async fn next_chunk(response: &mut Response, used: usize, limit: usize) -> Result<Option<Bytes>> {
    let chunk = response
        .chunk()
        .await
        .map_err(reqwest::Error::without_url)?;
    if chunk
        .as_ref()
        .is_some_and(|bytes| bytes.len() > limit - used)
    {
        return Err(Error::ResponseBodyTooLarge { limit });
    }
    Ok(chunk)
}

fn sanitize_error_text(value: String) -> String {
    value
        .chars()
        .take(200)
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::stream;
    use tokio_tungstenite::tungstenite::http;

    fn streamed(chunks: Vec<Bytes>) -> Response {
        let frames = stream::iter(chunks.into_iter().map(Ok::<_, std::io::Error>));
        http::Response::new(reqwest::Body::wrap_stream(frames)).into()
    }

    #[tokio::test]
    async fn fragmented_body_without_a_length_is_bounded_across_chunks() {
        let half = Bytes::from(vec![b'x'; MAX_RESPONSE_BYTES / 2]);
        let response = streamed(vec![half.clone(), half.clone()]);
        assert_eq!(
            read_response_body(response, MAX_RESPONSE_BYTES)
                .await
                .unwrap()
                .len(),
            MAX_RESPONSE_BYTES
        );
        let oversized = streamed(vec![half.clone(), half, Bytes::from_static(b"x")]);
        assert!(matches!(
            read_response_body(oversized, MAX_RESPONSE_BYTES).await,
            Err(Error::ResponseBodyTooLarge { .. })
        ));
    }

    #[tokio::test]
    async fn the_download_limit_also_applies_without_content_length() {
        let body = streamed(vec![
            Bytes::from_static(b"abc"),
            Bytes::from_static(b"de"),
            Bytes::from_static(b"f"),
        ]);
        assert!(matches!(
            read_response_body(body, 5).await,
            Err(Error::ResponseBodyTooLarge { limit: 5 })
        ));
    }

    #[tokio::test]
    async fn a_single_chunk_needs_no_second_body_buffer() {
        let bytes = Bytes::from_static(b"hello");
        let body = read_response_body(streamed(vec![bytes.clone()]), 5)
            .await
            .unwrap();
        assert_eq!(body.as_ptr(), bytes.as_ptr());
    }
}
