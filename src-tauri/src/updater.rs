use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context, Result};
use axum::body::Bytes;
use axum::http::{header, StatusCode};
use http_body_util::{BodyExt, Full, Limited};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{Emitter, Manager};
use tracing::{info, warn};
use url::Url;

use crate::brand::{APP_NAME, APP_SLUG, UPDATER_USER_AGENT};
pub use crate::brand::{DEFAULT_GITHUB_OWNER, DEFAULT_GITHUB_REPO};
use crate::config::AppRuntimeConfig;
use crate::replicants::ReplicantStore;
use crate::util::fs::write_atomic;
use crate::util::html::escape_html;
use crate::util::http_client::{create_full_body_client, HyperClient};

// ignores pre-release/build tags, just grabs major.minor.patch
pub fn parse_semver(version: &str) -> Option<(u64, u64, u64)> {
    let trimmed = version.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() < 3 {
        return None;
    }
    let major = parts[0].parse::<u64>().ok()?;
    let minor = parts[1].parse::<u64>().ok()?;
    let patch = parts[2].parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(candidate: &str, current: &str) -> bool {
    match (parse_semver(candidate), parse_semver(current)) {
        (Some(c), Some(cur)) => c > cur,
        _ => false,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubAsset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubRelease {
    pub tag_name: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub assets: Vec<GitHubAsset>,
    #[serde(default)]
    pub prerelease: bool,
}

pub fn find_platform_asset<'a>(assets: &'a [GitHubAsset], os: &str) -> Option<&'a GitHubAsset> {
    match os.to_lowercase().as_str() {
        "windows" => assets.iter().find(|a| {
            let n = a.name.to_lowercase();
            n.ends_with(".exe") || n.ends_with(".msi")
        }),
        "linux" => assets.iter().find(|a| {
            let n = a.name.to_lowercase();
            n.ends_with(".appimage") || n.ends_with(".deb") || n.ends_with(".rpm")
        }),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub title: String,
    pub release_notes: String,
    pub asset_name: String,
    pub download_url: String,
    pub asset_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PendingChangelog {
    pub version: String,
    pub notes: String,
}

pub fn read_pending_changelog(path: &Path, current_version: &str) -> Option<PendingChangelog> {
    if !path.is_file() {
        return None;
    }
    let content = fs::read_to_string(path).ok()?;
    let record: PendingChangelog = serde_json::from_str(&content).ok()?;
    let clean_record_version = record.version.trim().trim_start_matches(['v', 'V']);
    let clean_current_version = current_version.trim().trim_start_matches(['v', 'V']);

    if clean_record_version == clean_current_version && !record.notes.trim().is_empty() {
        Some(record)
    } else {
        None
    }
}

pub fn write_pending_changelog(path: &Path, changelog: &PendingChangelog) -> Result<()> {
    let serialized =
        serde_json::to_string_pretty(changelog).context("Failed to serialize pending changelog")?;
    write_atomic(path, serialized.as_bytes())
        .with_context(|| format!("Failed to write pending changelog to {}", path.display()))?;
    Ok(())
}

pub fn remove_pending_changelog(path: &Path) -> Result<()> {
    if path.is_file() {
        fs::remove_file(path)
            .with_context(|| format!("Failed to remove pending changelog at {}", path.display()))?;
    }
    Ok(())
}

pub fn take_pending_changelog(path: &Path, current_version: &str) -> Option<PendingChangelog> {
    let changelog = read_pending_changelog(path, current_version);
    if changelog.is_some() {
        let _ = remove_pending_changelog(path);
    }
    changelog
}

fn sanitize_markdown_link_url(escaped_url: &str) -> Option<String> {
    let unescaped = escaped_url.replace("&amp;", "&");
    let parsed = Url::parse(unescaped.trim()).ok()?;
    if matches!(parsed.scheme(), "http" | "https") {
        Some(escape_html(parsed.as_str()))
    } else {
        None
    }
}

fn render_inline_markdown(line: &str) -> String {
    let mut escaped = escape_html(line);

    let mut code_parsed = String::new();
    let parts: Vec<&str> = escaped.split('`').collect();
    for (idx, part) in parts.iter().enumerate() {
        if idx % 2 == 1 {
            code_parsed.push_str("<code>");
            code_parsed.push_str(part);
            code_parsed.push_str("</code>");
        } else {
            code_parsed.push_str(part);
        }
    }
    escaped = code_parsed;

    while let Some(start) = escaped.find("**") {
        if let Some(end) = escaped[start + 2..].find("**") {
            let actual_end = start + 2 + end;
            let bold_text = &escaped[start + 2..actual_end];
            escaped = format!(
                "{}<strong>{}</strong>{}",
                &escaped[..start],
                bold_text,
                &escaped[actual_end + 2..]
            );
        } else {
            break;
        }
    }

    while let Some(start) = escaped.find('*') {
        if let Some(end) = escaped[start + 1..].find('*') {
            let actual_end = start + 1 + end;
            let italic_text = &escaped[start + 1..actual_end];
            escaped = format!(
                "{}<em>{}</em>{}",
                &escaped[..start],
                italic_text,
                &escaped[actual_end + 1..]
            );
        } else {
            break;
        }
    }

    let mut search_from = 0;
    while let Some(rel_open) = escaped[search_from..].find('[') {
        let open_bracket = search_from + rel_open;
        if let Some(close_bracket) = escaped[open_bracket + 1..].find(']') {
            let actual_close_bracket = open_bracket + 1 + close_bracket;
            if escaped[actual_close_bracket + 1..].starts_with('(') {
                if let Some(close_paren) = escaped[actual_close_bracket + 2..].find(')') {
                    let actual_close_paren = actual_close_bracket + 2 + close_paren;
                    let link_text = &escaped[open_bracket + 1..actual_close_bracket];
                    let link_url = &escaped[actual_close_bracket + 2..actual_close_paren];
                    if let Some(safe_url) = sanitize_markdown_link_url(link_url) {
                        let replacement = format!(
                            r#"<a href="{}" target="_blank" rel="noopener noreferrer">{}</a>"#,
                            safe_url, link_text
                        );
                        let next_pos = open_bracket + replacement.len();
                        escaped = format!(
                            "{}{}{}",
                            &escaped[..open_bracket],
                            replacement,
                            &escaped[actual_close_paren + 1..]
                        );
                        search_from = next_pos;
                        continue;
                    }
                    // strip disallowed link URLs and render plain link text instead
                    let next_pos = open_bracket + link_text.len();
                    escaped = format!(
                        "{}{}{}",
                        &escaped[..open_bracket],
                        link_text,
                        &escaped[actual_close_paren + 1..]
                    );
                    search_from = next_pos;
                    continue;
                }
            }
        }
        search_from = open_bracket + 1;
    }

    escaped
}

pub fn render_markdown_to_html(markdown: &str) -> String {
    let mut output = String::new();
    let mut in_code_block = false;
    let mut in_list = false;

    for raw_line in markdown.lines() {
        let line = raw_line.trim_end();

        if line.trim().starts_with("```") {
            if in_list {
                output.push_str("</ul>\n");
                in_list = false;
            }
            if in_code_block {
                output.push_str("</code></pre>\n");
                in_code_block = false;
            } else {
                output.push_str("<pre><code>");
                in_code_block = true;
            }
            continue;
        }

        if in_code_block {
            output.push_str(&escape_html(line));
            output.push('\n');
            continue;
        }

        let trimmed = line.trim();
        if trimmed.is_empty() {
            if in_list {
                output.push_str("</ul>\n");
                in_list = false;
            }
            continue;
        }

        if trimmed == "---" || trimmed == "***" || trimmed == "___" {
            if in_list {
                output.push_str("</ul>\n");
                in_list = false;
            }
            output.push_str("<hr />\n");
            continue;
        }

        if let Some(h) = trimmed.strip_prefix("#### ") {
            if in_list {
                output.push_str("</ul>\n");
                in_list = false;
            }
            output.push_str(&format!("<h4>{}</h4>\n", render_inline_markdown(h)));
            continue;
        }
        if let Some(h) = trimmed.strip_prefix("### ") {
            if in_list {
                output.push_str("</ul>\n");
                in_list = false;
            }
            output.push_str(&format!("<h3>{}</h3>\n", render_inline_markdown(h)));
            continue;
        }
        if let Some(h) = trimmed.strip_prefix("## ") {
            if in_list {
                output.push_str("</ul>\n");
                in_list = false;
            }
            output.push_str(&format!("<h2>{}</h2>\n", render_inline_markdown(h)));
            continue;
        }
        if let Some(h) = trimmed.strip_prefix("# ") {
            if in_list {
                output.push_str("</ul>\n");
                in_list = false;
            }
            output.push_str(&format!("<h1>{}</h1>\n", render_inline_markdown(h)));
            continue;
        }

        if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            if !in_list {
                output.push_str("<ul>\n");
                in_list = true;
            }
            output.push_str(&format!("  <li>{}</li>\n", render_inline_markdown(item)));
            continue;
        }

        if let Some(quote) = trimmed.strip_prefix("> ") {
            if in_list {
                output.push_str("</ul>\n");
                in_list = false;
            }
            output.push_str(&format!(
                "<blockquote><p>{}</p></blockquote>\n",
                render_inline_markdown(quote)
            ));
            continue;
        }

        if in_list {
            output.push_str("</ul>\n");
            in_list = false;
        }
        output.push_str(&format!("<p>{}</p>\n", render_inline_markdown(trimmed)));
    }

    if in_list {
        output.push_str("</ul>\n");
    }
    if in_code_block {
        output.push_str("</code></pre>\n");
    }

    output
}

struct StaticWindowSpec<'a> {
    label: &'a str,
    title: &'a str,
    static_path: &'a str,
    width: f64,
    height: f64,
    resizable: bool,
    maximizable: bool,
    fullscreen: bool,
}

fn open_static_window(
    app_handle: &tauri::AppHandle,
    server_port: &str,
    spec: StaticWindowSpec<'_>,
) -> Result<()> {
    let url_str = format!(
        "http://127.0.0.1:{}/static/{}",
        server_port, spec.static_path
    );
    let parsed_url = url::Url::parse(&url_str)
        .with_context(|| format!("Invalid {} window URL: {}", spec.label, url_str))?;

    if let Some(existing) = app_handle.get_webview_window(spec.label) {
        let _ = existing.navigate(parsed_url);
        let _ = existing.unminimize();
        let _ = existing.show();
        let _ = existing.set_focus();
        return Ok(());
    }

    let nav_origin_url = url_str.clone();
    let win = tauri::WebviewWindowBuilder::new(
        app_handle,
        spec.label,
        tauri::WebviewUrl::External(parsed_url),
    )
    .title(spec.title)
    .inner_size(spec.width, spec.height)
    .resizable(spec.resizable)
    .maximizable(spec.maximizable)
    .fullscreen(spec.fullscreen)
    .background_color(tauri::window::Color(18, 18, 18, 255))
    .on_navigation(move |url| {
        crate::navigation::handle_navigation_request(url.as_str(), &nav_origin_url)
    })
    .on_new_window(|url, _features| {
        crate::navigation::handle_new_window_request(url.as_str());
        tauri::webview::NewWindowResponse::Deny
    })
    .build()?;

    let _ = win.unminimize();
    let _ = win.show();
    let _ = win.set_focus();
    Ok(())
}

pub fn open_update_window(app_handle: &tauri::AppHandle, server_port: &str) -> Result<()> {
    let title = format!("{} - Update", APP_NAME);
    open_static_window(
        app_handle,
        server_port,
        StaticWindowSpec {
            label: "update",
            title: &title,
            static_path: "update.html",
            width: 460.0,
            height: 340.0,
            resizable: false,
            maximizable: false,
            fullscreen: false,
        },
    )
}

pub fn open_changelog_window(app_handle: &tauri::AppHandle, server_port: &str) -> Result<()> {
    let title = format!("{} - What's New", APP_NAME);
    open_static_window(
        app_handle,
        server_port,
        StaticWindowSpec {
            label: "changelog",
            title: &title,
            static_path: "changelog.html",
            width: 600.0,
            height: 700.0,
            resizable: true,
            maximizable: true,
            fullscreen: false,
        },
    )
}

pub fn hide_update_window(app_handle: &tauri::AppHandle) {
    if let Some(win) = app_handle.get_webview_window("update") {
        let _ = win.hide();
    }
}

pub fn close_update_window(app_handle: &tauri::AppHandle) {
    if let Some(win) = app_handle.get_webview_window("update") {
        let _ = win.close();
    }
}

pub fn close_changelog_window(app_handle: &tauri::AppHandle) {
    if let Some(win) = app_handle.get_webview_window("changelog") {
        let _ = win.close();
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", content = "payload")]
pub enum UpdateStatus {
    #[serde(rename = "idle")]
    Idle,
    #[serde(rename = "available")]
    Available {
        title: String,
        message: String,
        version: String,
    },
    #[serde(rename = "downloading")]
    Downloading {
        percent: f64,
        downloaded_bytes: u64,
        total_bytes: u64,
    },
    #[serde(rename = "ready")]
    Ready {
        title: String,
        message: String,
        version: String,
    },
    #[serde(rename = "error")]
    Error { message: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UpdateChoice {
    Download,
    Hide,
    Dismiss,
    Install,
    Later,
    CloseError,
    CloseChangelog,
}

#[derive(Debug, Clone)]
struct UpdateStateInner {
    status: UpdateStatus,
    update_info: Option<UpdateInfo>,
    active_changelog: Option<PendingChangelog>,
}

#[derive(Clone)]
pub struct UpdateService {
    current_version: String,
    github_owner: String,
    github_repo: String,
    pending_changelog_path: PathBuf,
    http_client: HyperClient<Full<Bytes>>,
    state: Arc<Mutex<UpdateStateInner>>,
    app_handle: Arc<Mutex<Option<tauri::AppHandle>>>,
    replicants: Option<Arc<ReplicantStore>>,
    active_update: Arc<tokio::sync::Mutex<Option<tauri_plugin_updater::Update>>>,
    downloaded_bytes: Arc<Mutex<Option<Vec<u8>>>>,
}

impl UpdateService {
    pub fn new(
        current_version: impl Into<String>,
        github_owner: impl Into<String>,
        github_repo: impl Into<String>,
        pending_changelog_path: PathBuf,
        replicants: Option<Arc<ReplicantStore>>,
    ) -> Self {
        Self {
            current_version: current_version.into(),
            github_owner: github_owner.into(),
            github_repo: github_repo.into(),
            pending_changelog_path,
            http_client: create_full_body_client(),
            state: Arc::new(Mutex::new(UpdateStateInner {
                status: UpdateStatus::Idle,
                update_info: None,
                active_changelog: None,
            })),
            app_handle: Arc::new(Mutex::new(None)),
            replicants,
            active_update: Arc::new(tokio::sync::Mutex::new(None)),
            downloaded_bytes: Arc::new(Mutex::new(None)),
        }
    }

    pub fn set_app_handle(&self, handle: tauri::AppHandle) {
        *self.app_handle.lock() = Some(handle);
    }

    pub fn get_app_handle(&self) -> Option<tauri::AppHandle> {
        self.app_handle.lock().clone()
    }

    pub fn set_changelog(&self, changelog: PendingChangelog) {
        let mut guard = self.state.lock();
        guard.active_changelog = Some(changelog);
    }

    pub fn get_changelog_response(&self) -> Value {
        let guard = self.state.lock();
        if let Some(ref ch) = guard.active_changelog {
            let html = render_markdown_to_html(&ch.notes);
            json!({
                "version": ch.version,
                "notes": ch.notes,
                "html": html
            })
        } else {
            json!({
                "version": self.current_version,
                "notes": "",
                "html": format!("<p>{} is up to date.</p>", APP_NAME)
            })
        }
    }

    pub fn set_available(&self, update: UpdateInfo) {
        let mut guard = self.state.lock();
        let message = format!("{} {} is available", APP_NAME, update.version);
        guard.status = UpdateStatus::Available {
            title: "Update Available".to_string(),
            message,
            version: update.version.clone(),
        };
        guard.update_info = Some(update);
        drop(guard);

        if let Some(ref handle) = self.get_app_handle() {
            let _ = handle.emit("update-state", self.get_state_payload());
        }
    }

    pub fn set_downloading(&self, percent: f64, downloaded_bytes: u64, total_bytes: u64) {
        let mut guard = self.state.lock();
        guard.status = UpdateStatus::Downloading {
            percent,
            downloaded_bytes,
            total_bytes,
        };
    }

    pub fn set_ready(&self, update: &UpdateInfo) {
        let mut guard = self.state.lock();
        guard.status = UpdateStatus::Ready {
            title: "Update Ready".to_string(),
            message: format!("{} {} downloaded", APP_NAME, update.version),
            version: update.version.clone(),
        };
        drop(guard);

        if let Some(ref handle) = self.get_app_handle() {
            let _ = handle.emit("update-state", self.get_state_payload());
            if let Some(win) = handle.get_webview_window("update") {
                let _ = win.unminimize();
                let _ = win.show();
                let _ = win.set_focus();
            }
        }
    }

    pub fn set_error(&self, details: &str) {
        let mut guard = self.state.lock();
        guard.status = UpdateStatus::Error {
            message: details.to_string(),
        };
        drop(guard);

        if let Some(ref handle) = self.get_app_handle() {
            let _ = handle.emit("update-state", self.get_state_payload());
        }
    }

    pub fn reset_idle(&self) {
        let mut guard = self.state.lock();
        guard.status = UpdateStatus::Idle;
        guard.update_info = None;
        drop(guard);

        if let Some(ref handle) = self.get_app_handle() {
            let _ = handle.emit("update-state", self.get_state_payload());
        }
    }

    pub fn get_state_payload(&self) -> Value {
        let guard = self.state.lock();
        match &guard.status {
            UpdateStatus::Idle => json!({
                "state": "idle",
                "payload": {
                    "current_version": self.current_version
                },
                "progress": 0.0
            }),
            UpdateStatus::Available {
                title,
                message,
                version,
            } => {
                let release_notes = guard
                    .update_info
                    .as_ref()
                    .map(|u| u.release_notes.as_str())
                    .unwrap_or("");
                let asset_size = guard
                    .update_info
                    .as_ref()
                    .map(|u| u.asset_size)
                    .unwrap_or(0);
                json!({
                    "state": "available",
                    "payload": {
                        "title": title,
                        "message": message,
                        "version": version,
                        "current_version": self.current_version,
                        "release_notes": release_notes,
                        "asset_size": asset_size
                    },
                    "progress": 0.0
                })
            }
            UpdateStatus::Downloading {
                percent,
                downloaded_bytes,
                total_bytes,
            } => {
                let version = guard
                    .update_info
                    .as_ref()
                    .map(|u| u.version.as_str())
                    .unwrap_or("");
                json!({
                    "state": "downloading",
                    "payload": {
                        "version": version,
                        "current_version": self.current_version,
                        "downloaded": downloaded_bytes,
                        "total": total_bytes
                    },
                    "progress": percent
                })
            }
            UpdateStatus::Ready {
                title,
                message,
                version,
            } => json!({
                "state": "ready",
                "payload": {
                    "title": title,
                    "message": message,
                    "version": version,
                    "current_version": self.current_version
                },
                "progress": 100.0
            }),
            UpdateStatus::Error { message } => json!({
                "state": "error",
                "payload": {
                    "message": message,
                    "current_version": self.current_version
                },
                "progress": 0.0
            }),
        }
    }

    pub fn handle_choice(&self, choice: UpdateChoice) -> Result<()> {
        match choice {
            UpdateChoice::Download => {
                let update = {
                    let mut guard = self.state.lock();
                    if matches!(
                        guard.status,
                        UpdateStatus::Downloading { .. } | UpdateStatus::Ready { .. }
                    ) {
                        return Ok(());
                    }
                    let Some(update) = guard.update_info.clone() else {
                        return Err(anyhow!("No active update available to download"));
                    };
                    guard.status = UpdateStatus::Downloading {
                        percent: 0.0,
                        downloaded_bytes: 0,
                        total_bytes: update.asset_size,
                    };
                    update
                };

                let svc = self.clone();
                tokio::spawn(async move {
                    if let Some(ref handle) = svc.get_app_handle() {
                        let _ = handle.emit("update-state", svc.get_state_payload());
                    }

                    let active_guard = svc.active_update.lock().await;
                    if let Some(ref active) = *active_guard {
                        let downloaded_acc = Arc::new(std::sync::atomic::AtomicU64::new(0));
                        let last_emit = Arc::new(Mutex::new(Option::<Instant>::None));
                        let svc_clone = svc.clone();
                        let dl_acc = downloaded_acc.clone();
                        let last_emit_clone = last_emit.clone();
                        let app_handle_opt = svc.get_app_handle();
                        const PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(100);

                        let download_res = active
                            .download(
                                move |chunk_len, total_opt| {
                                    let prev = dl_acc.fetch_add(
                                        chunk_len as u64,
                                        std::sync::atomic::Ordering::SeqCst,
                                    );
                                    let current = prev + chunk_len as u64;
                                    let total = total_opt.unwrap_or(0);
                                    let is_done = total > 0 && current >= total;
                                    let now = Instant::now();
                                    {
                                        let mut last = last_emit_clone.lock();
                                        let should_emit = is_done
                                            || last.is_none_or(|t| {
                                                now.duration_since(t) >= PROGRESS_EMIT_INTERVAL
                                            });
                                        if !should_emit {
                                            return;
                                        }
                                        *last = Some(now);
                                    }
                                    let pct = if total > 0 {
                                        (current as f64 / total as f64) * 100.0
                                    } else {
                                        50.0
                                    };
                                    svc_clone.set_downloading(pct, current, total);
                                    if let Some(ref handle) = app_handle_opt {
                                        let _ = handle.emit("update-progress", pct);
                                        let _ = handle
                                            .emit("update-state", svc_clone.get_state_payload());
                                    }
                                },
                                || {},
                            )
                            .await;

                        drop(active_guard);

                        match download_res {
                            Ok(bytes) => {
                                *svc.downloaded_bytes.lock() = Some(bytes);
                                let changelog = PendingChangelog {
                                    version: update.version.clone(),
                                    notes: update.release_notes.clone(),
                                };
                                let changelog_path = svc.pending_changelog_path.clone();
                                let write_res = tokio::task::spawn_blocking(move || {
                                    write_pending_changelog(&changelog_path, &changelog)
                                })
                                .await;
                                match write_res {
                                    Ok(Err(err)) => {
                                        warn!("Failed to persist pending changelog prior to update: {}", err);
                                    }
                                    Err(err) => {
                                        warn!("Pending changelog write task failed: {}", err);
                                    }
                                    Ok(Ok(())) => {}
                                }

                                svc.set_ready(&update);
                                if let Some(ref handle) = svc.get_app_handle() {
                                    let _ = handle.emit("update-progress", 100.0);
                                }
                                info!(
                                    "Update downloaded and ready for install: {}",
                                    update.version
                                );
                            }
                            Err(err) => {
                                warn!("Update download failed: {}", err);
                                svc.set_error(&err.to_string());
                            }
                        }
                        return;
                    }
                    drop(active_guard);

                    // fake progress bar when running without the native updater
                    let total = if update.asset_size > 0 {
                        update.asset_size
                    } else {
                        10_000_000
                    };
                    let steps = 8;
                    for step in 1..=steps {
                        tokio::time::sleep(Duration::from_millis(60)).await;
                        let pct = (step as f64 / steps as f64) * 100.0;
                        let downloaded = (total as f64 * (pct / 100.0)) as u64;
                        svc.set_downloading(pct, downloaded, total);
                        if let Some(ref handle) = svc.get_app_handle() {
                            let _ = handle.emit("update-progress", pct);
                            let _ = handle.emit("update-state", svc.get_state_payload());
                        }
                    }

                    let changelog = PendingChangelog {
                        version: update.version.clone(),
                        notes: update.release_notes.clone(),
                    };
                    let changelog_path = svc.pending_changelog_path.clone();
                    if let Ok(Err(err)) = tokio::task::spawn_blocking(move || {
                        write_pending_changelog(&changelog_path, &changelog)
                    })
                    .await
                    {
                        warn!(
                            "Failed to persist pending changelog prior to update: {}",
                            err
                        );
                    }

                    svc.set_ready(&update);
                    if let Some(ref handle) = svc.get_app_handle() {
                        let _ = handle.emit("update-progress", 100.0);
                    }
                    info!(
                        "Update downloaded and ready for install: {}",
                        update.version
                    );
                });
                Ok(())
            }
            UpdateChoice::Hide => {
                info!("Update window hidden while downloading");
                if let Some(ref handle) = self.get_app_handle() {
                    hide_update_window(handle);
                }
                Ok(())
            }
            UpdateChoice::Dismiss | UpdateChoice::Later | UpdateChoice::CloseError => {
                if matches!(choice, UpdateChoice::Dismiss) {
                    info!("Update prompt dismissed");
                } else if matches!(choice, UpdateChoice::Later) {
                    info!("Update installation postponed");
                }
                self.downloaded_bytes.lock().take();
                if let Ok(mut active) = self.active_update.try_lock() {
                    *active = None;
                }
                self.reset_idle();
                if let Some(ref handle) = self.get_app_handle() {
                    close_update_window(handle);
                }
                Ok(())
            }
            UpdateChoice::CloseChangelog => {
                if let Some(ref handle) = self.get_app_handle() {
                    close_changelog_window(handle);
                }
                Ok(())
            }
            UpdateChoice::Install => {
                info!("Installing update package; preparing restart");
                let svc = self.clone();
                tokio::spawn(async move {
                    if let Some(replicants) = svc.replicants.clone() {
                        let _ =
                            tokio::task::spawn_blocking(move || replicants.flush_all_sync()).await;
                    }

                    let active_opt = svc.active_update.lock().await.take();
                    let bytes_opt = svc.downloaded_bytes.lock().take();

                    if let (Some(active), Some(bytes)) = (active_opt, bytes_opt) {
                        let install_res =
                            tokio::task::spawn_blocking(move || active.install(bytes)).await;
                        match install_res {
                            Ok(Ok(())) => {}
                            Ok(Err(err)) => {
                                warn!("Failed to install update package: {}", err);
                                svc.set_error(&format!("Failed to install update: {}", err));
                                return;
                            }
                            Err(err) => {
                                warn!("Update install task panicked: {}", err);
                                svc.set_error(&format!("Failed to install update: {}", err));
                                return;
                            }
                        }
                    }

                    if let Some(ref handle) = svc.get_app_handle() {
                        handle.restart();
                    }
                });
                Ok(())
            }
        }
    }

    pub async fn check_updates(
        &self,
        app_handle: &tauri::AppHandle,
        endpoint_override: Option<&str>,
    ) -> Result<Option<UpdateInfo>> {
        use tauri_plugin_updater::UpdaterExt;

        let updater = if let Some(endpoint_str) = endpoint_override {
            let parsed_endpoint =
                url::Url::parse(endpoint_str).context("Invalid updater endpoint override URL")?;
            app_handle
                .updater_builder()
                .endpoints(vec![parsed_endpoint])?
                .build()?
        } else {
            app_handle.updater()?
        };

        match updater.check().await {
            Ok(Some(update)) => {
                let version = update.version.to_string();
                let notes = update.body.clone().unwrap_or_default();
                let title = format!("{} {}", APP_NAME, version);
                let info = UpdateInfo {
                    version: version.clone(),
                    title,
                    release_notes: notes,
                    asset_name: format!("{}-{}", APP_SLUG, version),
                    download_url: "".to_string(),
                    asset_size: 0,
                };
                *self.active_update.lock().await = Some(update);
                Ok(Some(info))
            }
            Ok(None) => {
                *self.active_update.lock().await = None;
                Ok(None)
            }
            Err(err) => {
                *self.active_update.lock().await = None;
                Err(anyhow!("Tauri updater check failed: {}", err))
            }
        }
    }

    pub async fn check_github_releases(&self) -> Result<Option<UpdateInfo>> {
        const GITHUB_REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
        const MAX_RELEASE_BODY_BYTES: usize = 2 * 1024 * 1024;

        let url = format!(
            "https://api.github.com/repos/{}/{}/releases/latest",
            self.github_owner, self.github_repo
        );

        let req = axum::http::Request::builder()
            .method("GET")
            .uri(&url)
            .header(header::USER_AGENT, UPDATER_USER_AGENT)
            .header(header::ACCEPT, "application/vnd.github.v3+json")
            .body(Full::default())
            .context("Failed to construct GitHub release request")?;

        let res = match tokio::time::timeout(GITHUB_REQUEST_TIMEOUT, self.http_client.request(req))
            .await
        {
            Ok(Ok(r)) => r,
            Ok(Err(e)) => {
                return Err(anyhow!("Failed to connect to GitHub releases: {}", e));
            }
            Err(_) => {
                return Err(anyhow!("Timed out connecting to GitHub releases"));
            }
        };

        if res.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !res.status().is_success() {
            return Err(anyhow!(
                "GitHub releases API returned HTTP {}",
                res.status()
            ));
        }

        let limited_body = Limited::new(res.into_body(), MAX_RELEASE_BODY_BYTES);
        let body_bytes = tokio::time::timeout(GITHUB_REQUEST_TIMEOUT, limited_body.collect())
            .await
            .map_err(|_| anyhow!("Timed out reading GitHub release response body"))?
            .map_err(|e| anyhow!("Failed to read GitHub release response body: {}", e))?
            .to_bytes();

        let release: GitHubRelease = serde_json::from_slice(&body_bytes)
            .context("Failed to deserialize GitHub release JSON")?;

        if !is_newer_version(&release.tag_name, &self.current_version) {
            return Ok(None);
        }

        let clean_version = release
            .tag_name
            .trim()
            .trim_start_matches(['v', 'V'])
            .to_string();
        let target_os = std::env::consts::OS;
        let matched_asset = find_platform_asset(&release.assets, target_os);

        let (asset_name, download_url, asset_size) = match matched_asset {
            Some(asset) => (
                asset.name.clone(),
                asset.browser_download_url.clone(),
                asset.size.unwrap_or(0),
            ),
            None => (
                format!("{}-{}.zip", APP_NAME, clean_version),
                format!(
                    "https://github.com/{}/{}/releases/tag/{}",
                    self.github_owner, self.github_repo, release.tag_name
                ),
                0,
            ),
        };

        let title = release
            .name
            .unwrap_or_else(|| format!("{} {}", APP_NAME, clean_version));
        let notes = release.body.unwrap_or_default();

        let update_info = UpdateInfo {
            version: clean_version,
            title,
            release_notes: notes,
            asset_name,
            download_url,
            asset_size,
        };

        Ok(Some(update_info))
    }

    pub fn schedule_update_check(&self, app_config: &AppRuntimeConfig) {
        if !app_config.updates_enabled {
            info!("Update checks disabled or unconfigured");
            return;
        }

        let svc = self.clone();
        let delay_ms = app_config.update_check_delay_ms.max(0) as u64;
        let endpoint_override = app_config.updater_endpoint_override.clone();
        let server_port = app_config.server_port.clone();

        let task = async move {
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
            info!("Checking for updates");

            let app_handle_opt = svc.get_app_handle();
            let check_result = if let Some(ref handle) = app_handle_opt {
                svc.check_updates(handle, endpoint_override.as_deref())
                    .await
            } else {
                svc.check_github_releases().await
            };

            match check_result {
                Ok(Some(update)) => {
                    info!("Update available: {}", update.version);
                    svc.set_available(update);
                    if let Some(ref handle) = app_handle_opt {
                        if let Err(err) = open_update_window(handle, &server_port) {
                            warn!("Failed to open update window: {}", err);
                        }
                    }
                }
                Ok(None) => {
                    info!("Running latest version ({})", svc.current_version);
                }
                Err(err) => {
                    warn!("Update check failed: {}", err);
                }
            }
        };

        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(task);
        } else {
            tauri::async_runtime::spawn(task);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn semver_parsing_and_comparison() {
        assert_eq!(parse_semver("0.7.1"), Some((0, 7, 1)));
        assert_eq!(parse_semver("v0.7.2"), Some((0, 7, 2)));
        assert_eq!(parse_semver("V1.0.0-rc1"), Some((1, 0, 0)));
        assert_eq!(parse_semver("2.10.3+build123"), Some((2, 10, 3)));
        assert_eq!(parse_semver("invalid"), None);
        assert_eq!(parse_semver("1.2"), None);

        assert!(is_newer_version("0.7.2", "0.7.1"));
        assert!(is_newer_version("v0.8.0", "0.7.9"));
        assert!(is_newer_version("1.0.0", "0.9.9"));
        assert!(!is_newer_version("0.7.1", "0.7.1"));
        assert!(!is_newer_version("0.7.0", "0.7.1"));
        assert!(!is_newer_version("invalid", "0.7.1"));
    }

    #[test]
    fn find_platform_asset_matches_target_os() {
        let assets = vec![
            GitHubAsset {
                name: "Scoreko-setup-0.7.2.exe".to_string(),
                browser_download_url: "https://example.com/setup.exe".to_string(),
                size: Some(1024),
            },
            GitHubAsset {
                name: "Scoreko-0.7.2.AppImage".to_string(),
                browser_download_url: "https://example.com/appimage".to_string(),
                size: Some(2048),
            },
        ];

        let win_asset = find_platform_asset(&assets, "windows");
        assert_eq!(
            win_asset.map(|a| a.name.as_str()),
            Some("Scoreko-setup-0.7.2.exe")
        );

        let linux_asset = find_platform_asset(&assets, "linux");
        assert_eq!(
            linux_asset.map(|a| a.name.as_str()),
            Some("Scoreko-0.7.2.AppImage")
        );

        let rpm_only_assets = vec![GitHubAsset {
            name: "scoreko-0.7.2-1.x86_64.rpm".to_string(),
            browser_download_url: "https://example.com/rpm".to_string(),
            size: Some(3072),
        }];
        let rpm_asset = find_platform_asset(&rpm_only_assets, "linux");
        assert_eq!(
            rpm_asset.map(|a| a.name.as_str()),
            Some("scoreko-0.7.2-1.x86_64.rpm")
        );
    }

    #[test]
    fn pending_changelog_roundtrip_and_version_filtering() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_file = std::env::temp_dir().join(format!("scoreko-changelog-test-{}.json", nanos));

        let changelog = PendingChangelog {
            version: "0.7.2".to_string(),
            notes: "### Added\n- Feature X\n- Feature Y".to_string(),
        };

        write_pending_changelog(&temp_file, &changelog).unwrap();
        assert!(temp_file.is_file());

        let read_same = read_pending_changelog(&temp_file, "0.7.2");
        assert_eq!(read_same, Some(changelog.clone()));

        let read_diff = read_pending_changelog(&temp_file, "0.7.1");
        assert_eq!(read_diff, None);

        let consumed = take_pending_changelog(&temp_file, "0.7.2");
        assert_eq!(consumed, Some(changelog));
        assert!(!temp_file.is_file());
    }

    #[test]
    fn render_markdown_to_html_converts_common_elements() {
        let md = r#"# What's New in 0.7.2

Scoreko is faster and more reliable!

## Changes
- Added **AES-256-GCM** encryption
- Fixed *bracket* rendering
- Updated `token-store`

[Visit Website](https://scoreko.com)

```bash
cargo run
```"#;

        let html = render_markdown_to_html(md);
        assert!(html.contains("<h1>What&#39;s New in 0.7.2</h1>"));
        assert!(html.contains("<h2>Changes</h2>"));
        assert!(html.contains("<ul>"));
        assert!(html.contains("<li>Added <strong>AES-256-GCM</strong> encryption</li>"));
        assert!(html.contains("<li>Fixed <em>bracket</em> rendering</li>"));
        assert!(html.contains("<li>Updated <code>token-store</code></li>"));
        assert!(html.contains(
            r#"<a href="https://scoreko.com/" target="_blank" rel="noopener noreferrer">Visit Website</a>"#
        ));
        assert!(html.contains("<pre><code>cargo run\n</code></pre>"));
    }

    #[test]
    fn markdown_renderer_blocks_xss_and_keeps_links_after_brackets() {
        let md = r#"[v0.8.0] Check [docs](https://scoreko.com/docs) and [xss](javascript:alert(1)) and [quote](https://a.com" onclick="alert(1))"#;
        let html = render_markdown_to_html(md);

        assert!(html.contains(
            r#"<a href="https://scoreko.com/docs" target="_blank" rel="noopener noreferrer">docs</a>"#
        ));
        assert!(!html.contains("javascript:"));
        assert!(!html.contains(r#"onclick="alert"#));
    }

    #[tokio::test]
    async fn update_service_lifecycle_and_choice_handling() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_file = std::env::temp_dir().join(format!("scoreko-svc-test-{}.json", nanos));

        let svc = UpdateService::new("0.7.1", "Pandipipas", "scoreko", temp_file.clone(), None);

        let initial_payload = svc.get_state_payload();
        assert_eq!(initial_payload["state"], "idle");

        let update_info = UpdateInfo {
            version: "0.7.2".to_string(),
            title: "Scoreko 0.7.2".to_string(),
            release_notes: "## Notes\n- Polished UI".to_string(),
            asset_name: "Scoreko-setup.exe".to_string(),
            download_url: "https://example.com/setup.exe".to_string(),
            asset_size: 5000,
        };

        svc.set_available(update_info.clone());
        let avail_payload = svc.get_state_payload();
        assert_eq!(avail_payload["state"], "available");
        assert_eq!(avail_payload["payload"]["title"], "Update Available");

        svc.handle_choice(UpdateChoice::Download).unwrap();

        for _ in 0..30 {
            tokio::time::sleep(Duration::from_millis(50)).await;
            if svc.get_state_payload()["state"] == "ready" {
                break;
            }
        }

        let ready_payload = svc.get_state_payload();
        assert_eq!(ready_payload["state"], "ready");
        assert_eq!(ready_payload["progress"], 100.0);

        assert!(temp_file.is_file());
        let saved_changelog = read_pending_changelog(&temp_file, "0.7.2").unwrap();
        assert_eq!(saved_changelog.version, "0.7.2");
        assert_eq!(saved_changelog.notes, update_info.release_notes);

        let _ = remove_pending_changelog(&temp_file);
    }

    #[tokio::test]
    async fn hide_keeps_download_active_and_later_frees_downloaded_bytes() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_file = std::env::temp_dir().join(format!("scoreko-hide-later-{}.json", nanos));

        let svc = UpdateService::new("0.7.1", "Pandipipas", "scoreko", temp_file.clone(), None);
        let update_info = UpdateInfo {
            version: "0.7.2".to_string(),
            title: "Scoreko 0.7.2".to_string(),
            release_notes: "## Notes\n- Test".to_string(),
            asset_name: "Scoreko-setup.exe".to_string(),
            download_url: "https://example.com/setup.exe".to_string(),
            asset_size: 4096,
        };

        svc.set_available(update_info);
        svc.handle_choice(UpdateChoice::Download).unwrap();
        svc.handle_choice(UpdateChoice::Hide).unwrap();
        assert_eq!(svc.get_state_payload()["state"], "downloading");

        for _ in 0..30 {
            tokio::time::sleep(Duration::from_millis(50)).await;
            if svc.get_state_payload()["state"] == "ready" {
                break;
            }
        }
        assert_eq!(svc.get_state_payload()["state"], "ready");

        *svc.downloaded_bytes.lock() = Some(vec![0u8; 1024]);
        svc.handle_choice(UpdateChoice::Later).unwrap();
        assert_eq!(svc.get_state_payload()["state"], "idle");
        assert!(svc.downloaded_bytes.lock().is_none());

        let _ = remove_pending_changelog(&temp_file);
    }

    #[tokio::test]
    async fn install_flushes_pending_replicants_to_disk() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("scoreko-install-flush-{}", nanos));
        let store = Arc::new(
            ReplicantStore::new(temp_dir.clone(), &crate::config::BundleConfig::default()).unwrap(),
        );
        let svc = UpdateService::new(
            "0.7.1",
            "Pandipipas",
            "scoreko",
            temp_dir.join("pending-changelog.json"),
            Some(store.clone()),
        );

        store
            .mutate("scoreboard", |sb| {
                if let Some(obj) = sb.as_object_mut() {
                    obj.insert("leftScore".to_string(), json!(7));
                }
            })
            .unwrap();

        svc.handle_choice(UpdateChoice::Install).unwrap();

        let sb_path = temp_dir.join("scoreboard.json");
        let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
        loop {
            if let Ok(raw) = fs::read_to_string(&sb_path) {
                if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                    if val.get("leftScore") == Some(&json!(7)) {
                        break;
                    }
                }
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "Timed out waiting for scoreboard flush on update install"
            );
            tokio::time::sleep(Duration::from_millis(15)).await;
        }

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
