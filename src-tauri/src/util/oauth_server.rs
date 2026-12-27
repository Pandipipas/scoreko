use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use parking_lot::Mutex;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use url::Url;

pub const STARTGG_OAUTH_CALLBACK_PATH: &str = "/startgg/callback";
pub const STARTGG_OAUTH_AUTHORIZE_ENDPOINT: &str =
    "https://www.start.gg/api/-/rest/oauth/authorize";
pub const STARTGG_OAUTH_SCOPES: &str = "user.identity tournament.manager tournament.reporter";

pub const CHALLONGE_OAUTH_CALLBACK_PATH: &str = "/challonge/callback";
pub const CHALLONGE_OAUTH_AUTHORIZE_ENDPOINT: &str = "https://api.challonge.com/oauth/authorize";
pub const CHALLONGE_OAUTH_SCOPES: &str =
    "me tournaments:read tournaments:write matches:read matches:write participants:read participants:write stations:read stations:write";

pub const DEFAULT_OAUTH_SESSION_TTL_MS: u64 = 10 * 60 * 1000;
const RATE_LIMIT_WINDOW: Duration = Duration::from_secs(60);
const RATE_LIMIT_MAX_REQUESTS: u32 = 10;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OAuthConfig {
    pub client_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_secret: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OAuthSessionState {
    Pending,
    Completed,
    Error,
    Expired,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OAuthSessionStatus {
    pub status: OAuthSessionState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CreateSessionResult {
    pub session_id: String,
    pub auth_url: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct OAuthCallbackQuery {
    pub state: Option<String>,
    pub code: Option<String>,
    pub error: Option<String>,
}

pub type ExchangeTokenFuture = Pin<Box<dyn Future<Output = Result<String, String>> + Send>>;
pub type ExchangeTokenFn =
    Arc<dyn Fn(String, String, OAuthConfig) -> ExchangeTokenFuture + Send + Sync>;

pub struct OAuthServerOptions {
    pub provider: String,
    pub callback_path: String,
    pub authorize_endpoint: String,
    pub scope: String,
    pub session_ttl_ms: u64,
    pub base_url: Option<String>,
    pub port: u16,
    pub exchange_token: ExchangeTokenFn,
}

#[derive(Debug, Clone)]
struct OAuthSession {
    session_id: String,
    state: String,
    expires_at: Instant,
    status: OAuthSessionState,
    token: Option<String>,
    error: Option<String>,
    config: OAuthConfig,
}

#[derive(Debug, Clone)]
struct RateLimitEntry {
    count: u32,
    timestamp: Instant,
}

struct OAuthServerInner {
    sessions: HashMap<String, OAuthSession>,
    state_to_session_id: HashMap<String, String>,
    rate_limit_map: HashMap<String, RateLimitEntry>,
    active_config: OAuthConfig,
    exchange_token: ExchangeTokenFn,
}

pub use crate::util::html::escape_html;

pub fn generate_uuid_v4() -> String {
    let rng = SystemRandom::new();
    let mut bytes = [0u8; 16];
    if rng.fill(&mut bytes).is_err() {
        tracing::warn!(
            "SystemRandom failed while generating OAuth UUID; falling back to hashed entropy"
        );
        static FALLBACK_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let seq = FALLBACK_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let mut seed = Vec::with_capacity(32);
        seed.extend_from_slice(&nanos.to_le_bytes());
        seed.extend_from_slice(&seq.to_le_bytes());
        seed.extend_from_slice(&std::process::id().to_le_bytes());
        let hash = ring::digest::digest(&ring::digest::SHA256, &seed);
        bytes.copy_from_slice(&hash.as_ref()[..16]);
    }
    // set UUID v4 version and variant bits
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;

    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0],
        bytes[1],
        bytes[2],
        bytes[3],
        bytes[4],
        bytes[5],
        bytes[6],
        bytes[7],
        bytes[8],
        bytes[9],
        bytes[10],
        bytes[11],
        bytes[12],
        bytes[13],
        bytes[14],
        bytes[15]
    )
}

pub fn render_callback_html(title: &str, message: &str) -> String {
    let safe_title = escape_html(title);
    let safe_message = escape_html(message);

    let lower_title = title.to_lowercase();
    let is_success = lower_title.contains("received") || lower_title.contains("success");
    let accent_color = if is_success { "#4caf50" } else { "#E66B3C" };
    let icon_svg = if is_success {
        format!(
            r#"<svg width="48" height="48" viewBox="0 0 24 24" fill="none" stroke="{}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M22 11.08V12a10 10 0 1 1-5.93-9.14"></path><polyline points="22 4 12 14.01 9 11.01"></polyline></svg>"#,
            accent_color
        )
    } else {
        format!(
            r#"<svg width="48" height="48" viewBox="0 0 24 24" fill="none" stroke="{}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"></circle><line x1="12" y1="8" x2="12" y2="12"></line><line x1="12" y1="16" x2="12.01" y2="16"></line></svg>"#,
            accent_color
        )
    };

    let app_name = crate::brand::APP_NAME;

    format!(
        r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>{safe_title} - {app_name}</title>
    <style>
      :root {{
        --bg-main: #121212;
        --glass-bg: rgba(30, 30, 30, 0.6);
        --border-subtle: rgba(255, 255, 255, 0.08);
        --text-base: rgba(255, 255, 255, 0.92);
        --text-muted: rgba(255, 255, 255, 0.70);
      }}
      body {{ 
        font-family: 'Inter', system-ui, -apple-system, sans-serif; 
        margin: 0; 
        background: var(--bg-main); 
        color: var(--text-base); 
        display: flex;
        justify-content: center;
        align-items: center;
        min-height: 100vh;
      }}
      .glass-panel {{ 
        width: 100%;
        max-width: 460px; 
        padding: 40px 32px; 
        background: var(--glass-bg);
        backdrop-filter: blur(12px);
        -webkit-backdrop-filter: blur(12px);
        border: 1px solid var(--border-subtle);
        border-radius: 16px;
        box-shadow: 0 8px 32px 0 rgba(0, 0, 0, 0.3);
        text-align: center;
        margin: 20px;
        box-sizing: border-box;
      }}
      .icon {{ margin-bottom: 24px; }}
      h2 {{ 
        margin: 0 0 16px 0; 
        font-size: 24px;
        font-weight: 600;
        color: var(--text-base);
      }}
      p {{ 
        margin: 0 0 32px 0; 
        font-size: 16px;
        line-height: 1.5;
        color: var(--text-muted);
      }}
      .action-hint {{
        display: inline-block;
        padding: 12px 24px;
        background: rgba(255, 255, 255, 0.05);
        border: 1px solid var(--border-subtle);
        border-radius: 8px;
        font-size: 14px;
        font-weight: 500;
        color: var(--text-base);
      }}
    </style>
  </head>
  <body>
    <div class="glass-panel">
      <div class="icon">{icon_svg}</div>
      <h2>{safe_title}</h2>
      <p>{safe_message}</p>
      <div class="action-hint">You can safely close this tab and return to {app_name}.</div>
    </div>
  </body>
</html>"#
    )
}

pub fn respond_with_callback_html(status: StatusCode, title: &str, message: &str) -> Response {
    (
        status,
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        render_callback_html(title, message),
    )
        .into_response()
}

pub fn build_callback_url(base_url: Option<&str>, port: u16, callback_path: &str) -> String {
    if let Some(raw_base) = base_url.map(str::trim).filter(|s| !s.is_empty()) {
        let mut base = raw_base.trim_end_matches('/').to_string();
        if !base.starts_with("http://") && !base.starts_with("https://") {
            base = format!("http://{}", base);
        }

        if let Ok(mut parsed) = Url::parse(&base) {
            if parsed.host_str() == Some("127.0.0.1") {
                let _ = parsed.set_host(Some("localhost"));
                base = parsed.origin().ascii_serialization();
            }
        }

        return format!("{}{}", base, callback_path);
    }

    let resolved_port = if port == 0 { 9090 } else { port };
    format!("http://localhost:{}{}", resolved_port, callback_path)
}

#[derive(Clone)]
pub struct OAuthServer {
    provider: String,
    callback_path: String,
    authorize_endpoint: String,
    scope: String,
    session_ttl: Duration,
    base_url: Option<String>,
    port: u16,
    inner: Arc<Mutex<OAuthServerInner>>,
}

impl OAuthServer {
    pub fn new(options: OAuthServerOptions) -> Self {
        Self {
            provider: options.provider,
            callback_path: options.callback_path,
            authorize_endpoint: options.authorize_endpoint,
            scope: options.scope,
            session_ttl: Duration::from_millis(options.session_ttl_ms),
            base_url: options.base_url,
            port: options.port,
            inner: Arc::new(Mutex::new(OAuthServerInner {
                sessions: HashMap::new(),
                state_to_session_id: HashMap::new(),
                rate_limit_map: HashMap::new(),
                active_config: OAuthConfig::default(),
                exchange_token: options.exchange_token,
            })),
        }
    }

    pub fn default_startgg(port: u16) -> Self {
        Self::new(OAuthServerOptions {
            provider: "start.gg".to_string(),
            callback_path: STARTGG_OAUTH_CALLBACK_PATH.to_string(),
            authorize_endpoint: STARTGG_OAUTH_AUTHORIZE_ENDPOINT.to_string(),
            scope: STARTGG_OAUTH_SCOPES.to_string(),
            session_ttl_ms: DEFAULT_OAUTH_SESSION_TTL_MS,
            base_url: None,
            port,
            exchange_token: Arc::new(|_code, _redirect_uri, _cfg| {
                Box::pin(async {
                    Err("start.gg OAuth token exchange handler is not configured".to_string())
                })
            }),
        })
    }

    pub fn default_challonge(port: u16) -> Self {
        Self::new(OAuthServerOptions {
            provider: "Challonge".to_string(),
            callback_path: CHALLONGE_OAUTH_CALLBACK_PATH.to_string(),
            authorize_endpoint: CHALLONGE_OAUTH_AUTHORIZE_ENDPOINT.to_string(),
            scope: CHALLONGE_OAUTH_SCOPES.to_string(),
            session_ttl_ms: DEFAULT_OAUTH_SESSION_TTL_MS,
            base_url: None,
            port,
            exchange_token: Arc::new(|_code, _redirect_uri, _cfg| {
                Box::pin(async {
                    Err("Challonge OAuth token exchange handler is not configured".to_string())
                })
            }),
        })
    }

    pub fn set_exchange_token_fn(&self, exchange_fn: ExchangeTokenFn) {
        self.inner.lock().exchange_token = exchange_fn;
    }

    pub fn callback_url(&self) -> String {
        build_callback_url(self.base_url.as_deref(), self.port, &self.callback_path)
    }

    fn cleanup_locked(inner: &mut OAuthServerInner) {
        let now = Instant::now();
        let mut to_remove = Vec::new();

        for (session_id, session) in inner.sessions.iter_mut() {
            if session.expires_at > now {
                continue;
            }

            if session.status == OAuthSessionState::Pending {
                session.status = OAuthSessionState::Expired;
            } else {
                to_remove.push((session_id.clone(), session.state.clone()));
            }
        }

        for (session_id, state) in to_remove {
            inner.sessions.remove(&session_id);
            inner.state_to_session_id.remove(&state);
        }

        inner
            .rate_limit_map
            .retain(|_, data| now.duration_since(data.timestamp) <= RATE_LIMIT_WINDOW);
    }

    pub fn create_session(&self, config: OAuthConfig) -> CreateSessionResult {
        let state = generate_uuid_v4();
        let session_id = generate_uuid_v4();
        let expires_at = Instant::now() + self.session_ttl;

        {
            let mut inner = self.inner.lock();
            Self::cleanup_locked(&mut inner);
            inner.active_config = config.clone();

            let new_session = OAuthSession {
                session_id: session_id.clone(),
                state: state.clone(),
                expires_at,
                status: OAuthSessionState::Pending,
                token: None,
                error: None,
                config: config.clone(),
            };

            inner
                .state_to_session_id
                .insert(state.clone(), session_id.clone());
            inner.sessions.insert(session_id.clone(), new_session);
        }

        let callback_url = self.callback_url();
        let query = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("response_type", "code")
            .append_pair("client_id", &config.client_id)
            .append_pair("redirect_uri", &callback_url)
            .append_pair("scope", &self.scope)
            .append_pair("state", &state)
            .finish();

        CreateSessionResult {
            session_id,
            auth_url: format!("{}?{}", self.authorize_endpoint, query),
        }
    }

    pub fn get_session_status(&self, session_id: &str) -> Option<OAuthSessionStatus> {
        let mut inner = self.inner.lock();
        Self::cleanup_locked(&mut inner);

        let session = inner.sessions.get_mut(session_id)?;
        let token = if session.status == OAuthSessionState::Completed {
            session.token.take()
        } else {
            None
        };
        let error = if session.status == OAuthSessionState::Error {
            session.error.clone()
        } else {
            None
        };

        Some(OAuthSessionStatus {
            status: session.status,
            token,
            error,
        })
    }

    pub fn resolve_session_status<E>(
        &self,
        session_id: &str,
        persist_token: impl FnOnce(&str) -> Result<(), E>,
    ) -> Option<Result<OAuthSessionStatus, E>> {
        let mut inner = self.inner.lock();
        Self::cleanup_locked(&mut inner);

        let session = inner.sessions.get_mut(session_id)?;
        if session.status == OAuthSessionState::Completed {
            if let Some(token) = session.token.as_deref() {
                if let Err(err) = persist_token(token) {
                    return Some(Err(err));
                }
                session.token = None;
            }
        }

        let error = if session.status == OAuthSessionState::Error {
            session.error.clone()
        } else {
            None
        };

        Some(Ok(OAuthSessionStatus {
            status: session.status,
            token: None,
            error,
        }))
    }

    pub fn handle_callback(&self, query: &OAuthCallbackQuery, client_ip: &str) -> Response {
        let (session_id, code, callback_url, config, exchange_fn) = {
            let mut inner = self.inner.lock();
            Self::cleanup_locked(&mut inner);

            let ip = if client_ip.trim().is_empty() {
                "unknown"
            } else {
                client_ip.trim()
            };
            let now = Instant::now();
            let entry = inner
                .rate_limit_map
                .entry(ip.to_string())
                .or_insert(RateLimitEntry {
                    count: 0,
                    timestamp: now,
                });

            if now.duration_since(entry.timestamp) > RATE_LIMIT_WINDOW {
                entry.count = 1;
                entry.timestamp = now;
            } else {
                entry.count += 1;
            }

            if entry.count > RATE_LIMIT_MAX_REQUESTS {
                return respond_with_callback_html(
                    StatusCode::TOO_MANY_REQUESTS,
                    "Too Many Requests",
                    "Rate limit exceeded. Try again later.",
                );
            }

            let state = query.state.as_deref().unwrap_or("");
            let code = query.code.as_deref().unwrap_or("");
            let error = query.error.as_deref().unwrap_or("");

            // single-use state prevents duplicate callbacks from re-exchanging a consumed code
            let Some(found_session_id) = inner.state_to_session_id.remove(state) else {
                return respond_with_callback_html(
                    StatusCode::BAD_REQUEST,
                    "Invalid OAuth",
                    "No active OAuth session found for this authorization.",
                );
            };

            let Some(session) = inner.sessions.get_mut(&found_session_id) else {
                return respond_with_callback_html(
                    StatusCode::BAD_REQUEST,
                    "Invalid OAuth",
                    "No active OAuth session found for this authorization.",
                );
            };

            if session.status != OAuthSessionState::Pending {
                return respond_with_callback_html(
                    StatusCode::BAD_REQUEST,
                    "Invalid OAuth",
                    "This OAuth session has already been processed.",
                );
            }

            if session.expires_at <= now {
                session.status = OAuthSessionState::Expired;
                return respond_with_callback_html(
                    StatusCode::BAD_REQUEST,
                    "Session expired",
                    &format!(
                        "OAuth session expired. Restart authorization from {}.",
                        crate::brand::APP_NAME
                    ),
                );
            }

            if !error.is_empty() {
                session.status = OAuthSessionState::Error;
                session.error = Some(error.to_string());
                return respond_with_callback_html(
                    StatusCode::BAD_REQUEST,
                    "OAuth canceled",
                    &format!("Provider {} returned error: {}", self.provider, error),
                );
            }

            if code.is_empty() {
                session.status = OAuthSessionState::Error;
                session.error = Some("Missing authorization code".to_string());
                return respond_with_callback_html(
                    StatusCode::BAD_REQUEST,
                    "Incomplete OAuth",
                    "Missing authorization code in OAuth callback.",
                );
            }

            let session_id = session.session_id.clone();
            let session_cfg = session.config.clone();
            let cfg = if session_cfg.client_id.is_empty() {
                inner.active_config.clone()
            } else {
                session_cfg
            };

            (
                session_id,
                code.to_string(),
                self.callback_url(),
                cfg,
                inner.exchange_token.clone(),
            )
        };

        let inner_ref = self.inner.clone();
        tokio::spawn(async move {
            match exchange_fn(code, callback_url, config).await {
                Ok(token) => {
                    let mut guard = inner_ref.lock();
                    if let Some(session) = guard.sessions.get_mut(&session_id) {
                        session.status = OAuthSessionState::Completed;
                        session.token = Some(token);
                        session.error = None;
                    }
                }
                Err(err_msg) => {
                    let mut guard = inner_ref.lock();
                    if let Some(session) = guard.sessions.get_mut(&session_id) {
                        session.status = OAuthSessionState::Error;
                        session.error = Some(err_msg);
                    }
                }
            }
        });

        respond_with_callback_html(
            StatusCode::OK,
            "Authorization received",
            "Authorization received. Completing authentication in the background.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;

    #[test]
    fn renders_callback_html_with_glass_panel_and_escaped_entities() {
        let success_html = render_callback_html(
            "Authorization received",
            "Authorization received. Completing authentication in the background.",
        );
        assert!(success_html.contains(r#"<div class="glass-panel">"#));
        assert!(success_html.contains("#4caf50"));
        assert!(success_html.contains("<title>Authorization received - Scoreko</title>"));

        let err_html = render_callback_html("OAuth canceled", "<script>alert('xss')</script>");
        assert!(err_html.contains("#E66B3C"));
        assert!(err_html.contains("&lt;script&gt;alert(&#39;xss&#39;)&lt;/script&gt;"));
    }

    #[test]
    fn callback_url_rewrites_127_0_0_1_to_localhost() {
        assert_eq!(
            build_callback_url(Some("http://127.0.0.1:9090/"), 9090, "/startgg/callback"),
            "http://localhost:9090/startgg/callback"
        );
        assert_eq!(
            build_callback_url(None, 9090, "/challonge/callback"),
            "http://localhost:9090/challonge/callback"
        );
    }

    #[tokio::test]
    async fn oauth_session_lifecycle_and_rate_limiting_work() {
        let server = OAuthServer::new(OAuthServerOptions {
            provider: "start.gg".to_string(),
            callback_path: STARTGG_OAUTH_CALLBACK_PATH.to_string(),
            authorize_endpoint: STARTGG_OAUTH_AUTHORIZE_ENDPOINT.to_string(),
            scope: STARTGG_OAUTH_SCOPES.to_string(),
            session_ttl_ms: 60_000,
            base_url: None,
            port: 9090,
            exchange_token: Arc::new(|code, _redirect, _cfg| {
                Box::pin(async move { Ok(format!("exchanged_{}", code)) })
            }),
        });

        let created = server.create_session(OAuthConfig {
            client_id: "test-client-id".to_string(),
            client_secret: None,
        });
        assert!(created
            .auth_url
            .starts_with("https://www.start.gg/api/-/rest/oauth/authorize?"));
        assert!(created.auth_url.contains("client_id=test-client-id"));

        let parsed_url = Url::parse(&created.auth_url).unwrap();
        let state = parsed_url
            .query_pairs()
            .find(|(k, _)| k == "state")
            .map(|(_, v)| v.to_string())
            .unwrap();

        let initial_status = server.get_session_status(&created.session_id).unwrap();
        assert_eq!(initial_status.status, OAuthSessionState::Pending);

        let res = server.handle_callback(
            &OAuthCallbackQuery {
                state: Some(state),
                code: Some("oauth_code_123".to_string()),
                error: None,
            },
            "127.0.0.1",
        );
        assert_eq!(res.status(), StatusCode::OK);
        let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
        let html = String::from_utf8(body.to_vec()).unwrap();
        assert!(html.contains("Authorization received"));

        tokio::time::sleep(Duration::from_millis(20)).await;

        // token should only be handed out once per session
        let completed = server.get_session_status(&created.session_id).unwrap();
        assert_eq!(completed.status, OAuthSessionState::Completed);
        assert_eq!(completed.token.as_deref(), Some("exchanged_oauth_code_123"));

        let completed_again = server.get_session_status(&created.session_id).unwrap();
        assert_eq!(completed_again.status, OAuthSessionState::Completed);
        assert_eq!(completed_again.token, None);

        for _ in 0..10 {
            let _ = server.handle_callback(&OAuthCallbackQuery::default(), "10.0.0.42");
        }
        let limited_res = server.handle_callback(&OAuthCallbackQuery::default(), "10.0.0.42");
        assert_eq!(limited_res.status(), StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn oauth_callback_rejects_state_replay_without_overwriting_completed_session() {
        let server = OAuthServer::new(OAuthServerOptions {
            provider: "start.gg".to_string(),
            callback_path: STARTGG_OAUTH_CALLBACK_PATH.to_string(),
            authorize_endpoint: STARTGG_OAUTH_AUTHORIZE_ENDPOINT.to_string(),
            scope: STARTGG_OAUTH_SCOPES.to_string(),
            session_ttl_ms: 60_000,
            base_url: None,
            port: 9090,
            exchange_token: Arc::new(|code, _redirect, _cfg| {
                Box::pin(async move { Ok(format!("tok_{}", code)) })
            }),
        });

        let created = server.create_session(OAuthConfig {
            client_id: "cid".to_string(),
            client_secret: None,
        });
        let state = Url::parse(&created.auth_url)
            .unwrap()
            .query_pairs()
            .find(|(k, _)| k == "state")
            .map(|(_, v)| v.to_string())
            .unwrap();

        let first = server.handle_callback(
            &OAuthCallbackQuery {
                state: Some(state.clone()),
                code: Some("code1".to_string()),
                error: None,
            },
            "127.0.0.1",
        );
        assert_eq!(first.status(), StatusCode::OK);
        tokio::time::sleep(Duration::from_millis(20)).await;

        let replay = server.handle_callback(
            &OAuthCallbackQuery {
                state: Some(state),
                code: Some("code1".to_string()),
                error: None,
            },
            "127.0.0.1",
        );
        assert_eq!(replay.status(), StatusCode::BAD_REQUEST);

        let status = server.get_session_status(&created.session_id).unwrap();
        assert_eq!(status.status, OAuthSessionState::Completed);
        assert_eq!(status.token.as_deref(), Some("tok_code1"));
    }

    #[tokio::test]
    async fn resolve_session_status_keeps_token_when_persistence_fails() {
        let server = OAuthServer::new(OAuthServerOptions {
            provider: "start.gg".to_string(),
            callback_path: STARTGG_OAUTH_CALLBACK_PATH.to_string(),
            authorize_endpoint: STARTGG_OAUTH_AUTHORIZE_ENDPOINT.to_string(),
            scope: STARTGG_OAUTH_SCOPES.to_string(),
            session_ttl_ms: 60_000,
            base_url: None,
            port: 9090,
            exchange_token: Arc::new(|code, _redirect, _cfg| {
                Box::pin(async move { Ok(format!("tok_{}", code)) })
            }),
        });

        let created = server.create_session(OAuthConfig {
            client_id: "cid".to_string(),
            client_secret: None,
        });
        let state = Url::parse(&created.auth_url)
            .unwrap()
            .query_pairs()
            .find(|(k, _)| k == "state")
            .map(|(_, v)| v.to_string())
            .unwrap();

        let res = server.handle_callback(
            &OAuthCallbackQuery {
                state: Some(state),
                code: Some("persist_fail".to_string()),
                error: None,
            },
            "127.0.0.1",
        );
        assert_eq!(res.status(), StatusCode::OK);
        tokio::time::sleep(Duration::from_millis(20)).await;

        let failed = server
            .resolve_session_status(&created.session_id, |_tok| Err("disk full"))
            .unwrap();
        assert_eq!(failed, Err("disk full"));

        // retry must still receive the token rather than reporting completed without saving
        let mut persisted = None;
        let succeeded = server
            .resolve_session_status(&created.session_id, |tok| -> Result<(), &'static str> {
                persisted = Some(tok.to_string());
                Ok(())
            })
            .unwrap()
            .unwrap();
        assert_eq!(succeeded.status, OAuthSessionState::Completed);
        assert_eq!(succeeded.token, None);
        assert_eq!(persisted.as_deref(), Some("tok_persist_fail"));
    }
}
