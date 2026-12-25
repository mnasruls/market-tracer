use reqwest::Client;
use serde::Deserialize;
use serde_json::json;

use super::{ProviderError, http::fetch_json};

/// Sends messages to one fixed chat. Not `Debug`, so the token cannot be logged.
#[derive(Clone)]
pub struct Telegram {
    client: Client,
    token: String,
    chat_id: String,
}

#[derive(Deserialize)]
struct Reply {
    ok: bool,
}

impl Telegram {
    /// Rejects tokens that could change the request path.
    pub fn new(client: Client, token: String, chat_id: String) -> Option<Self> {
        let safe = |letter: char| letter.is_ascii_alphanumeric() || ":_-".contains(letter);
        (!token.is_empty() && token.chars().all(safe)).then_some(Self { client, token, chat_id })
    }

    pub async fn send(&self, text: &str) -> Result<(), ProviderError> {
        let url = format!("https://api.telegram.org/bot{}/sendMessage", self.token);
        let body = json!({ "chat_id": self.chat_id, "text": text });
        let reply: Reply = fetch_json(self.client.post(url).json(&body)).await?;
        if reply.ok { Ok(()) } else { Err(ProviderError::Data("Telegram refused the message")) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::http;

    #[test]
    fn accepts_only_plain_tokens() {
        let make = |token: &str| {
            Telegram::new(http::client().unwrap(), token.into(), "1".into()).is_some()
        };
        assert!(make("123456:AAE-x_y9"));
        assert!(!make(""));
        assert!(!make("123/../x"));
        assert!(!make("123?x=1"));
    }

    #[tokio::test]
    async fn errors_never_contain_the_token() {
        // Resolves to nothing, so the request fails without leaving the machine.
        let client = Client::builder()
            .proxy(reqwest::Proxy::all("http://127.0.0.1:1").unwrap())
            .build()
            .unwrap();
        let telegram = Telegram::new(client, "123456:SECRET".into(), "1".into()).unwrap();
        let error = telegram.send("hello").await.unwrap_err();
        assert!(!format!("{error} {error:?}").contains("SECRET"), "{error:?}");
    }
}
