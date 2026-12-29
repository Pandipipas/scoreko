use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{json, Value};
use tracing::{info, warn};

use crate::startgg::{OAuthMode, OAuthTokenResponse};
use crate::util::http_client::HttpClient;
use crate::util::json::json_str;
use crate::util::oauth_server::{OAuthConfig, OAuthServer};
use crate::util::token_store::TokenStore;

pub fn resolve_oauth_mode(
    client_id: Option<&str>,
    client_secret: Option<&str>,
    proxy_base_url: &str,
) -> OAuthMode {
    let id = client_id.unwrap_or("").trim().to_string();
    let secret = client_secret.unwrap_or("").trim().to_string();

    if !id.is_empty() && !secret.is_empty() {
        OAuthMode::Dev {
            client_id: id,
            client_secret: secret,
        }
    } else {
        OAuthMode::Proxy {
            proxy_base_url: proxy_base_url.trim_end_matches('/').to_string(),
        }
    }
}

pub fn parse_oauth_token_payload(raw_body: &str) -> OAuthTokenResponse {
    match serde_json::from_str::<OAuthTokenResponse>(raw_body) {
        Ok(parsed) => parsed,
        Err(_) => OAuthTokenResponse {
            message: (!raw_body.trim().is_empty()).then(|| raw_body.to_string()),
            ..Default::default()
        },
    }
}

pub fn pick_non_empty(candidates: &[Option<&str>]) -> Option<String> {
    for candidate in candidates.iter().flatten() {
        let trimmed = candidate.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    None
}

pub fn build_oauth_form_body(
    code: &str,
    redirect_uri: &str,
    client_id: &str,
    client_secret: &str,
) -> Vec<u8> {
    url::form_urlencoded::Serializer::new(String::new())
        .append_pair("grant_type", "authorization_code")
        .append_pair("code", code)
        .append_pair("client_id", client_id)
        .append_pair("client_secret", client_secret)
        .append_pair("redirect_uri", redirect_uri)
        .finish()
        .into_bytes()
}

pub async fn exchange_code_at_endpoints(
    http_client: &HttpClient,
    token_endpoints: &[String],
    code: &str,
    redirect_uri: &str,
    client_id: &str,
    client_secret: &str,
) -> Result<String, String> {
    let form_body = build_oauth_form_body(code, redirect_uri, client_id, client_secret);
    let mut last_error = "OAuth token exchange failed".to_string();

    for token_endpoint in token_endpoints {
        let response = http_client
            .post(
                token_endpoint,
                &[("Content-Type", "application/x-www-form-urlencoded")],
                form_body.clone(),
            )
            .await?;

        let raw_body = response.text();
        let payload = parse_oauth_token_payload(&raw_body);

        if response.status.is_success() {
            let token = payload.access_token.as_deref().unwrap_or("").trim();
            if !token.is_empty() {
                return Ok(token.to_string());
            }

            last_error = pick_non_empty(&[
                payload.error_description.as_deref(),
                payload.error.as_deref(),
                payload.message.as_deref(),
            ])
            .unwrap_or_else(|| "OAuth token response did not include an access token".to_string());
            continue;
        }

        last_error = pick_non_empty(&[
            payload.error_description.as_deref(),
            payload.error.as_deref(),
            payload.message.as_deref(),
        ])
        .unwrap_or_else(|| format!("OAuth token request failed ({})", response.status.as_u16()));

        if response.status != StatusCode::NOT_FOUND {
            break;
        }
    }

    Err(last_error)
}

#[derive(Debug, Default, Deserialize)]
struct ProxyTokenResponse {
    #[serde(default)]
    access_token: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

pub async fn exchange_code_via_proxy(
    http_client: &HttpClient,
    provider_slug: &str,
    code: &str,
    redirect_uri: &str,
    proxy_base_url: &str,
) -> Result<String, String> {
    let url = format!(
        "{}/oauth/{}/token",
        proxy_base_url.trim_end_matches('/'),
        provider_slug
    );
    let body_bytes = serde_json::to_vec(&json!({
        "code": code,
        "redirectUri": redirect_uri,
    }))
    .map_err(|e| e.to_string())?;

    let response = http_client
        .post(&url, &[("Content-Type", "application/json")], body_bytes)
        .await?;

    let raw_body = response.text();
    let payload: ProxyTokenResponse = serde_json::from_str(&raw_body).unwrap_or_default();

    if !response.status.is_success() {
        let err = payload
            .error
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("Proxy responded with {}", response.status.as_u16()));
        return Err(err);
    }

    let token = payload.access_token.as_deref().unwrap_or("").trim();
    if token.is_empty() {
        let err = payload
            .error
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Proxy did not return a token".to_string());
        return Err(err);
    }

    Ok(token.to_string())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProxyClientIdResponse {
    #[serde(default)]
    client_id: Option<String>,
}

pub async fn fetch_proxy_client_id(
    http_client: &HttpClient,
    provider_slug: &str,
    proxy_base_url: &str,
) -> Result<String, String> {
    let url = format!(
        "{}/oauth/{}/client-id",
        proxy_base_url.trim_end_matches('/'),
        provider_slug
    );
    let res = http_client.get(&url, &[]).await.map_err(|e| {
        if e.is_empty() {
            "Could not fetch OAuth config from proxy".to_string()
        } else {
            e
        }
    })?;

    if !res.status.is_success() {
        return Err(format!("Proxy responded with {}", res.status.as_u16()));
    }

    let parsed: ProxyClientIdResponse = serde_json::from_slice(&res.body)
        .map_err(|_| "Could not fetch OAuth config from proxy".to_string())?;
    let client_id = parsed.client_id.unwrap_or_default().trim().to_string();
    if client_id.is_empty() {
        return Err("Proxy did not return a clientId".to_string());
    }

    Ok(client_id)
}

pub async fn exchange_oauth_code_for_token(
    http_client: &HttpClient,
    provider_slug: &str,
    mode: &OAuthMode,
    token_endpoints: &[String],
    code: &str,
    redirect_uri: &str,
) -> Result<String, String> {
    match mode {
        OAuthMode::Dev {
            client_id,
            client_secret,
        } => {
            exchange_code_at_endpoints(
                http_client,
                token_endpoints,
                code,
                redirect_uri,
                client_id,
                client_secret,
            )
            .await
        }
        OAuthMode::Proxy { proxy_base_url } => {
            exchange_code_via_proxy(
                http_client,
                provider_slug,
                code,
                redirect_uri,
                proxy_base_url,
            )
            .await
        }
    }
}

pub fn warm_oauth_proxy(
    log_tag: &'static str,
    provider_slug: &'static str,
    http_client: &HttpClient,
    mode: OAuthMode,
) {
    match mode {
        OAuthMode::Dev { .. } => {
            info!(scope = log_tag, "OAuth ready (dev)");
        }
        OAuthMode::Proxy { proxy_base_url } => {
            let client = http_client.clone();
            let url = format!(
                "{}/oauth/{}/client-id",
                proxy_base_url.trim_end_matches('/'),
                provider_slug
            );
            tokio::spawn(async move {
                match client.get(&url, &[]).await {
                    Ok(res) if res.status.is_success() => {
                        info!(scope = log_tag, "OAuth ready (proxy)");
                    }
                    Ok(res) => {
                        warn!(
                            scope = log_tag,
                            "OAuth proxy returned HTTP {}",
                            res.status.as_u16()
                        );
                    }
                    Err(err) => {
                        warn!(scope = log_tag, "OAuth proxy unreachable: {}", err);
                    }
                }
            });
        }
    }
}

pub async fn create_oauth_session_response(
    oauth_server: &OAuthServer,
    http_client: &HttpClient,
    provider_slug: &str,
    mode: OAuthMode,
) -> Result<Value, String> {
    let server_config = match mode {
        OAuthMode::Dev {
            client_id,
            client_secret,
        } => OAuthConfig {
            client_id,
            client_secret: Some(client_secret),
        },
        OAuthMode::Proxy { proxy_base_url } => {
            let client_id =
                fetch_proxy_client_id(http_client, provider_slug, &proxy_base_url).await?;
            OAuthConfig {
                client_id,
                client_secret: None,
            }
        }
    };

    let session = oauth_server.create_session(server_config);
    serde_json::to_value(session).map_err(|e| e.to_string())
}

pub fn get_oauth_session_status_response(
    oauth_server: &OAuthServer,
    token_store: &TokenStore,
    provider_key: &str,
    params: &Value,
) -> Result<Value, String> {
    let session_id = json_str(params, "sessionId");
    if session_id.is_empty() {
        return Err("Missing OAuth session id".to_string());
    }

    let Some(result) = oauth_server.resolve_session_status(&session_id, |token| {
        token_store
            .set_token(provider_key, token)
            .map_err(|e| format!("Failed to store OAuth token: {}", e))
    }) else {
        return Err("OAuth session not found".to_string());
    };

    let status = result?;
    serde_json::to_value(status).map_err(|e| e.to_string())
}

pub fn set_manual_token_response(
    token_store: &TokenStore,
    provider_key: &str,
    params: &Value,
) -> Result<Value, String> {
    let token = json_str(params, "token");
    token_store
        .set_token(provider_key, &token)
        .map_err(|e| format!("Failed to store token: {}", e))?;
    Ok(Value::Null)
}
