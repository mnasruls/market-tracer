//! The Claude API, which writes the daily summary.

use std::time::Duration;

use anthropic::{
    CallError, Client, ClientBuilder, ConfigError,
    types::messages::{EffortLevel, MessageCreateParams, MessageParam, OutputConfig},
};
use rust_decimal::Decimal;

use crate::domain::summary::Draft;

const MODEL: &str = "claude-opus-5-6";
/// US dollars per million tokens, checked on 26 December 2026. Update these
/// together with the model, because the spending limit depends on them.
const INPUT_PRICE: Decimal = Decimal::from_parts(4, 0, 0, false, 0);
const OUTPUT_PRICE: Decimal = Decimal::from_parts(20, 0, 0, false, 0);
/// Includes the model's thinking.
const MAX_OUTPUT_TOKENS: i64 = 16_000;
/// Room for the output schema and other text the service adds to a request.
const EXTRA_INPUT_TOKENS: usize = 4_000;
const TIMEOUT: Duration = Duration::from_secs(5 * 60);
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;

/// Not `Debug`, so the key cannot be logged.
#[derive(Clone)]
pub struct Claude(Client);

pub struct Reply {
    pub draft: Result<Draft, String>,
    /// `None` when the service may have charged for a reply that never arrived.
    pub cost: Option<Decimal>,
}

impl Claude {
    pub fn new(key: &str) -> Result<Self, ConfigError> {
        ClientBuilder::new()
            .api_key(key)
            .timeout(TIMEOUT)
            .total_timeout(TIMEOUT)
            .max_response_bytes(MAX_RESPONSE_BYTES)
            .max_redirects(0)
            // Each attempt can cost money, so the caller decides about retries.
            .max_retries(0)
            .build()
            .map(Self)
    }

    /// For tests with a mock transport.
    pub fn with_client(client: Client) -> Self {
        Self(client)
    }

    pub async fn write(&self, instructions: &str, material: &str) -> Reply {
        // No tools: the material holds text from strangers. No fallback model
        // either, because its price would break the spending limit.
        let params =
            MessageCreateParams::new(MODEL, [MessageParam::user(material)], MAX_OUTPUT_TOKENS)
                .system(instructions)
                .output_config(OutputConfig::new().effort(EffortLevel::Medium));
        match self.0.messages().parse::<Draft>(params).max_retries(0).await {
            Ok(reply) => {
                let usage = &reply.message.usage;
                let input = usage.input_tokens
                    + usage.cache_creation_input_tokens.unwrap_or(0)
                    + usage.cache_read_input_tokens.unwrap_or(0);
                Reply {
                    cost: Some(cost(input.into(), usage.output_tokens.into())),
                    draft: reply.parsed_output.map_err(|error| error.to_string()),
                }
            }
            Err(error) => {
                let free = matches!(error, CallError::Api(_)) || error.is_connect();
                Reply { draft: Err(error.to_string()), cost: free.then_some(Decimal::ZERO) }
            }
        }
    }
}

fn cost(input_tokens: Decimal, output_tokens: Decimal) -> Decimal {
    (input_tokens * INPUT_PRICE + output_tokens * OUTPUT_PRICE) / Decimal::from(1_000_000)
}

/// The most a request can cost. A token is at least one byte of text.
pub fn highest_cost(instructions: &str, material: &str) -> Decimal {
    let input = instructions.len() + material.len() + EXTRA_INPUT_TOKENS;
    cost(input.into(), MAX_OUTPUT_TOKENS.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculates_costs() {
        assert_eq!(cost(5_000.into(), 2_000.into()).to_string(), "0.06");
        assert_eq!(highest_cost("ab", &"x".repeat(5_998)).to_string(), "0.36");
    }
}
