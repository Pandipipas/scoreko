use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::Path;
use std::time::Duration;

use axum::http::{header, Method, Request, StatusCode, Uri};
use http_body_util::{BodyExt, Empty, Limited};
use parking_lot::Mutex;
use tokio::sync::watch;
use tracing::warn;
use url::Url;

use crate::packs::{sha256_hex, PackDownloadState};
use crate::replicants::ReplicantStore;
use crate::util::http_client::{create_empty_body_client, HyperClient};

#[derive(Debug, Clone)]
pub enum DownloadError {
    Aborted,
    Http { status: u16, message: String },
    Network(String),
    Validation(String),
    Io(String),
}

impl DownloadError {
    pub fn is_aborted(&self) -> bool {
        matches!(self, DownloadError::Aborted)
    }

    pub fn status(&self) -> Option<u16> {
        match self {
            DownloadError::Http { status, .. } => Some(*status),
            _ => None,
        }
    }
}

impl fmt::Display for DownloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DownloadError::Aborted => write!(f, "Aborted"),
            DownloadError::Http { message, .. } => write!(f, "{}", message),
            DownloadError::Network(msg) => write!(f, "{}", msg),
            DownloadError::Validation(msg) => write!(f, "{}", msg),
            DownloadError::Io(msg) => write!(f, "{}", msg),
        }
    }
}

impl std::error::Error for DownloadError {}

#[derive(Clone)]
pub struct DownloadAbortController {
    tx: watch::Sender<bool>,
}

#[derive(Clone)]
pub struct DownloadAbortSignal {
    rx: watch::Receiver<bool>,
}

impl DownloadAbortController {
    pub fn new() -> (Self, DownloadAbortSignal) {
        let (tx, rx) = watch::channel(false);
        (Self { tx }, DownloadAbortSignal { rx })
    }

    pub fn abort(&self) {
        let _ = self.tx.send(true);
    }
}

impl DownloadAbortSignal {
    pub fn is_aborted(&self) -> bool {
        *self.rx.borrow()
    }

    pub async fn wait_aborted(&self) {
        let mut rx = self.rx.clone();
        if *rx.borrow() {
            return;
        }
        while rx.changed().await.is_ok() {
            if *rx.borrow() {
                return;
            }
        }
    }
}

#[derive(Default)]
struct ActiveDownloadsState {
    next_id: u64,
    controllers: HashMap<String, (u64, DownloadAbortController)>,
}

#[derive(Default)]
pub struct ActiveDownloads {
    state: Mutex<ActiveDownloadsState>,
}

impl ActiveDownloads {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn try_start(&self, pack_id: &str) -> Option<(u64, DownloadAbortSignal)> {
        let mut guard = self.state.lock();
        if guard.controllers.contains_key(pack_id) {
            return None;
        }
        guard.next_id += 1;
        let download_id = guard.next_id;
        let (controller, signal) = DownloadAbortController::new();
        guard
            .controllers
            .insert(pack_id.to_string(), (download_id, controller));
        Some((download_id, signal))
    }

    pub fn is_active(&self, pack_id: &str) -> bool {
        self.state.lock().controllers.contains_key(pack_id)
    }

    pub fn is_current(&self, pack_id: &str, download_id: u64) -> bool {
        self.state
            .lock()
            .controllers
            .get(pack_id)
            .map(|(id, _)| *id == download_id)
            .unwrap_or(false)
    }

    pub fn remove(&self, pack_id: &str, download_id: u64) -> bool {
        let mut guard = self.state.lock();
        let matches = guard
            .controllers
            .get(pack_id)
            .map(|(id, _)| *id == download_id)
            .unwrap_or(false);
        if matches {
            guard.controllers.remove(pack_id);
            true
        } else {
            false
        }
    }

    pub fn abort(&self, pack_id: &str) -> bool {
        if let Some((_, controller)) = self.state.lock().controllers.remove(pack_id) {
            controller.abort();
            true
        } else {
            false
        }
    }
}

#[derive(Default, Clone)]
pub struct DownloadStatePatch {
    pub status: Option<String>,
    pub progress: Option<u8>,
    pub error: Option<Option<String>>,
}

pub fn set_download_state(replicants: &ReplicantStore, pack_id: &str, patch: DownloadStatePatch) {
    let _ = replicants.mutate("downloadStates", |val| {
        let mut states = serde_json::from_value::<BTreeMap<String, PackDownloadState>>(val.clone())
            .unwrap_or_default();

        let mut current = states.remove(pack_id).unwrap_or_default();
        if let Some(status) = patch.status {
            current.status = status;
        }
        if let Some(progress) = patch.progress {
            current.progress = progress;
        }
        if let Some(error_opt) = patch.error {
            current.error = error_opt;
        }

        states.insert(pack_id.to_string(), current);
        if let Ok(next) = serde_json::to_value(&states) {
            *val = next;
        }
    });
}

const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const DEFAULT_BODY_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone)]
pub struct PackHttpClient {
    inner: HyperClient<Empty<axum::body::Bytes>>,
}

impl Default for PackHttpClient {
    fn default() -> Self {
        Self::new()
    }
}

impl PackHttpClient {
    pub fn new() -> Self {
        Self {
            inner: create_empty_body_client(),
        }
    }

    pub async fn get_raw(
        &self,
        url_str: &str,
        signal: Option<&DownloadAbortSignal>,
    ) -> Result<(StatusCode, Vec<u8>), DownloadError> {
        let mut current_url = url_str.to_string();

        for _redirect_count in 0..=5 {
            if let Some(sig) = signal {
                if sig.is_aborted() {
                    return Err(DownloadError::Aborted);
                }
            }

            let uri: Uri = current_url.parse().map_err(|e| {
                DownloadError::Network(format!("Invalid URI '{}': {}", current_url, e))
            })?;

            let req = Request::builder()
                .method(Method::GET)
                .uri(uri)
                .header(header::USER_AGENT, crate::brand::USER_AGENT)
                .body(Empty::new())
                .map_err(|e| DownloadError::Network(e.to_string()))?;

            let response = if let Some(sig) = signal {
                tokio::select! {
                    biased;
                    _ = sig.wait_aborted() => return Err(DownloadError::Aborted),
                    res = tokio::time::timeout(DEFAULT_REQUEST_TIMEOUT, self.inner.request(req)) => {
                        res.map_err(|_| DownloadError::Network(format!("Request timeout fetching '{}'", current_url)))?
                            .map_err(|e| DownloadError::Network(e.to_string()))?
                    }
                }
            } else {
                tokio::time::timeout(DEFAULT_REQUEST_TIMEOUT, self.inner.request(req))
                    .await
                    .map_err(|_| {
                        DownloadError::Network(format!(
                            "Request timeout fetching '{}'",
                            current_url
                        ))
                    })?
                    .map_err(|e| DownloadError::Network(e.to_string()))?
            };

            let status = response.status();
            if status.is_redirection() {
                if let Some(loc) = response
                    .headers()
                    .get(header::LOCATION)
                    .and_then(|v| v.to_str().ok())
                {
                    let next_url = match Url::parse(&current_url).and_then(|base| base.join(loc)) {
                        Ok(joined) => joined.to_string(),
                        Err(_) => {
                            return Err(DownloadError::Validation(
                                "Invalid redirect Location URL".to_string(),
                            ));
                        }
                    };
                    if !crate::util::url::validate_packs_url(&next_url) {
                        return Err(DownloadError::Validation(
                            "Redirect target blocked by packs URL policy".to_string(),
                        ));
                    }
                    current_url = next_url;
                    continue;
                }
            }

            const MAX_PACK_ASSET_BYTES: usize = 25 * 1024 * 1024;
            let limited_body = Limited::new(response.into_body(), MAX_PACK_ASSET_BYTES);

            let collected = if let Some(sig) = signal {
                tokio::select! {
                    biased;
                    _ = sig.wait_aborted() => return Err(DownloadError::Aborted),
                    body_res = tokio::time::timeout(DEFAULT_BODY_TIMEOUT, limited_body.collect()) => {
                        body_res.map_err(|_| DownloadError::Network(format!("Body read timeout fetching '{}'", current_url)))?
                            .map_err(|e| DownloadError::Network(e.to_string()))?
                    }
                }
            } else {
                tokio::time::timeout(DEFAULT_BODY_TIMEOUT, limited_body.collect())
                    .await
                    .map_err(|_| {
                        DownloadError::Network(format!(
                            "Body read timeout fetching '{}'",
                            current_url
                        ))
                    })?
                    .map_err(|e| DownloadError::Network(e.to_string()))?
            };

            return Ok((status, collected.to_bytes().to_vec()));
        }

        Err(DownloadError::Network(format!(
            "Too many redirects while fetching {}",
            url_str
        )))
    }
}

// retries with backoff, except on 404 or cancel
pub async fn fetch_buffer(
    client: &PackHttpClient,
    url: &str,
    signal: Option<&DownloadAbortSignal>,
    retries: usize,
    initial_delay_ms: u64,
) -> Result<Vec<u8>, DownloadError> {
    let mut remaining_retries = retries.max(1);
    let mut current_delay_ms = initial_delay_ms as f64;

    loop {
        if let Some(sig) = signal {
            if sig.is_aborted() {
                return Err(DownloadError::Aborted);
            }
        }

        let attempt_res = match client.get_raw(url, signal).await {
            Ok((status, bytes)) if status.is_success() => Ok(bytes),
            Ok((status, _)) => Err(DownloadError::Http {
                status: status.as_u16(),
                message: format!("HTTP {} for {}", status.as_u16(), url),
            }),
            Err(err) => Err(err),
        };

        match attempt_res {
            Ok(bytes) => return Ok(bytes),
            Err(err) => {
                if err.is_aborted() {
                    return Err(DownloadError::Aborted);
                }
                if let Some(sig) = signal {
                    if sig.is_aborted() {
                        return Err(DownloadError::Aborted);
                    }
                }
                if err.status() == Some(404) || remaining_retries <= 1 {
                    return Err(err);
                }

                let sleep_ms = current_delay_ms.round() as u64;
                // small fixed padding instead of pulling in an RNG crate
                let jitter = current_delay_ms * 0.15;
                let next_delay_ms = current_delay_ms * 2.0 + jitter;

                warn!(
                    "Download failed for {}; retrying in {}ms ({} retries remaining): {}",
                    url,
                    sleep_ms,
                    remaining_retries - 1,
                    err
                );

                if sleep_ms > 0 {
                    if let Some(sig) = signal {
                        tokio::select! {
                            biased;
                            _ = sig.wait_aborted() => return Err(DownloadError::Aborted),
                            _ = tokio::time::sleep(Duration::from_millis(sleep_ms)) => {}
                        }
                    } else {
                        tokio::time::sleep(Duration::from_millis(sleep_ms)).await;
                    }
                }

                remaining_retries -= 1;
                current_delay_ms = next_delay_ms;
            }
        }
    }
}

// tries each image extension until one passes size + sha256 checks
#[allow(clippy::too_many_arguments)]
pub async fn try_save_image<F>(
    client: &PackHttpClient,
    dest_dir: &Path,
    filename: &str,
    extensions: &[&str],
    build_url: F,
    signal: Option<&DownloadAbortSignal>,
    expected_size: Option<u64>,
    expected_sha256: Option<&str>,
    expected_thumb_sha256: Option<&str>,
    retry_delay_ms: u64,
) -> Result<bool, DownloadError>
where
    F: Fn(&str, &str) -> String,
{
    let mut last_validation_err: Option<DownloadError> = None;

    for &ext in extensions {
        if let Some(sig) = signal {
            if sig.is_aborted() {
                return Err(DownloadError::Aborted);
            }
        }

        let main_url = build_url(ext, "");
        let thumb_url = build_url(ext, "-thumb");
        let (main_res, thumb_res) = tokio::join!(
            fetch_buffer(client, &main_url, signal, 3, retry_delay_ms),
            fetch_buffer(client, &thumb_url, signal, 2, retry_delay_ms),
        );

        let buffer = match main_res {
            Ok(buf) => buf,
            Err(DownloadError::Aborted) => return Err(DownloadError::Aborted),
            Err(DownloadError::Http { status: 404, .. }) => continue,
            Err(err) => return Err(err),
        };

        let thumb_buffer = match thumb_res {
            Ok(buf) => Some(buf),
            Err(DownloadError::Aborted) => return Err(DownloadError::Aborted),
            Err(DownloadError::Http { status: 404, .. }) => None,
            Err(err) => return Err(err),
        };

        let total_size =
            buffer.len() as u64 + thumb_buffer.as_ref().map(|b| b.len() as u64).unwrap_or(0);

        if let Some(exp_size) = expected_size {
            if exp_size > 0 && total_size != exp_size {
                last_validation_err = Some(DownloadError::Validation(format!(
                    "Size mismatch for '{}': expected {} bytes, got {}",
                    filename, exp_size, total_size
                )));
                continue;
            }
        }

        if let Some(exp_sha) = expected_sha256 {
            if !exp_sha.is_empty() {
                let hash = sha256_hex(&buffer);
                if !hash.eq_ignore_ascii_case(exp_sha) {
                    last_validation_err = Some(DownloadError::Validation(format!(
                        "SHA-256 mismatch for '{}'",
                        filename
                    )));
                    continue;
                }
            }
        }

        if let Some(exp_thumb_sha) = expected_thumb_sha256 {
            if !exp_thumb_sha.is_empty() {
                let Some(ref tb) = thumb_buffer else {
                    last_validation_err = Some(DownloadError::Validation(format!(
                        "Missing thumbnail for '{}'",
                        filename
                    )));
                    continue;
                };
                let thumb_hash = sha256_hex(tb);
                if !thumb_hash.eq_ignore_ascii_case(exp_thumb_sha) {
                    last_validation_err = Some(DownloadError::Validation(format!(
                        "Thumbnail SHA-256 mismatch for '{}'",
                        filename
                    )));
                    continue;
                }
            }
        }

        let main_path = dest_dir.join(format!("{}.webp", filename));
        tokio::fs::write(&main_path, &buffer)
            .await
            .map_err(|e| DownloadError::Io(e.to_string()))?;

        if let Some(ref tb) = thumb_buffer {
            let thumb_path = dest_dir.join(format!("{}-thumb.webp", filename));
            tokio::fs::write(&thumb_path, tb)
                .await
                .map_err(|e| DownloadError::Io(e.to_string()))?;
        }

        return Ok(true);
    }

    if let Some(err) = last_validation_err {
        return Err(err);
    }

    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_downloads_try_start_prevents_concurrent_same_pack() {
        let active = ActiveDownloads::new();
        let (id1, sig1) = active.try_start("sf6").unwrap();
        assert!(active.is_active("sf6"));
        assert!(active.is_current("sf6", id1));
        assert!(active.try_start("sf6").is_none());
        assert!(active.try_start("tekken8").is_some());

        assert!(active.abort("sf6"));
        assert!(sig1.is_aborted());
        assert!(!active.is_active("sf6"));
        assert!(!active.is_current("sf6", id1));

        let (id2, _sig2) = active.try_start("sf6").unwrap();
        assert_ne!(id1, id2);
        // stale remove from the aborted attempt must not evict the new download
        assert!(!active.remove("sf6", id1));
        assert!(active.is_current("sf6", id2));

        assert!(active.remove("sf6", id2));
        assert!(!active.is_active("sf6"));
        assert!(active.try_start("sf6").is_some());
    }

    #[tokio::test]
    async fn try_save_image_fails_on_server_error_and_integrity_mismatch() {
        use axum::{http::StatusCode, routing::get, Router};
        use std::time::{SystemTime, UNIX_EPOCH};
        use tokio::net::TcpListener;

        let mock_router = Router::new()
            .route(
                "/500.webp",
                get(|| async { StatusCode::INTERNAL_SERVER_ERROR }),
            )
            .route("/500-thumb.webp", get(|| async { StatusCode::NOT_FOUND }))
            .route(
                "/ok.webp",
                get(|| async { (StatusCode::OK, b"real-image".as_slice()) }),
            )
            .route(
                "/ok-thumb.webp",
                get(|| async { (StatusCode::OK, b"real-thumb".as_slice()) }),
            )
            .route(
                "/thumb500.webp",
                get(|| async { (StatusCode::OK, b"real-image".as_slice()) }),
            )
            .route(
                "/thumb500-thumb.webp",
                get(|| async { StatusCode::INTERNAL_SERVER_ERROR }),
            );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_handle = tokio::spawn(async move {
            let _ = axum::serve(listener, mock_router).await;
        });

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dest = std::env::temp_dir().join(format!(
            "scoreko-downloader-test-{}-{}",
            std::process::id(),
            nanos
        ));
        std::fs::create_dir_all(&dest).unwrap();

        let client = PackHttpClient::new();

        let err = try_save_image(
            &client,
            &dest,
            "ryu",
            &["webp"],
            |ext, suffix| format!("http://{}/500{}.{}", addr, suffix, ext),
            None,
            None,
            None,
            None,
            0,
        )
        .await
        .unwrap_err();
        assert_eq!(err.status(), Some(500));

        let err = try_save_image(
            &client,
            &dest,
            "ryu",
            &["webp"],
            |ext, suffix| format!("http://{}/thumb500{}.{}", addr, suffix, ext),
            None,
            None,
            None,
            None,
            0,
        )
        .await
        .unwrap_err();
        assert_eq!(err.status(), Some(500));

        let err = try_save_image(
            &client,
            &dest,
            "ryu",
            &["webp"],
            |ext, suffix| format!("http://{}/ok{}.{}", addr, suffix, ext),
            None,
            Some(999),
            None,
            None,
            0,
        )
        .await
        .unwrap_err();
        assert!(matches!(err, DownloadError::Validation(_)));

        let err = try_save_image(
            &client,
            &dest,
            "ryu",
            &["webp"],
            |ext, suffix| format!("http://{}/ok{}.{}", addr, suffix, ext),
            None,
            None,
            Some("deadbeef"),
            None,
            0,
        )
        .await
        .unwrap_err();
        assert!(matches!(err, DownloadError::Validation(_)));

        let err = try_save_image(
            &client,
            &dest,
            "ryu",
            &["webp"],
            |ext, suffix| format!("http://{}/ok{}.{}", addr, suffix, ext),
            None,
            None,
            Some(&sha256_hex(b"real-image")),
            Some("deadbeef"),
            0,
        )
        .await
        .unwrap_err();
        assert!(matches!(err, DownloadError::Validation(_)));

        let _ = std::fs::remove_dir_all(&dest);
        server_handle.abort();
    }

    #[tokio::test]
    async fn blocks_redirect_to_private_or_insecure_target() {
        use axum::{http::header, routing::get, Router};
        use tokio::net::TcpListener;

        let mock_router = Router::new().route(
            "/redirect",
            get(|| async {
                (
                    axum::http::StatusCode::FOUND,
                    [(header::LOCATION, "http://169.254.169.254/latest/meta-data/")],
                )
            }),
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_handle = tokio::spawn(async move {
            let _ = axum::serve(listener, mock_router).await;
        });

        let client = PackHttpClient::new();
        let err = client
            .get_raw(&format!("http://{}/redirect", addr), None)
            .await
            .unwrap_err();
        assert!(
            matches!(err, DownloadError::Validation(_)),
            "Expected Validation error on unsafe redirect, got: {:?}",
            err
        );

        server_handle.abort();
    }
}
