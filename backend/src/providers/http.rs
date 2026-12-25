use std::time::Duration;

use reqwest::{Client, RequestBuilder};
use serde::de::DeserializeOwned;

use super::ProviderError;

const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

pub fn client() -> Result<Client, ProviderError> {
    // Yahoo rejects requests without a browser-like user agent.
    Ok(Client::builder()
        .user_agent("Mozilla/5.0")
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .https_only(true)
        .build()?)
}

pub async fn fetch_json<T: DeserializeOwned>(request: RequestBuilder) -> Result<T, ProviderError> {
    Ok(serde_json::from_slice(&fetch(request).await?)?)
}

pub async fn fetch_text(request: RequestBuilder) -> Result<String, ProviderError> {
    String::from_utf8(fetch(request).await?)
        .map_err(|_| ProviderError::Data("response is not UTF-8"))
}

/// Sends a request, refusing error statuses and oversized bodies.
async fn fetch(request: RequestBuilder) -> Result<Vec<u8>, ProviderError> {
    // Errors normally include the URL, which can hold a secret token.
    let mut response = request.send().await.map_err(reqwest::Error::without_url)?;
    if !response.status().is_success() {
        return Err(ProviderError::Status(response.status().as_u16()));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(reqwest::Error::without_url)? {
        if body.len() + chunk.len() > MAX_RESPONSE_BYTES {
            return Err(ProviderError::TooLarge(MAX_RESPONSE_BYTES));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}
