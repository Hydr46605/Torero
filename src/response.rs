use futures_util::StreamExt;
use reqwest::{Response, StatusCode};

use crate::client::request::{RequestSpec, Route};
use crate::error::{Error, Result};
use crate::token::BotToken;

const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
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
) -> Result<Vec<u8>> {
    let status = response.status();
    let body = read_response_body(response).await?;
    if status.is_success() {
        return Ok(body);
    }
    // The server may echo a secret path, an SDP offer or a private query.
    let details = match request.route {
        Route::Interaction | Route::Sensitive(_) => ApiErrorBody::default(),
        Route::Standard(_) => safe_error_details(&body, token),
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

async fn read_response_body(response: Response) -> Result<Vec<u8>> {
    let length = response.content_length().unwrap_or(0);
    if length > MAX_RESPONSE_BYTES as u64 {
        return Err(Error::ResponseBodyTooLarge {
            limit: MAX_RESPONSE_BYTES,
        });
    }
    let mut body = Vec::with_capacity(length as usize);
    let mut chunks = response.bytes_stream();
    while let Some(chunk) = chunks.next().await {
        let chunk = chunk.map_err(|error| error.without_url())?;
        if chunk.len() > MAX_RESPONSE_BYTES - body.len() {
            return Err(Error::ResponseBodyTooLarge {
                limit: MAX_RESPONSE_BYTES,
            });
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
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
