use std::sync::Arc;
use std::time::Duration;

use axum::http::{header, HeaderMap, StatusCode};
use ring::rand::{SecureRandom, SystemRandom};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use crate::startgg::StartGGGraphQLResponse;
pub use crate::util::http_client::{HttpClient, HttpRawResponse};
use crate::util::rate_limiter::RateLimiter;

pub const STARTGG_ENDPOINT: &str = "https://api.start.gg/gql/alpha";
pub const RECENT_TOURNAMENTS_LIMIT: usize = 12;
pub const PARTICIPANTS_PAGE_SIZE: usize = 120;

fn random_jitter_under_200_ms() -> u64 {
    let rng = SystemRandom::new();
    let mut byte = [0u8; 1];
    if rng.fill(&mut byte).is_ok() {
        (byte[0] as u64) % 200
    } else {
        50
    }
}

const MAX_RETRY_AFTER_MS: u64 = 30_000;

fn parse_retry_after_ms(headers: &HeaderMap) -> u64 {
    let Some(raw) = headers
        .get(header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
    else {
        return 0;
    };
    let trimmed = raw.trim();
    let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits
        .parse::<u64>()
        .unwrap_or(0)
        .saturating_mul(1000)
        .min(MAX_RETRY_AFTER_MS)
}

#[derive(Clone)]
pub struct StartggApiClient {
    pub http_client: HttpClient,
    pub endpoint: String,
    pub rate_limiter: Arc<RateLimiter>,
    pub backoff_scale: f64,
}

impl Default for StartggApiClient {
    fn default() -> Self {
        Self::new()
    }
}

impl StartggApiClient {
    pub fn new() -> Self {
        Self {
            http_client: HttpClient::new(),
            endpoint: STARTGG_ENDPOINT.to_string(),
            rate_limiter: Arc::new(RateLimiter::new(75, 60_000)),
            backoff_scale: 1.0,
        }
    }

    pub fn with_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.endpoint = endpoint.into();
        self
    }

    pub fn with_backoff_scale(mut self, scale: f64) -> Self {
        self.backoff_scale = scale.max(0.0);
        self
    }

    // rate-limited to 75 req/min; retries 429s with Retry-After or backoff
    pub async fn request_startgg<T: DeserializeOwned>(
        &self,
        query: &str,
        variables: Value,
        token: &str,
        retries: u32,
    ) -> Result<T, String> {
        let mut remaining_retries = retries;

        loop {
            self.rate_limiter.acquire().await;

            let auth_header = format!("Bearer {}", token);
            let body_bytes = serde_json::to_vec(&json!({
                "query": query,
                "variables": variables,
            }))
            .map_err(|e| e.to_string())?;

            let response = self
                .http_client
                .post(
                    &self.endpoint,
                    &[
                        ("Content-Type", "application/json"),
                        ("Authorization", &auth_header),
                    ],
                    body_bytes,
                )
                .await?;

            if !response.status.is_success() {
                if response.status == StatusCode::TOO_MANY_REQUESTS && remaining_retries > 0 {
                    let retry_after_ms = parse_retry_after_ms(&response.headers);
                    let exp = 4u32.saturating_sub(remaining_retries);
                    let raw_backoff_ms = if retry_after_ms > 0 {
                        retry_after_ms
                    } else {
                        2u64.pow(exp) * 1000 + random_jitter_under_200_ms()
                    };
                    let scaled_ms = ((raw_backoff_ms as f64) * self.backoff_scale).round() as u64;
                    if scaled_ms > 0 {
                        tokio::time::sleep(Duration::from_millis(scaled_ms)).await;
                    }
                    remaining_retries -= 1;
                    continue;
                }

                if response.status == StatusCode::UNAUTHORIZED {
                    return Err("Invalid or expired start.gg API token".to_string());
                }

                let status_text = response.status.canonical_reason().unwrap_or("");
                let msg = format!(
                    "start.gg responded with {} {}",
                    response.status.as_u16(),
                    status_text
                );
                return Err(msg.trim().to_string());
            }

            let payload: StartGGGraphQLResponse<T> = serde_json::from_slice(&response.body)
                .map_err(|_| "Invalid JSON response from start.gg".to_string())?;

            if let Some(errors) = payload.errors {
                if !errors.is_empty() {
                    let message = errors[0]
                        .message
                        .clone()
                        .filter(|m| !m.is_empty())
                        .unwrap_or_else(|| "Unspecified start.gg GraphQL error".to_string());
                    return Err(message);
                }
            }

            let Some(data) = payload.data else {
                return Err("No data returned by start.gg".to_string());
            };

            return Ok(data);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn parse_retry_after_ms_caps_excessive_values() {
        let mut headers = HeaderMap::new();
        headers.insert(header::RETRY_AFTER, HeaderValue::from_static("5"));
        assert_eq!(parse_retry_after_ms(&headers), 5_000);

        headers.insert(header::RETRY_AFTER, HeaderValue::from_static("999999"));
        assert_eq!(parse_retry_after_ms(&headers), MAX_RETRY_AFTER_MS);
    }
}
