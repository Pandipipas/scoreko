use std::time::Duration;

use axum::body::Bytes;
use axum::http::{header, HeaderMap, Method, Request, StatusCode, Uri};
use http_body_util::{BodyExt, Empty, Full, Limited};
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::client::legacy::{connect::HttpConnector, Client};
use hyper_util::rt::TokioExecutor;
use tracing::warn;

const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
const DEFAULT_BODY_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_RESPONSE_BODY_BYTES: usize = 10 * 1024 * 1024;

pub type HyperClient<B> = Client<HttpsConnector<HttpConnector>, B>;

pub use crate::brand::USER_AGENT as DEFAULT_USER_AGENT;

pub fn build_https_connector() -> HttpsConnector<HttpConnector> {
    // shortcut: ring lacks post-quantum TLS; switch to aws-lc-rs if Windows build deps allow it
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();

    HttpsConnectorBuilder::new()
        .with_provider_and_webpki_roots(provider)
        .expect("failed to configure rustls ring provider")
        .https_or_http()
        .enable_http1()
        .enable_http2()
        .build()
}

pub fn create_full_body_client() -> HyperClient<Full<Bytes>> {
    let https = build_https_connector();
    Client::builder(TokioExecutor::new()).build(https)
}

pub fn create_empty_body_client() -> HyperClient<Empty<Bytes>> {
    let https = build_https_connector();
    Client::builder(TokioExecutor::new()).build(https)
}

#[derive(Debug, Clone)]
pub struct HttpRawResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

impl HttpRawResponse {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

// strip query/fragment before logging so query secrets (e.g. Challonge v1 ?api_key=) never hit logs
fn redact_url_for_log(url_str: &str) -> &str {
    url_str.split(['?', '#']).next().unwrap_or(url_str)
}

#[derive(Clone)]
pub struct HttpClient {
    inner: HyperClient<Full<Bytes>>,
    user_agent: String,
}

impl Default for HttpClient {
    fn default() -> Self {
        Self::new()
    }
}

impl HttpClient {
    pub fn new() -> Self {
        Self::with_user_agent(DEFAULT_USER_AGENT)
    }

    pub fn with_user_agent(user_agent: impl Into<String>) -> Self {
        Self {
            inner: create_full_body_client(),
            user_agent: user_agent.into(),
        }
    }

    pub async fn send(
        &self,
        method: Method,
        url_str: &str,
        headers: &[(&str, &str)],
        body: Option<Vec<u8>>,
    ) -> Result<HttpRawResponse, String> {
        let safe_url = redact_url_for_log(url_str);
        let uri: Uri = url_str.parse().map_err(|e| {
            warn!("Invalid URI '{}': {}", safe_url, e);
            "Invalid request URL".to_string()
        })?;

        let mut builder = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::USER_AGENT, &self.user_agent);

        for &(k, v) in headers {
            builder = builder.header(k, v);
        }

        let body_bytes = body.map(Bytes::from).unwrap_or_default();
        let req = builder.body(Full::new(body_bytes)).map_err(|e| {
            warn!("Failed to build request for '{}': {}", safe_url, e);
            "Failed to construct outbound HTTP request".to_string()
        })?;

        let response = tokio::time::timeout(DEFAULT_REQUEST_TIMEOUT, self.inner.request(req))
            .await
            .map_err(|_| {
                warn!("HTTP request to '{}' timed out", safe_url);
                "Outbound HTTP request timed out".to_string()
            })?
            .map_err(|e| {
                warn!("HTTP request to '{}' failed: {}", safe_url, e);
                "Outbound HTTP request failed".to_string()
            })?;

        let status = response.status();
        let resp_headers = response.headers().clone();
        let limited_body = Limited::new(response.into_body(), MAX_RESPONSE_BODY_BYTES);
        let body_bytes = tokio::time::timeout(DEFAULT_BODY_TIMEOUT, limited_body.collect())
            .await
            .map_err(|_| {
                warn!("Timed out reading response body from '{}'", safe_url);
                "Timed out reading HTTP response body".to_string()
            })?
            .map_err(|e| {
                warn!("Failed to read response body from '{}': {}", safe_url, e);
                "Failed to read HTTP response body".to_string()
            })?
            .to_bytes();

        Ok(HttpRawResponse {
            status,
            headers: resp_headers,
            body: body_bytes.to_vec(),
        })
    }

    pub async fn get(
        &self,
        url_str: &str,
        headers: &[(&str, &str)],
    ) -> Result<HttpRawResponse, String> {
        self.send(Method::GET, url_str, headers, None).await
    }

    pub async fn post(
        &self,
        url_str: &str,
        headers: &[(&str, &str)],
        body: Vec<u8>,
    ) -> Result<HttpRawResponse, String> {
        self.send(Method::POST, url_str, headers, Some(body)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_query_and_fragment_from_logged_urls() {
        assert_eq!(
            redact_url_for_log("https://api.challonge.com/v1/tournaments.json?api_key=supersecret"),
            "https://api.challonge.com/v1/tournaments.json"
        );
        assert_eq!(
            redact_url_for_log("https://example.com/path#frag"),
            "https://example.com/path"
        );
        assert_eq!(
            redact_url_for_log("https://api.start.gg/gql/alpha"),
            "https://api.start.gg/gql/alpha"
        );
    }
}
