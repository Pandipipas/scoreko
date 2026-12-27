pub mod brand;
pub mod challonge;
pub mod config;
pub mod logging;
pub mod navigation;
pub mod packs;
pub mod paths;
pub mod player_history;
pub mod replicants;
pub mod shortcuts;
pub mod startgg;
pub mod updater;
pub mod util;
pub mod window;

use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::{anyhow, Context, Result};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, Path as AxumPath, Query, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tower_http::cors::CorsLayer;
use tower_http::services::ServeDir;
use tracing::{error, info, warn};

use crate::challonge::handlers::handle_challonge_rpc;
use crate::challonge::service::ChallongeService;
use crate::config::{AppRuntimeConfig, BundleConfig};
pub use crate::logging::{init_logging, write_fatal};
use crate::packs::handlers::handle_pack_rpc;
use crate::packs::server::serve_pack_asset_handler;
use crate::packs::service::PacksService;
use crate::paths::{safe_child_path, ApplicationPaths};
use crate::player_history::handlers::handle_player_history_rpc;
use crate::player_history::service::PlayerHistoryService;
use crate::replicants::ReplicantStore;
use crate::shortcuts::{GlobalShortcutService, GlobalShortcutsConfig};
use crate::startgg::handlers::handle_startgg_rpc;
use crate::startgg::service::StartggService;
use crate::updater::{UpdateChoice, UpdateService};
use crate::util::oauth_server::{OAuthCallbackQuery, OAuthServer};
use crate::util::token_store::TokenStore;

#[derive(Clone)]
pub struct AppState {
    pub replicants: Arc<ReplicantStore>,
    pub runtime_config: Arc<AppRuntimeConfig>,
    pub bundle_config: Arc<BundleConfig>,
    pub paths: Arc<ApplicationPaths>,
    pub token_store: Arc<TokenStore>,
    pub startgg_oauth: Arc<OAuthServer>,
    pub challonge_oauth: Arc<OAuthServer>,
    pub packs_service: Arc<PacksService>,
    pub startgg_service: Arc<StartggService>,
    pub challonge_service: Arc<ChallongeService>,
    pub player_history_service: Arc<PlayerHistoryService>,
    pub update_service: Arc<UpdateService>,
    pub shortcuts_service: Arc<GlobalShortcutService>,
}

impl AppState {
    pub fn new(
        replicants: Arc<ReplicantStore>,
        runtime_config: Arc<AppRuntimeConfig>,
        bundle_config: Arc<BundleConfig>,
        paths: Arc<ApplicationPaths>,
    ) -> Self {
        let port = runtime_config.server_port.parse::<u16>().unwrap_or(9090);
        let token_store = Arc::new(TokenStore::new(
            replicants.clone(),
            paths.encryption_key_path.clone(),
        ));
        token_store.reconcile_auth_state();
        let startgg_oauth = Arc::new(OAuthServer::default_startgg(port));
        let challonge_oauth = Arc::new(OAuthServer::default_challonge(port));
        let packs_service = Arc::new(PacksService::new(
            replicants.clone(),
            paths.packs_dir.clone(),
        ));
        let startgg_service = Arc::new(StartggService::new(
            replicants.clone(),
            bundle_config.clone(),
            token_store.clone(),
            startgg_oauth.clone(),
        ));
        let challonge_service = Arc::new(ChallongeService::new(
            replicants.clone(),
            bundle_config.clone(),
            token_store.clone(),
            challonge_oauth.clone(),
        ));
        let player_history_service = Arc::new(PlayerHistoryService::new(
            paths.player_history_path.clone(),
            replicants.clone(),
            startgg_service.clone(),
            challonge_service.clone(),
        ));
        let update_service = Arc::new(UpdateService::new(
            env!("CARGO_PKG_VERSION"),
            crate::brand::DEFAULT_GITHUB_OWNER,
            crate::brand::DEFAULT_GITHUB_REPO,
            paths.pending_changelog_path.clone(),
            Some(replicants.clone()),
        ));
        let shortcuts_service = Arc::new(GlobalShortcutService::new(
            replicants.clone(),
            paths.app_home_dir.join("cfg").join("global-shortcuts.json"),
        ));

        Self {
            replicants,
            runtime_config,
            bundle_config,
            paths,
            token_store,
            startgg_oauth,
            challonge_oauth,
            packs_service,
            startgg_service,
            challonge_service,
            player_history_service,
            update_service,
            shortcuts_service,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpcRequest {
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RpcResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl RpcResponse {
    pub fn success(data: Value) -> Self {
        Self {
            ok: true,
            data: Some(data),
            error: None,
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            data: None,
            error: Some(message.into()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum WsClientMessage {
    #[serde(rename = "replicant:set")]
    SetReplicant { name: String, value: Value },
    #[serde(rename = "replicant:reset")]
    ResetReplicant { name: String },
    #[serde(rename = "replicant:get")]
    GetReplicant { name: String },
    #[serde(rename = "ping")]
    Ping,
}

const DASHBOARD_ENTRY_REL_PATH: &str = "dashboard/main.html";
const SCOREBOARD_ENTRY_REL_PATH: &str = "graphics/scoreboard/main.html";
const COMMENTARY_ENTRY_REL_PATH: &str = "graphics/commentary/main.html";

fn extract_route_path(route_with_query: &str) -> &str {
    route_with_query
        .split('?')
        .next()
        .unwrap_or(route_with_query)
        .trim_matches('/')
}

fn is_sensitive_replicant(name: &str) -> bool {
    name == "integration_tokens"
}

fn is_read_only_external_replicant(name: &str) -> bool {
    name == "integration_tokens" || name == "packsConfig"
}

fn is_allowed_host(host_val: &HeaderValue) -> bool {
    let Ok(raw) = host_val.to_str() else {
        return false;
    };
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return false;
    }
    let host_only = if let Some(rest) = trimmed.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else {
        trimmed.split(':').next().unwrap_or("")
    };
    matches!(host_only, "127.0.0.1" | "localhost" | "::1")
}

fn allowed_origin_strings(state: &AppState) -> Vec<String> {
    let port = state.runtime_config.server_port.trim();
    let mut origins = vec![
        "tauri://localhost".to_string(),
        "http://tauri.localhost".to_string(),
        "https://tauri.localhost".to_string(),
    ];

    if !port.is_empty() && port != "0" {
        origins.push(format!("http://127.0.0.1:{}", port));
        origins.push(format!("http://localhost:{}", port));
    }
    if port.is_empty() || port == "0" || port == "9090" {
        let default_ip = "http://127.0.0.1:9090".to_string();
        let default_host = "http://localhost:9090".to_string();
        if !origins.contains(&default_ip) {
            origins.push(default_ip);
        }
        if !origins.contains(&default_host) {
            origins.push(default_host);
        }
    }

    #[cfg(debug_assertions)]
    {
        origins.push("http://localhost:5173".to_string());
        origins.push("http://127.0.0.1:5173".to_string());
        origins.push("http://localhost:1420".to_string());
        origins.push("http://127.0.0.1:1420".to_string());
    }

    origins
}

pub fn is_allowed_origin(origin_val: &HeaderValue, state: &AppState) -> bool {
    let Ok(origin_str) = origin_val.to_str() else {
        return false;
    };
    let trimmed = origin_str.trim();
    allowed_origin_strings(state)
        .iter()
        .any(|allowed| allowed == trimmed)
}

fn check_origin_and_fetch_site(
    headers: &HeaderMap,
    state: &AppState,
    path: &str,
) -> Option<Response> {
    if let Some(origin_val) = headers.get(header::ORIGIN) {
        if !is_allowed_origin(origin_val, state) {
            warn!(
                scope = "security",
                "Blocked request to '{}' with disallowed Origin: {:?}", path, origin_val
            );
            return Some(
                (
                    StatusCode::FORBIDDEN,
                    Json(json!({
                        "error": "Forbidden: Disallowed or external Origin"
                    })),
                )
                    .into_response(),
            );
        }
    }

    if let Some(site) = headers.get("sec-fetch-site").and_then(|v| v.to_str().ok()) {
        if site.eq_ignore_ascii_case("cross-site") {
            warn!(
                scope = "security",
                "Blocked cross-site request to '{}' via Sec-Fetch-Site", path
            );
            return Some(
                (
                    StatusCode::FORBIDDEN,
                    Json(json!({
                        "error": "Forbidden: Cross-site request rejected"
                    })),
                )
                    .into_response(),
            );
        }
    }

    None
}

// block DNS rebinding (bad Host header) and cross-site calls to /api or /ws
pub async fn origin_guard_middleware(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path().to_string();

    if let Some(host_val) = req.headers().get(header::HOST) {
        if !is_allowed_host(host_val) {
            warn!(
                scope = "security",
                "Blocked request to '{}' with disallowed Host: {:?}", path, host_val
            );
            return (
                StatusCode::FORBIDDEN,
                Json(json!({
                    "error": "Forbidden: Disallowed Host header"
                })),
            )
                .into_response();
        }
    }

    if path.starts_with("/api/") || path == "/ws" {
        if let Some(resp) = check_origin_and_fetch_site(req.headers(), &state, &path) {
            return resp;
        }
    }

    next.run(req).await
}

async fn security_headers_middleware(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let headers = res.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::X_FRAME_OPTIONS,
        HeaderValue::from_static("SAMEORIGIN"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    res
}

pub fn build_router(state: AppState) -> Router {
    let dist_dir = state.paths.root_path.join("dist");
    let static_dir = state.paths.root_path.join("static");

    #[cfg_attr(not(debug_assertions), allow(unused_mut))]
    let mut router = Router::new()
        .route("/ws", get(ws_handler))
        .route("/api/replicants", get(list_replicants_handler))
        .route(
            "/api/replicants/{name}",
            get(get_replicant_handler).put(put_replicant_handler),
        )
        .route(
            "/api/replicants/{name}/reset",
            post(reset_replicant_handler),
        )
        .route("/api/rpc", post(rpc_handler))
        .route("/api/updater/state", get(updater_state_handler))
        .route("/api/updater/choice", post(updater_choice_handler))
        .route("/api/updater/changelog", get(updater_changelog_handler));

    #[cfg(debug_assertions)]
    {
        router = router
            .route(
                "/api/updater/mock/latest.json",
                get(mock_updater_manifest_handler),
            )
            .route(
                "/api/updater/mock/download/{*path}",
                get(mock_updater_download_handler),
            )
            .route(
                "/api/updater/mock/trigger",
                post(mock_updater_trigger_handler),
            );
    }

    let mut router = router
        .route("/packs/{*path}", get(serve_pack_asset_handler))
        .route("/startgg/callback", get(startgg_oauth_callback_handler))
        .route("/challonge/callback", get(challonge_oauth_callback_handler))
        .route("/", get(dashboard_page_handler))
        .route("/dashboard", get(dashboard_page_handler))
        .route("/dashboard/", get(dashboard_page_handler))
        .route("/dashboard/main.html", get(dashboard_page_handler))
        .route("/graphics/scoreboard", get(scoreboard_page_handler))
        .route("/graphics/scoreboard/", get(scoreboard_page_handler))
        .route(
            "/graphics/scoreboard/main.html",
            get(scoreboard_page_handler),
        )
        .route("/graphics/commentary", get(commentary_page_handler))
        .route("/graphics/commentary/", get(commentary_page_handler))
        .route(
            "/graphics/commentary/main.html",
            get(commentary_page_handler),
        );

    let configured_dashboard_path = extract_route_path(&state.runtime_config.main_dashboard_route);
    if !configured_dashboard_path.is_empty()
        && configured_dashboard_path != "dashboard"
        && configured_dashboard_path != DASHBOARD_ENTRY_REL_PATH
    {
        let custom_route = format!("/{}", configured_dashboard_path);
        router = router.route(&custom_route, get(dashboard_page_handler));
    }

    let mut allowed_origins: Vec<HeaderValue> = Vec::new();
    for origin in allowed_origin_strings(&state) {
        if let Ok(hv) = origin.parse::<HeaderValue>() {
            if !allowed_origins.contains(&hv) {
                allowed_origins.push(hv);
            }
        }
    }

    let cors_layer = CorsLayer::new()
        .allow_origin(allowed_origins)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::CONTENT_TYPE,
            header::AUTHORIZATION,
            header::ACCEPT,
            header::ORIGIN,
        ]);

    router
        .nest_service("/static", ServeDir::new(static_dir))
        .fallback_service(ServeDir::new(dist_dir))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            origin_guard_middleware,
        ))
        .layer(cors_layer)
        .layer(middleware::from_fn(security_headers_middleware))
        .with_state(state)
}

async fn serve_dist_html(state: &AppState, relative_path: &str) -> Response {
    let dist_dir = state.paths.root_path.join("dist");
    let file_path = dist_dir.join(relative_path);

    match tokio::fs::read(&file_path).await {
        Ok(bytes) => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                (
                    header::CONTENT_SECURITY_POLICY,
                    crate::window::CONTENT_SECURITY_POLICY,
                ),
            ],
            bytes,
        )
            .into_response(),
        Err(_) => {
            warn!(
                "Frontend entry '{}' not found in '{}'",
                relative_path,
                dist_dir.display()
            );
            (
                StatusCode::NOT_FOUND,
                Json(json!({
                    "error": format!(
                        "Frontend entry '{}' not found. Run 'npm run build' first.",
                        relative_path
                    )
                })),
            )
                .into_response()
        }
    }
}

async fn dashboard_page_handler(State(state): State<AppState>) -> Response {
    let configured_rel = extract_route_path(&state.runtime_config.main_dashboard_route);
    let dist_dir = state.paths.root_path.join("dist");
    if !configured_rel.is_empty() {
        if let Ok(custom_file) = safe_child_path(&dist_dir, configured_rel) {
            if tokio::fs::metadata(&custom_file)
                .await
                .map(|m| m.is_file())
                .unwrap_or(false)
            {
                return serve_dist_html(&state, configured_rel).await;
            }
        }
    }
    serve_dist_html(&state, DASHBOARD_ENTRY_REL_PATH).await
}

async fn scoreboard_page_handler(State(state): State<AppState>) -> Response {
    serve_dist_html(&state, SCOREBOARD_ENTRY_REL_PATH).await
}

async fn commentary_page_handler(State(state): State<AppState>) -> Response {
    serve_dist_html(&state, COMMENTARY_ENTRY_REL_PATH).await
}

async fn updater_state_handler(State(state): State<AppState>) -> Json<Value> {
    Json(state.update_service.get_state_payload())
}

#[derive(Debug, Deserialize)]
pub struct UpdaterChoicePayload {
    pub choice: UpdateChoice,
}

async fn updater_choice_handler(
    State(state): State<AppState>,
    Json(payload): Json<UpdaterChoicePayload>,
) -> (StatusCode, Json<Value>) {
    match state.update_service.handle_choice(payload.choice) {
        Ok(_) => (StatusCode::OK, Json(json!({ "success": true }))),
        Err(err) => {
            warn!(scope = "updater", "Rejected updater choice: {}", err);
            (
                StatusCode::BAD_REQUEST,
                Json(json!({ "success": false, "error": "Invalid or unavailable updater choice" })),
            )
        }
    }
}

async fn updater_changelog_handler(State(state): State<AppState>) -> Json<Value> {
    Json(state.update_service.get_changelog_response())
}

#[cfg(debug_assertions)]
const MOCK_SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVUWDVxWnZkUFNlcFBGMnpzanZQL0wvVFF0QkxSbldSdkFxKzRvbUsxVUV1Z3RRcC9VU3JHaUkxdjc2MnNEeTNpZDNhb3I3YlJDOUVUeWVvdDZsTUhIcldvWjVoalVNMVFjPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzkxNjQ5MDUxCXRmaWxlOnBheWxvYWQJdHZlcnNpb246Mi4wLjAKRERxMkNMT0VsNWNRbUMyZUpSSGxuWlBWVmlPWnN1MUNqcFBLUW9laTRBL1hCZmtEcUdPMEIrUU1yY3JIZ0VRNXFWM21uZzc1dGRGV2hKcHFVWGg5QUE9PQ==";

#[cfg(debug_assertions)]
async fn mock_updater_manifest_handler(State(state): State<AppState>) -> Json<Value> {
    let port = &state.runtime_config.server_port;
    let download_url = format!(
        "http://127.0.0.1:{}/api/updater/mock/download/app-mock-payload",
        port
    );

    let platform_entry = json!({
        "url": download_url,
        "signature": MOCK_SIGNATURE,
    });

    Json(json!({
        "version": "2.0.0",
        "notes": format!("## {} 2.0.0 (Mock Update)\n- Local simulated updater release.\n- Minisign verification and changelog test payload.", crate::brand::APP_NAME),
        "pub_date": "2026-11-09T12:00:00Z",
        "platforms": {
            "linux-x86_64": platform_entry,
            "linux-x86_64-appimage": platform_entry,
            "linux-x86_64-deb": platform_entry,
            "linux-x86_64-rpm": platform_entry,
            "windows-x86_64": platform_entry,
            "windows-x86_64-nsis": platform_entry,
        }
    }))
}

#[cfg(debug_assertions)]
async fn mock_updater_download_handler() -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "application/octet-stream"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"app-mock-payload\"",
            ),
        ],
        axum::body::Bytes::from_static(b"test"),
    )
}

#[cfg(debug_assertions)]
fn trigger_mock_update(state: &AppState) {
    let port = &state.runtime_config.server_port;
    let update = crate::updater::UpdateInfo {
        version: "2.0.0".to_string(),
        title: format!("{} 2.0.0", crate::brand::APP_NAME),
        release_notes: format!(
            "## {} 2.0.0 (Mock Update)\n- Simulated local updater trigger.\n- Local download and installation test payload.",
            crate::brand::APP_NAME
        ),
        asset_name: "app-mock.zip".to_string(),
        download_url: format!(
            "http://127.0.0.1:{}/api/updater/mock/download/app-mock.zip",
            port
        ),
        asset_size: 4,
    };
    state.update_service.set_available(update);
    if let Some(ref handle) = state.update_service.get_app_handle() {
        let _ = crate::updater::open_update_window(handle, port);
    }
}

#[cfg(debug_assertions)]
async fn mock_updater_trigger_handler(State(state): State<AppState>) -> (StatusCode, Json<Value>) {
    trigger_mock_update(&state);
    (
        StatusCode::OK,
        Json(json!({ "success": true, "version": "2.0.0" })),
    )
}

async fn list_replicants_handler(State(state): State<AppState>) -> impl IntoResponse {
    Json(state.replicants.get_all_public())
}

async fn get_replicant_handler(
    AxumPath(name): AxumPath<String>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    if is_sensitive_replicant(&name) {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "Forbidden: Replicant access denied" })),
        )
            .into_response();
    }

    match state.replicants.get(&name) {
        Some(value) => (StatusCode::OK, Json(value)).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("Replicant '{}' not found", name) })),
        )
            .into_response(),
    }
}

fn unwrap_replicant_payload(payload: Value) -> Value {
    if let Some(obj) = payload.as_object() {
        if obj.len() == 1 {
            if let Some(inner) = obj.get("value") {
                return inner.clone();
            }
        }
    }
    payload
}

async fn put_replicant_handler(
    AxumPath(name): AxumPath<String>,
    State(state): State<AppState>,
    Json(payload): Json<Value>,
) -> impl IntoResponse {
    if is_read_only_external_replicant(&name) {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "Forbidden: Replicant cannot be modified externally" })),
        )
            .into_response();
    }

    let value = unwrap_replicant_payload(payload);
    match state.replicants.set(&name, value) {
        Ok(updated) => (StatusCode::OK, Json(updated)).into_response(),
        Err(err) => {
            if state.replicants.exists(&name) {
                error!(scope = "replicants", "Failed to update '{}': {}", name, err);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({ "error": "Failed to update replicant" })),
                )
                    .into_response()
            } else {
                (
                    StatusCode::NOT_FOUND,
                    Json(json!({ "error": format!("Replicant '{}' not found", name) })),
                )
                    .into_response()
            }
        }
    }
}

async fn reset_replicant_handler(
    AxumPath(name): AxumPath<String>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    if is_read_only_external_replicant(&name) {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "Forbidden: Replicant cannot be modified externally" })),
        )
            .into_response();
    }

    match state.replicants.reset_to_default(&name) {
        Ok(default_val) => (StatusCode::OK, Json(default_val)).into_response(),
        Err(err) => {
            if state.replicants.exists(&name) {
                error!(scope = "replicants", "Failed to reset '{}': {}", name, err);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({ "error": "Failed to reset replicant" })),
                )
                    .into_response()
            } else {
                (
                    StatusCode::NOT_FOUND,
                    Json(json!({ "error": format!("Replicant '{}' not found", name) })),
                )
                    .into_response()
            }
        }
    }
}

fn extract_client_ip(extensions: &axum::http::Extensions) -> String {
    extensions
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0.ip().to_string())
        .unwrap_or_else(|| "127.0.0.1".to_string())
}

async fn startgg_oauth_callback_handler(
    State(state): State<AppState>,
    extensions: axum::http::Extensions,
    Query(query): Query<OAuthCallbackQuery>,
) -> Response {
    let client_ip = extract_client_ip(&extensions);
    state.startgg_oauth.handle_callback(&query, &client_ip)
}

async fn challonge_oauth_callback_handler(
    State(state): State<AppState>,
    extensions: axum::http::Extensions,
    Query(query): Query<OAuthCallbackQuery>,
) -> Response {
    let client_ip = extract_client_ip(&extensions);
    state.challonge_oauth.handle_callback(&query, &client_ip)
}

async fn rpc_handler(
    State(state): State<AppState>,
    Json(req): Json<RpcRequest>,
) -> impl IntoResponse {
    let method = req.method.trim();
    match method {
        #[cfg(debug_assertions)]
        "updater:triggerMock" => {
            trigger_mock_update(&state);
            (
                StatusCode::OK,
                Json(RpcResponse::success(
                    json!({ "triggered": true, "version": "2.0.0" }),
                )),
            )
        }
        "updater:check" => {
            let app_handle_opt = state.update_service.get_app_handle();
            let override_opt = state.runtime_config.updater_endpoint_override.clone();
            let svc = state.update_service.clone();
            let port = state.runtime_config.server_port.clone();

            let check_future = async {
                if let Some(ref handle) = app_handle_opt {
                    svc.check_updates(handle, override_opt.as_deref()).await
                } else {
                    svc.check_github_releases().await
                }
            };

            match tokio::time::timeout(std::time::Duration::from_secs(15), check_future).await {
                Ok(Ok(Some(update))) => {
                    let version = update.version.clone();
                    svc.set_available(update);
                    if let Some(ref handle) = app_handle_opt {
                        let _ = crate::updater::open_update_window(handle, &port);
                    }
                    (
                        StatusCode::OK,
                        Json(RpcResponse::success(json!({
                            "status": "update_available",
                            "version": version
                        }))),
                    )
                }
                Ok(Ok(None)) => (
                    StatusCode::OK,
                    Json(RpcResponse::success(json!({
                        "status": "up_to_date"
                    }))),
                ),
                Ok(Err(err)) => {
                    warn!(scope = "updater", "Manual update check failed: {}", err);
                    (
                        StatusCode::OK,
                        Json(RpcResponse::success(json!({
                            "status": "error",
                            "error": err.to_string()
                        }))),
                    )
                }
                Err(_) => {
                    warn!(scope = "updater", "Manual update check timed out");
                    (
                        StatusCode::OK,
                        Json(RpcResponse::success(json!({
                            "status": "error",
                            "error": "Update check timed out"
                        }))),
                    )
                }
            }
        }
        "shortcuts:sync" => {
            match serde_json::from_value::<GlobalShortcutsConfig>(req.params.clone()) {
                Ok(cfg) => {
                    let status = state.shortcuts_service.sync_config(cfg);
                    (StatusCode::OK, Json(RpcResponse::success(json!(status))))
                }
                Err(err) => (
                    StatusCode::BAD_REQUEST,
                    Json(RpcResponse::error(format!(
                        "Invalid global shortcut configuration: {}",
                        err
                    ))),
                ),
            }
        }
        "shortcuts:setPaused" => {
            let paused = req
                .params
                .get("paused")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let status = state.shortcuts_service.set_paused(paused);
            (StatusCode::OK, Json(RpcResponse::success(json!(status))))
        }
        _ => {
            if let Some(pack_response) =
                handle_pack_rpc(&state.packs_service, method, &req.params).await
            {
                return (StatusCode::OK, Json(pack_response));
            }

            if let Some(startgg_response) =
                handle_startgg_rpc(&state.startgg_service, method, &req.params).await
            {
                return (StatusCode::OK, Json(startgg_response));
            }

            if let Some(challonge_response) = handle_challonge_rpc(
                &state.challonge_service,
                &state.startgg_service,
                method,
                &req.params,
            )
            .await
            {
                return (StatusCode::OK, Json(challonge_response));
            }

            if let Some(history_response) =
                handle_player_history_rpc(&state.player_history_service, method, &req.params).await
            {
                return (StatusCode::OK, Json(history_response));
            }

            warn!(scope = "rpc", "Unhandled RPC method '{}'", method);
            (
                StatusCode::NOT_IMPLEMENTED,
                Json(RpcResponse::error(format!(
                    "RPC method '{}' is not implemented",
                    method
                ))),
            )
        }
    }
}

async fn ws_handler(ws: WebSocketUpgrade, State(state): State<AppState>) -> Response {
    ws.on_upgrade(move |socket| handle_ws_connection(socket, state))
}

fn sanitize_ws_replicant_error(state: &AppState, name: &str, err: &anyhow::Error) -> String {
    if state.replicants.exists(name) {
        error!(
            scope = "ws",
            "Replicant operation failed for '{}': {}", name, err
        );
        "Replicant operation failed".to_string()
    } else {
        format!("Replicant '{}' not found", name)
    }
}

async fn send_ws_json(
    sender: &mut futures_util::stream::SplitSink<WebSocket, Message>,
    payload: &Value,
) -> bool {
    if let Ok(text) = serde_json::to_string(payload) {
        return sender.send(Message::Text(text.into())).await.is_ok();
    }
    true
}

async fn send_ws_error(
    sender: &mut futures_util::stream::SplitSink<WebSocket, Message>,
    message: &str,
) {
    let _ = send_ws_json(sender, &json!({ "type": "error", "error": message })).await;
}

async fn handle_ws_connection(socket: WebSocket, state: AppState) {
    let (mut sender, mut receiver) = socket.split();
    let mut rx = state.replicants.subscribe();
    let mut shortcut_rx = state.shortcuts_service.subscribe_actions();

    let init_payload = json!({
        "type": "init",
        "replicants": state.replicants.get_all_public(),
    });

    if !send_ws_json(&mut sender, &init_payload).await {
        return;
    }

    let mut shortcuts_open = true;
    let mut ping_interval = tokio::time::interval(std::time::Duration::from_secs(30));
    ping_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    // consume the immediate first tick so we ping after a full interval
    ping_interval.tick().await;
    let mut awaiting_pong = false;

    loop {
        tokio::select! {
            _ = ping_interval.tick() => {
                if awaiting_pong {
                    warn!(scope = "ws", "Closing unresponsive WebSocket connection after missed pong");
                    break;
                }
                if sender.send(Message::Ping(Vec::new().into())).await.is_err() {
                    break;
                }
                awaiting_pong = true;
            }
            broadcast_res = rx.recv() => {
                match broadcast_res {
                    Ok(event) => {
                        if is_sensitive_replicant(&event.name) {
                            continue;
                        }
                        let msg = json!({
                            "type": "replicant:update",
                            "name": event.name,
                            "value": event.value,
                            "revision": event.revision,
                        });
                        if !send_ws_json(&mut sender, &msg).await {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                        warn!(scope = "ws", "Client lagged by {} messages; sending full snapshot", skipped);
                        let snapshot = json!({
                            "type": "init",
                            "replicants": state.replicants.get_all_public(),
                        });
                        if !send_ws_json(&mut sender, &snapshot).await {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
            shortcut_res = shortcut_rx.recv(), if shortcuts_open => {
                match shortcut_res {
                    Ok(event) => {
                        let msg = json!({
                            "type": "shortcut:action",
                            "action": event.action,
                        });
                        if !send_ws_json(&mut sender, &msg).await {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                        shortcuts_open = false;
                    }
                }
            }
            incoming = receiver.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        awaiting_pong = false;
                        match serde_json::from_str::<WsClientMessage>(&text) {
                            Ok(WsClientMessage::SetReplicant { name, value }) => {
                                if is_read_only_external_replicant(&name) {
                                    send_ws_error(
                                        &mut sender,
                                        "Forbidden: Replicant cannot be modified externally",
                                    )
                                    .await;
                                    continue;
                                }
                                if let Err(err) = state.replicants.set(&name, value) {
                                    let safe_err = sanitize_ws_replicant_error(&state, &name, &err);
                                    send_ws_error(&mut sender, &safe_err).await;
                                }
                            }
                            Ok(WsClientMessage::ResetReplicant { name }) => {
                                if is_read_only_external_replicant(&name) {
                                    send_ws_error(
                                        &mut sender,
                                        "Forbidden: Replicant cannot be modified externally",
                                    )
                                    .await;
                                    continue;
                                }
                                if let Err(err) = state.replicants.reset_to_default(&name) {
                                    let safe_err = sanitize_ws_replicant_error(&state, &name, &err);
                                    send_ws_error(&mut sender, &safe_err).await;
                                }
                            }
                            Ok(WsClientMessage::GetReplicant { name }) => {
                                if is_sensitive_replicant(&name) {
                                    send_ws_error(&mut sender, "Forbidden: Replicant access denied")
                                        .await;
                                    continue;
                                }
                                if let Some(val) = state.replicants.get(&name) {
                                    let reply = json!({
                                        "type": "replicant:update",
                                        "name": name,
                                        "value": val,
                                    });
                                    if !send_ws_json(&mut sender, &reply).await {
                                        break;
                                    }
                                }
                            }
                            Ok(WsClientMessage::Ping) => {
                                if !send_ws_json(&mut sender, &json!({ "type": "pong" })).await {
                                    break;
                                }
                            }
                            Err(err) => {
                                error!(scope = "ws", "Failed to parse client message: {}", err);
                            }
                        }
                    }
                    Some(Ok(Message::Ping(data))) => {
                        awaiting_pong = false;
                        if sender.send(Message::Pong(data)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Pong(_))) => {
                        awaiting_pong = false;
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {
                        awaiting_pong = false;
                    }
                    Some(Err(_)) => break,
                }
            }
        }
    }
}

async fn bind_server_listener(addr: SocketAddr, port: u16) -> Result<TcpListener> {
    match TcpListener::bind(addr).await {
        Ok(listener) => Ok(listener),
        Err(err) => {
            if err.kind() == std::io::ErrorKind::AddrInUse {
                error!("Port {} is already in use; set APP_PORT to override", port);
                Err(anyhow!(
                    "Port {} is already in use on {} (set APP_PORT to override): {}",
                    port,
                    addr,
                    err
                ))
            } else {
                Err(err).with_context(|| format!("Failed to bind Axum server on {}", addr))
            }
        }
    }
}

pub async fn spawn_server(state: AppState) -> Result<SocketAddr> {
    // verify packs and check updates in the background so SHA-256 hashing doesn't delay startup
    let packs_for_init = state.packs_service.clone();
    tokio::spawn(async move {
        packs_for_init.initialize().await;
    });
    state.startgg_service.initialize().await;
    state.challonge_service.initialize().await;

    let port: u16 = state
        .runtime_config
        .server_port
        .parse()
        .context("Invalid TCP port in runtime_config.server_port")?;
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = bind_server_listener(addr, port).await?;
    let local_addr = listener.local_addr()?;
    let router = build_router(state);

    info!("Axum server listening on http://{}", local_addr);

    tokio::spawn(async move {
        if let Err(err) = axum::serve(
            listener,
            router.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        {
            error!("Axum server error: {}", err);
        }
    });

    Ok(local_addr)
}
