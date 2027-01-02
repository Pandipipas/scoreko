use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use futures_util::{stream, StreamExt, TryStreamExt};
use parking_lot::Mutex;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use tracing::{error, info, warn};

use crate::brand::{DEFAULT_PACKS_REPO_BASE_URL, FALLBACK_PACKS_REPO_BASE_URL};

use crate::packs::downloader::{
    fetch_buffer, set_download_state, try_save_image, ActiveDownloads, DownloadAbortSignal,
    DownloadError, DownloadStatePatch, PackHttpClient,
};
use crate::packs::integrity::{dir_size_bytes, inspect_pack, verify_pack};
use crate::packs::registry::check_for_updates;
use crate::packs::validation::{
    validate_character_slug, validate_manifest, validate_pack_id_in_dir,
};
use crate::packs::{
    get_assist_image_repo_url, get_character_image_repo_url, get_pack_header_url,
    get_pack_hero_url, get_pack_ingame_url, get_pack_logo_url, get_registry_url, raw_url,
    sha256_hex, AvailableUpdateInfo, PackCharacter, PackDownloadState, PackIntegrityReport,
    PackManifest, PacksConfig, PacksStorageInfo,
};
use crate::replicants::ReplicantStore;

const CHARACTER_DOWNLOAD_CONCURRENCY: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackDownloadMode {
    Install,
    Update,
    Repair,
}

impl PackDownloadMode {
    fn label(self) -> &'static str {
        match self {
            PackDownloadMode::Install => "Download",
            PackDownloadMode::Update => "Update",
            PackDownloadMode::Repair => "Repair",
        }
    }

    fn verb(self) -> &'static str {
        match self {
            PackDownloadMode::Install => "downloading",
            PackDownloadMode::Update => "updating",
            PackDownloadMode::Repair => "repairing",
        }
    }
}

pub struct PacksService {
    pub replicants: Arc<ReplicantStore>,
    pub packs_dir: PathBuf,
    pub http_client: PackHttpClient,
    pub active_downloads: Arc<ActiveDownloads>,
    pub retry_delay_ms: u64,
    // Tracks (original_primary, active_fallback) only while this service has switched packsConfig to fallback.
    fallback_override: Arc<Mutex<Option<(PacksConfig, PacksConfig)>>>,
    fallback_base_url: Option<String>,
}

impl PacksService {
    pub fn new(replicants: Arc<ReplicantStore>, packs_dir: PathBuf) -> Self {
        Self {
            replicants,
            packs_dir,
            http_client: PackHttpClient::new(),
            active_downloads: Arc::new(ActiveDownloads::new()),
            retry_delay_ms: 1000,
            fallback_override: Arc::new(Mutex::new(None)),
            fallback_base_url: None,
        }
    }

    pub fn with_retry_delay_ms(mut self, retry_delay_ms: u64) -> Self {
        self.retry_delay_ms = retry_delay_ms;
        self
    }

    #[cfg(test)]
    pub fn with_fallback_base_url(mut self, fallback_base_url: Option<String>) -> Self {
        self.fallback_base_url = fallback_base_url;
        self
    }

    pub fn packs_config(&self) -> PacksConfig {
        self.replicants
            .get_typed::<PacksConfig>("packsConfig")
            .unwrap_or_default()
    }

    fn primary_packs_config(&self) -> PacksConfig {
        let current = self.packs_config();
        let mut guard = self.fallback_override.lock();
        if let Some((ref original_primary, ref active_fallback)) = *guard {
            if current == *active_fallback {
                return original_primary.clone();
            }
            // External update to packsConfig supersedes any previous fallback switch.
            *guard = None;
        }
        current
    }

    pub fn fallback_config(&self, primary: &PacksConfig) -> Option<PacksConfig> {
        let fallback_base = match &self.fallback_base_url {
            Some(custom) => custom.as_str(),
            None => {
                let primary_norm = primary.base_url.trim_end_matches('/');
                let default_norm = DEFAULT_PACKS_REPO_BASE_URL.trim_end_matches('/');
                if primary_norm.eq_ignore_ascii_case(default_norm) {
                    FALLBACK_PACKS_REPO_BASE_URL
                } else {
                    return None;
                }
            }
        };

        if primary
            .base_url
            .trim_end_matches('/')
            .eq_ignore_ascii_case(fallback_base.trim_end_matches('/'))
        {
            return None;
        }

        Some(PacksConfig {
            base_url: fallback_base.to_string(),
            owner: primary.owner.clone(),
            repo: primary.repo.clone(),
            branch: primary.branch.clone(),
        })
    }

    // Keep the transient replicant synced with the active source so frontend preview URLs follow fallback.
    fn sync_active_packs_config(&self, primary: &PacksConfig, active: &PacksConfig) {
        {
            let mut guard = self.fallback_override.lock();
            if active != primary {
                *guard = Some((primary.clone(), active.clone()));
            } else {
                *guard = None;
            }
        }
        if self.packs_config() != *active {
            let _ = self.replicants.set_typed("packsConfig", active);
        }
    }

    async fn fetch_json_from<T: DeserializeOwned>(
        &self,
        config: &PacksConfig,
        repo_path: &str,
        signal: Option<&DownloadAbortSignal>,
    ) -> Result<T, DownloadError> {
        let url = raw_url(config, repo_path);
        let (status, bytes) = self.http_client.get_raw(&url, signal).await?;
        if !status.is_success() {
            return Err(DownloadError::Http {
                status: status.as_u16(),
                message: format!("HTTP {} for {}", status.as_u16(), url),
            });
        }
        serde_json::from_slice(&bytes)
            .map_err(|e| DownloadError::Validation(format!("Invalid JSON from '{}': {}", url, e)))
    }

    pub async fn fetch_repo_json<T: DeserializeOwned>(
        &self,
        repo_path: &str,
        signal: Option<&DownloadAbortSignal>,
    ) -> Result<(T, PacksConfig), DownloadError> {
        let primary = self.primary_packs_config();
        match self.fetch_json_from(&primary, repo_path, signal).await {
            Ok(parsed) => {
                self.sync_active_packs_config(&primary, &primary);
                Ok((parsed, primary))
            }
            Err(DownloadError::Aborted) => Err(DownloadError::Aborted),
            Err(primary_err) => {
                let Some(fallback) = self.fallback_config(&primary) else {
                    return Err(primary_err);
                };
                warn!(
                    "Primary packs repo failed for '{}' ({}); falling back to {}",
                    repo_path, primary_err, fallback.base_url
                );
                match self.fetch_json_from(&fallback, repo_path, signal).await {
                    Ok(parsed) => {
                        self.sync_active_packs_config(&primary, &fallback);
                        Ok((parsed, fallback))
                    }
                    Err(DownloadError::Aborted) => Err(DownloadError::Aborted),
                    Err(fallback_err) => {
                        warn!(
                            "Fallback packs repo also failed for '{}': {}",
                            repo_path, fallback_err
                        );
                        Err(primary_err)
                    }
                }
            }
        }
    }

    pub async fn verify_and_check_updates(&self) {
        let _ = tokio::fs::create_dir_all(&self.packs_dir).await;

        let installed_at_start = self
            .replicants
            .get_typed::<Vec<String>>("installedPacks")
            .unwrap_or_default();

        let mut verified = Vec::with_capacity(installed_at_start.len());
        for pack_id in &installed_at_start {
            if verify_pack(&self.packs_dir, pack_id).await {
                verified.push(pack_id.clone());
            }
        }

        if verified.len() != installed_at_start.len() {
            warn!("Installed packs failed integrity check and were removed");
            let _ = self.replicants.set_typed("installedPacks", &verified);
        }

        check_for_updates(&self.replicants, &self.packs_dir).await;
    }

    pub async fn initialize(&self) {
        let _ = tokio::fs::create_dir_all(&self.packs_dir).await;

        let primary = self.primary_packs_config();
        let fallback = self.fallback_config(&primary);
        let client = self.http_client.clone();
        let replicants = self.replicants.clone();
        let fallback_override = self.fallback_override.clone();
        tokio::spawn(async move {
            let primary_url = get_registry_url(&primary);
            match client.get_raw(&primary_url, None).await {
                Ok((status, _)) if status.is_success() => {
                    info!("Pack registry reachable");
                    return;
                }
                Ok((status, _)) => {
                    warn!("Primary pack registry returned HTTP {}", status.as_u16());
                }
                Err(err) => {
                    warn!("Primary pack registry unreachable: {}", err);
                }
            }

            if let Some(fb) = fallback {
                let fallback_url = get_registry_url(&fb);
                match client.get_raw(&fallback_url, None).await {
                    Ok((status, _)) if status.is_success() => {
                        info!("Fallback pack registry reachable ({})", fb.base_url);
                        *fallback_override.lock() = Some((primary, fb.clone()));
                        let _ = replicants.set_typed("packsConfig", &fb);
                    }
                    Ok((status, _)) => {
                        warn!("Fallback pack registry returned HTTP {}", status.as_u16());
                    }
                    Err(err) => {
                        warn!("Fallback pack registry unreachable: {}", err);
                    }
                }
            }
        });

        self.verify_and_check_updates().await;
    }

    pub async fn download(&self, pack_id: &str, is_update: bool) -> Result<Value, String> {
        let mode = if is_update {
            PackDownloadMode::Update
        } else {
            PackDownloadMode::Install
        };
        self.download_with_mode(pack_id, mode).await
    }

    pub async fn repair(&self, pack_id: &str) -> Result<Value, String> {
        self.download_with_mode(pack_id, PackDownloadMode::Repair)
            .await
    }

    fn update_download_state_if_current(
        &self,
        pack_id: &str,
        download_id: u64,
        patch: DownloadStatePatch,
    ) {
        if self.active_downloads.is_current(pack_id, download_id) {
            set_download_state(&self.replicants, pack_id, patch);
        }
    }

    pub async fn download_with_mode(
        &self,
        pack_id: &str,
        mode: PackDownloadMode,
    ) -> Result<Value, String> {
        let Some((download_id, signal)) = self.active_downloads.try_start(pack_id) else {
            return Err(format!("Pack '{}' is already downloading", pack_id));
        };

        self.update_download_state_if_current(
            pack_id,
            download_id,
            DownloadStatePatch {
                status: Some("fetching-manifest".to_string()),
                progress: Some(0),
                error: Some(None),
            },
        );

        let staging_root = self.packs_dir.join(".staging");
        let staging_dir = staging_root.join(format!("{}-{}", pack_id, download_id));
        let backup_dir = staging_root.join(format!("{}-{}.bak", pack_id, download_id));

        let result = self
            .run_download(
                pack_id,
                download_id,
                mode,
                &staging_dir,
                &backup_dir,
                &signal,
            )
            .await;

        match result {
            Ok(payload) => {
                self.active_downloads.remove(pack_id, download_id);
                Ok(payload)
            }
            Err(err) => {
                // wipe this attempt's temp staging files, leaving installed packs and newer attempts alone
                if tokio::fs::try_exists(&staging_dir).await.unwrap_or(false) {
                    if let Err(rm_err) = tokio::fs::remove_dir_all(&staging_dir).await {
                        error!(
                            "Failed to clean up staging directory for '{}': {}",
                            pack_id, rm_err
                        );
                    }
                }
                if tokio::fs::try_exists(&backup_dir).await.unwrap_or(false)
                    && tokio::fs::try_exists(self.packs_dir.join(pack_id))
                        .await
                        .unwrap_or(false)
                {
                    let _ = tokio::fs::remove_dir_all(&backup_dir).await;
                }

                if err.is_aborted() || signal.is_aborted() {
                    let action_str = mode.label();
                    info!("{} cancelled for '{}'", action_str, pack_id);

                    if !self.active_downloads.is_active(pack_id) {
                        set_download_state(
                            &self.replicants,
                            pack_id,
                            DownloadStatePatch {
                                status: Some("idle".to_string()),
                                progress: Some(0),
                                error: Some(None),
                            },
                        );
                    }
                    self.active_downloads.remove(pack_id, download_id);

                    Err(format!("{} cancelled", action_str))
                } else {
                    let message = err.to_string();
                    error!("Failed {} '{}': {}", mode.verb(), pack_id, message);
                    self.update_download_state_if_current(
                        pack_id,
                        download_id,
                        DownloadStatePatch {
                            status: Some("error".to_string()),
                            progress: None,
                            error: Some(Some(message.clone())),
                        },
                    );
                    self.active_downloads.remove(pack_id, download_id);
                    Err(message)
                }
            }
        }
    }

    async fn run_download(
        &self,
        pack_id: &str,
        download_id: u64,
        mode: PackDownloadMode,
        staging_dir: &Path,
        backup_dir: &Path,
        signal: &DownloadAbortSignal,
    ) -> Result<Value, DownloadError> {
        let primary_config = self.primary_packs_config();
        let (manifest, config) = self
            .fetch_repo_json::<PackManifest>(&format!("{}/manifest.json", pack_id), Some(signal))
            .await?;
        let fallback_config = (config == primary_config)
            .then(|| self.fallback_config(&config))
            .flatten();
        validate_manifest(&manifest).map_err(DownloadError::Validation)?;

        if signal.is_aborted() {
            return Err(DownloadError::Aborted);
        }

        let pack_dir = self.packs_dir.join(pack_id);
        let existing_chars_dir = pack_dir.join("characters");
        let existing_assists_dir = pack_dir.join("assists");
        let staging_chars_dir = staging_dir.join("characters");
        let staging_assists_dir = staging_dir.join("assists");

        if tokio::fs::try_exists(staging_dir).await.unwrap_or(false) {
            let _ = tokio::fs::remove_dir_all(staging_dir).await;
        }
        if tokio::fs::try_exists(backup_dir).await.unwrap_or(false) {
            let _ = tokio::fs::remove_dir_all(backup_dir).await;
        }

        tokio::fs::create_dir_all(&staging_chars_dir)
            .await
            .map_err(|e| DownloadError::Io(e.to_string()))?;
        if !manifest.assists.is_empty() {
            tokio::fs::create_dir_all(&staging_assists_dir)
                .await
                .map_err(|e| DownloadError::Io(e.to_string()))?;
        }

        let serialized_manifest = serde_json::to_string_pretty(&manifest)
            .map_err(|e| DownloadError::Validation(e.to_string()))?;
        tokio::fs::write(staging_dir.join("manifest.json"), serialized_manifest)
            .await
            .map_err(|e| DownloadError::Io(e.to_string()))?;

        self.update_download_state_if_current(
            pack_id,
            download_id,
            DownloadStatePatch {
                status: Some("downloading".to_string()),
                progress: Some(2),
                error: None,
            },
        );

        let logo_url = get_pack_logo_url(&config, pack_id);
        let hero_url = get_pack_hero_url(&config, pack_id);
        let header_url = get_pack_header_url(&config, pack_id);
        let ingame_url = get_pack_ingame_url(&config, pack_id);
        let fb_logo_url = fallback_config
            .as_ref()
            .map(|fb| get_pack_logo_url(fb, pack_id));
        let fb_hero_url = fallback_config
            .as_ref()
            .map(|fb| get_pack_hero_url(fb, pack_id));
        let fb_header_url = fallback_config
            .as_ref()
            .map(|fb| get_pack_header_url(fb, pack_id));
        let fb_ingame_url = fallback_config
            .as_ref()
            .map(|fb| get_pack_ingame_url(fb, pack_id));
        let logo_path = staging_dir.join("logo.webp");
        let hero_path = staging_dir.join("hero.webp");
        let header_path = staging_dir.join("header.webp");
        let ingame_path = staging_dir.join("ingame.webp");
        let logo_msg = format!("Logo missing for '{}'; skipping", pack_id);
        let hero_msg = format!("Hero image missing for '{}'; skipping", pack_id);
        let header_msg = format!("Header image missing for '{}'; skipping", pack_id);
        let ingame_msg = format!("In-game preview image missing for '{}'; skipping", pack_id);

        tokio::try_join!(
            self.download_optional_pack_asset(
                &logo_url,
                fb_logo_url.as_deref(),
                &logo_path,
                signal,
                &logo_msg,
            ),
            self.download_optional_pack_asset(
                &hero_url,
                fb_hero_url.as_deref(),
                &hero_path,
                signal,
                &hero_msg,
            ),
            self.download_optional_pack_asset(
                &header_url,
                fb_header_url.as_deref(),
                &header_path,
                signal,
                &header_msg,
            ),
            self.download_optional_pack_asset(
                &ingame_url,
                fb_ingame_url.as_deref(),
                &ingame_path,
                signal,
                &ingame_msg,
            ),
        )?;

        let can_reuse_existing_chars = mode != PackDownloadMode::Install
            && tokio::fs::try_exists(&existing_chars_dir)
                .await
                .unwrap_or(false);
        let can_reuse_existing_assists = mode != PackDownloadMode::Install
            && tokio::fs::try_exists(&existing_assists_dir)
                .await
                .unwrap_or(false);
        let chars_len = manifest.characters.len();
        let total = chars_len + manifest.assists.len();
        let completed = AtomicUsize::new(0);
        let config_ref = &config;
        let fallback_ref = fallback_config.as_ref();
        let existing_chars_ref = &existing_chars_dir;
        let existing_assists_ref = &existing_assists_dir;
        let staging_chars_ref = &staging_chars_dir;
        let staging_assists_ref = &staging_assists_dir;
        let completed_ref = &completed;
        let characters = &manifest.characters;
        let assists = &manifest.assists;

        stream::iter(0..total)
            .map(|idx| async move {
                let (is_assist, entry) = if idx < chars_len {
                    (false, &characters[idx])
                } else {
                    (true, &assists[idx - chars_len])
                };
                if signal.is_aborted() {
                    return Err(DownloadError::Aborted);
                }

                let (can_reuse, existing_dir, staging_target_dir) = if is_assist {
                    (
                        can_reuse_existing_assists,
                        existing_assists_ref,
                        staging_assists_ref,
                    )
                } else {
                    (
                        can_reuse_existing_chars,
                        existing_chars_ref,
                        staging_chars_ref,
                    )
                };

                let reused = if can_reuse {
                    try_reuse_existing_asset(existing_dir, staging_target_dir, entry).await
                } else {
                    false
                };

                if !reused {
                    let primary_res = try_save_image(
                        &self.http_client,
                        staging_target_dir,
                        &entry.slug,
                        |suffix| {
                            if is_assist {
                                get_assist_image_repo_url(
                                    config_ref,
                                    pack_id,
                                    &entry.slug,
                                    "webp",
                                    suffix,
                                )
                            } else {
                                get_character_image_repo_url(
                                    config_ref,
                                    pack_id,
                                    &entry.slug,
                                    "webp",
                                    suffix,
                                )
                            }
                        },
                        Some(signal),
                        (entry.size_bytes > 0).then_some(entry.size_bytes),
                        entry.sha256.as_deref(),
                        entry.thumb_sha256.as_deref(),
                        self.retry_delay_ms,
                    )
                    .await;

                    let saved = match primary_res {
                        Ok(true) => true,
                        Err(DownloadError::Aborted) => return Err(DownloadError::Aborted),
                        primary_outcome => {
                            if let Some(fb) = fallback_ref {
                                warn!(
                                    "Primary repo failed for '{}/{}'; retrying via fallback {}",
                                    pack_id, entry.slug, fb.base_url
                                );
                                match try_save_image(
                                    &self.http_client,
                                    staging_target_dir,
                                    &entry.slug,
                                    |suffix| {
                                        if is_assist {
                                            get_assist_image_repo_url(
                                                fb,
                                                pack_id,
                                                &entry.slug,
                                                "webp",
                                                suffix,
                                            )
                                        } else {
                                            get_character_image_repo_url(
                                                fb,
                                                pack_id,
                                                &entry.slug,
                                                "webp",
                                                suffix,
                                            )
                                        }
                                    },
                                    Some(signal),
                                    (entry.size_bytes > 0).then_some(entry.size_bytes),
                                    entry.sha256.as_deref(),
                                    entry.thumb_sha256.as_deref(),
                                    self.retry_delay_ms,
                                )
                                .await
                                {
                                    Ok(true) => true,
                                    Err(DownloadError::Aborted) => {
                                        return Err(DownloadError::Aborted);
                                    }
                                    _ => primary_outcome?,
                                }
                            } else {
                                primary_outcome?
                            }
                        }
                    };

                    if !saved {
                        return Err(DownloadError::Validation(format!(
                            "Missing {} image for '{}/{}'",
                            if is_assist { "assist" } else { "character" },
                            pack_id,
                            entry.slug
                        )));
                    }
                }

                let done = completed_ref.fetch_add(1, Ordering::Relaxed) + 1;
                let progress = if total > 0 {
                    5 + ((done as f64 / total as f64) * 93.0).round() as u8
                } else {
                    98
                };
                self.update_download_state_if_current(
                    pack_id,
                    download_id,
                    DownloadStatePatch {
                        status: None,
                        progress: Some(progress),
                        error: None,
                    },
                );

                Ok::<(), DownloadError>(())
            })
            .buffer_unordered(CHARACTER_DOWNLOAD_CONCURRENCY)
            .try_for_each(|()| async { Ok(()) })
            .await?;

        if signal.is_aborted() || !self.active_downloads.is_current(pack_id, download_id) {
            return Err(DownloadError::Aborted);
        }

        swap_staging_into_pack_dir(staging_dir, &pack_dir, backup_dir).await?;

        if signal.is_aborted() || !self.active_downloads.is_current(pack_id, download_id) {
            return Err(DownloadError::Aborted);
        }

        let _ = self.replicants.mutate("installedPacks", |val| {
            let mut current =
                serde_json::from_value::<Vec<String>>(val.clone()).unwrap_or_default();
            if !current.iter().any(|id| id == pack_id) {
                current.push(pack_id.to_string());
                if let Ok(next) = serde_json::to_value(&current) {
                    *val = next;
                }
            }
        });

        if mode != PackDownloadMode::Install {
            let _ = self.replicants.mutate("availableUpdates", |val| {
                let mut updates =
                    serde_json::from_value::<BTreeMap<String, AvailableUpdateInfo>>(val.clone())
                        .unwrap_or_default();
                if updates.remove(pack_id).is_some() {
                    if let Ok(next) = serde_json::to_value(&updates) {
                        *val = next;
                    }
                }
            });
            info!(
                "{} completed for '{}' (v{})",
                mode.label(),
                pack_id,
                manifest.game_version
            );
        }

        self.update_download_state_if_current(
            pack_id,
            download_id,
            DownloadStatePatch {
                status: Some("done".to_string()),
                progress: Some(100),
                error: None,
            },
        );

        if mode != PackDownloadMode::Install {
            Ok(json!({
                "packId": pack_id,
                "version": manifest.game_version
            }))
        } else if !manifest.assists.is_empty() {
            Ok(json!({
                "packId": pack_id,
                "characterCount": manifest.characters.len(),
                "assistCount": manifest.assists.len()
            }))
        } else {
            Ok(json!({
                "packId": pack_id,
                "characterCount": manifest.characters.len()
            }))
        }
    }

    pub async fn verify_pack(&self, pack_id: &str) -> PackIntegrityReport {
        inspect_pack(&self.packs_dir, pack_id).await
    }

    pub async fn verify_all_packs(&self) -> BTreeMap<String, PackIntegrityReport> {
        let installed = self
            .replicants
            .get_typed::<Vec<String>>("installedPacks")
            .unwrap_or_default();
        let mut reports = BTreeMap::new();
        for pack_id in installed {
            if validate_pack_id_in_dir(&pack_id, &self.packs_dir) {
                let report = inspect_pack(&self.packs_dir, &pack_id).await;
                reports.insert(pack_id, report);
            }
        }
        reports
    }

    pub async fn get_storage_info(&self) -> PacksStorageInfo {
        let installed = self
            .replicants
            .get_typed::<Vec<String>>("installedPacks")
            .unwrap_or_default();
        let mut packs = BTreeMap::new();
        let mut total_bytes: u64 = 0;

        for pack_id in installed {
            if !validate_pack_id_in_dir(&pack_id, &self.packs_dir) {
                continue;
            }
            let size = dir_size_bytes(&self.packs_dir.join(&pack_id)).await;
            total_bytes = total_bytes.saturating_add(size);
            packs.insert(pack_id, size);
        }

        PacksStorageInfo {
            packs_dir: self.packs_dir.to_string_lossy().to_string(),
            total_bytes,
            packs,
        }
    }

    async fn download_optional_pack_asset(
        &self,
        url: &str,
        fallback_url: Option<&str>,
        dest_path: &Path,
        signal: &DownloadAbortSignal,
        missing_warn: &str,
    ) -> Result<(), DownloadError> {
        let bytes = match fetch_buffer(&self.http_client, url, Some(signal), 3, self.retry_delay_ms)
            .await
        {
            Ok(bytes) => Some(bytes),
            Err(DownloadError::Aborted) => return Err(DownloadError::Aborted),
            Err(_) => {
                if signal.is_aborted() {
                    return Err(DownloadError::Aborted);
                }
                if let Some(fb_url) = fallback_url {
                    match fetch_buffer(
                        &self.http_client,
                        fb_url,
                        Some(signal),
                        2,
                        self.retry_delay_ms,
                    )
                    .await
                    {
                        Ok(bytes) => Some(bytes),
                        Err(DownloadError::Aborted) => return Err(DownloadError::Aborted),
                        Err(_) => None,
                    }
                } else {
                    None
                }
            }
        };

        if let Some(bytes) = bytes {
            if signal.is_aborted() {
                return Err(DownloadError::Aborted);
            }
            tokio::fs::write(dest_path, bytes)
                .await
                .map_err(|e| DownloadError::Io(e.to_string()))?;
        } else {
            if signal.is_aborted() {
                return Err(DownloadError::Aborted);
            }
            warn!("{}", missing_warn);
        }

        Ok(())
    }

    pub async fn uninstall(&self, pack_id: &str) -> Result<(), String> {
        self.active_downloads.abort(pack_id);

        let pack_dir = self.packs_dir.join(pack_id);
        if tokio::fs::try_exists(&pack_dir).await.unwrap_or(false) {
            tokio::fs::remove_dir_all(&pack_dir)
                .await
                .map_err(|e| e.to_string())?;
        }

        let _ = self.replicants.mutate("installedPacks", |val| {
            let current_installed =
                serde_json::from_value::<Vec<String>>(val.clone()).unwrap_or_default();
            let next_installed: Vec<String> = current_installed
                .into_iter()
                .filter(|id| id != pack_id)
                .collect();
            if let Ok(next) = serde_json::to_value(&next_installed) {
                *val = next;
            }
        });

        let _ = self.replicants.mutate("downloadStates", |val| {
            let mut states =
                serde_json::from_value::<BTreeMap<String, PackDownloadState>>(val.clone())
                    .unwrap_or_default();
            if states.remove(pack_id).is_some() {
                if let Ok(next) = serde_json::to_value(&states) {
                    *val = next;
                }
            }
        });

        let _ = self.replicants.mutate("availableUpdates", |val| {
            let mut updates =
                serde_json::from_value::<BTreeMap<String, AvailableUpdateInfo>>(val.clone())
                    .unwrap_or_default();
            if updates.remove(pack_id).is_some() {
                if let Ok(next) = serde_json::to_value(&updates) {
                    *val = next;
                }
            }
        });

        Ok(())
    }

    pub fn cancel_download(&self, pack_id: &str) -> bool {
        if self.active_downloads.abort(pack_id) {
            set_download_state(
                &self.replicants,
                pack_id,
                DownloadStatePatch {
                    status: Some("idle".to_string()),
                    progress: Some(0),
                    error: Some(None),
                },
            );
            true
        } else {
            false
        }
    }
}

async fn try_reuse_existing_asset(
    existing_dir: &Path,
    staging_dir: &Path,
    entry: &PackCharacter,
) -> bool {
    if !validate_character_slug(&entry.slug) {
        return false;
    }
    let Some(ref expected_sha) = entry.sha256 else {
        return false;
    };
    if expected_sha.is_empty() {
        return false;
    }

    let src_main = existing_dir.join(format!("{}.webp", entry.slug));
    let Ok(main_bytes) = tokio::fs::read(&src_main).await else {
        return false;
    };
    if !sha256_hex(&main_bytes).eq_ignore_ascii_case(expected_sha) {
        return false;
    }

    let src_thumb = existing_dir.join(format!("{}-thumb.webp", entry.slug));
    let thumb_bytes = tokio::fs::read(&src_thumb).await.ok();

    if let Some(ref expected_thumb_sha) = entry.thumb_sha256 {
        if !expected_thumb_sha.is_empty() {
            let Some(ref tb) = thumb_bytes else {
                return false;
            };
            if !sha256_hex(tb).eq_ignore_ascii_case(expected_thumb_sha) {
                return false;
            }
        }
    }

    if entry.size_bytes > 0 {
        let total_size =
            main_bytes.len() as u64 + thumb_bytes.as_ref().map(|b| b.len() as u64).unwrap_or(0);
        if total_size != entry.size_bytes {
            return false;
        }
    }

    let dst_main = staging_dir.join(format!("{}.webp", entry.slug));
    if tokio::fs::write(&dst_main, &main_bytes).await.is_err() {
        return false;
    }

    if let Some(ref tb) = thumb_bytes {
        let dst_thumb = staging_dir.join(format!("{}-thumb.webp", entry.slug));
        if tokio::fs::write(&dst_thumb, tb).await.is_err() {
            return false;
        }
    }

    true
}

async fn swap_staging_into_pack_dir(
    staging_dir: &Path,
    pack_dir: &Path,
    backup_dir: &Path,
) -> Result<(), DownloadError> {
    if tokio::fs::try_exists(backup_dir).await.unwrap_or(false) {
        let _ = tokio::fs::remove_dir_all(backup_dir).await;
    }

    // move the current pack aside first so we can roll back if the rename fails
    let had_existing = tokio::fs::try_exists(pack_dir).await.unwrap_or(false);
    if had_existing {
        tokio::fs::rename(pack_dir, backup_dir).await.map_err(|e| {
            DownloadError::Io(format!("Failed to stage existing pack backup: {}", e))
        })?;
    }

    if let Err(err) = tokio::fs::rename(staging_dir, pack_dir).await {
        if had_existing && tokio::fs::try_exists(backup_dir).await.unwrap_or(false) {
            let _ = tokio::fs::rename(backup_dir, pack_dir).await;
        }
        return Err(DownloadError::Io(format!(
            "Failed to finalize staged pack directory: {}",
            err
        )));
    }

    if tokio::fs::try_exists(backup_dir).await.unwrap_or(false) {
        let _ = tokio::fs::remove_dir_all(backup_dir).await;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::BundleConfig;
    use crate::packs::PackPalette;
    use crate::util::fs::TestDir;

    fn create_temp_dir(test_name: &str) -> TestDir {
        TestDir::new(&format!("packs-service-{}", test_name))
    }

    #[tokio::test]
    async fn atomic_swap_replaces_existing_and_cleans_backup() {
        let root = create_temp_dir("atomic-swap");
        let pack_dir = root.join("sf6");
        let staging_dir = root.join(".staging").join("sf6");
        let backup_dir = root.join(".staging").join("sf6.bak");

        std::fs::create_dir_all(&pack_dir).unwrap();
        std::fs::write(pack_dir.join("version.txt"), b"v1").unwrap();

        std::fs::create_dir_all(&staging_dir).unwrap();
        std::fs::write(staging_dir.join("version.txt"), b"v2").unwrap();

        swap_staging_into_pack_dir(&staging_dir, &pack_dir, &backup_dir)
            .await
            .unwrap();

        assert_eq!(std::fs::read(pack_dir.join("version.txt")).unwrap(), b"v2");
        assert!(!staging_dir.exists());
        assert!(!backup_dir.exists());
    }

    #[tokio::test]
    async fn failed_update_preserves_existing_installed_pack_and_replicant() {
        let root = create_temp_dir("preserve-on-error");
        let replicants = Arc::new(
            ReplicantStore::new(root.join("replicants"), &BundleConfig::default()).unwrap(),
        );
        let packs_dir = root.join("packs");
        let sf6_dir = packs_dir.join("sf6");
        std::fs::create_dir_all(sf6_dir.join("characters")).unwrap();
        std::fs::write(sf6_dir.join("manifest.json"), b"{\"keep\":true}").unwrap();
        std::fs::write(sf6_dir.join("characters").join("ryu.webp"), b"ryu-old").unwrap();

        replicants
            .set_typed("installedPacks", &vec!["sf6".to_string()])
            .unwrap();
        // unreachable port so the fetch fails right away
        replicants
            .set_typed(
                "packsConfig",
                &PacksConfig {
                    base_url: "http://127.0.0.1:1".to_string(),
                    owner: "owner".to_string(),
                    repo: "repo".to_string(),
                    branch: "main".to_string(),
                },
            )
            .unwrap();

        let service =
            PacksService::new(replicants.clone(), packs_dir.clone()).with_retry_delay_ms(0);
        let res = service.download("sf6", true).await;
        assert!(res.is_err());

        assert_eq!(
            std::fs::read(sf6_dir.join("characters").join("ryu.webp")).unwrap(),
            b"ryu-old"
        );
        let installed = replicants
            .get_typed::<Vec<String>>("installedPacks")
            .unwrap_or_default();
        assert_eq!(installed, vec!["sf6".to_string()]);
        let staging_dir = packs_dir.join(".staging");
        assert!(!staging_dir.exists() || std::fs::read_dir(&staging_dir).unwrap().next().is_none());
    }

    #[tokio::test]
    async fn corrupt_character_update_aborts_and_preserves_working_pack() {
        use axum::{http::StatusCode, routing::get, Router};
        use tokio::net::TcpListener;

        let valid_bytes = b"ryu-v2-expected";
        let manifest = PackManifest {
            id: "sf6".to_string(),
            name: "Street Fighter 6".to_string(),
            game_version: "2.0.0".to_string(),
            palette: PackPalette {
                start: "#000".to_string(),
                end: "#fff".to_string(),
            },
            format: None,
            assist_label: None,
            default_pair: None,
            characters: vec![PackCharacter {
                name: "Ryu".to_string(),
                slug: "ryu".to_string(),
                dlc: Some(false),
                size_bytes: valid_bytes.len() as u64,
                sha256: Some(sha256_hex(valid_bytes)),
                thumb_sha256: None,
            }],
            assists: vec![],
        };
        let manifest_json = serde_json::to_string(&manifest).unwrap();

        let mock_router = Router::new()
            .route(
                "/owner/repo/raw/branch/main/sf6/manifest.json",
                get({
                    let body = manifest_json.clone();
                    move || {
                        let body = body.clone();
                        async move { (StatusCode::OK, body) }
                    }
                }),
            )
            .route(
                "/owner/repo/raw/branch/main/sf6/characters/ryu.webp",
                get(|| async { (StatusCode::OK, b"corrupted-bytes".as_slice()) }),
            );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_handle = tokio::spawn(async move {
            let _ = axum::serve(listener, mock_router).await;
        });

        let root = create_temp_dir("corrupt-update");
        let replicants = Arc::new(
            ReplicantStore::new(root.join("replicants"), &BundleConfig::default()).unwrap(),
        );
        let packs_dir = root.join("packs");
        let sf6_dir = packs_dir.join("sf6");
        std::fs::create_dir_all(sf6_dir.join("characters")).unwrap();
        std::fs::write(sf6_dir.join("manifest.json"), b"{\"version\":\"1.0.0\"}").unwrap();
        std::fs::write(sf6_dir.join("characters").join("ryu.webp"), b"ryu-v1").unwrap();

        replicants
            .set_typed("installedPacks", &vec!["sf6".to_string()])
            .unwrap();
        replicants
            .set_typed(
                "packsConfig",
                &PacksConfig {
                    base_url: format!("http://{}", addr),
                    owner: "owner".to_string(),
                    repo: "repo".to_string(),
                    branch: "main".to_string(),
                },
            )
            .unwrap();

        let service =
            PacksService::new(replicants.clone(), packs_dir.clone()).with_retry_delay_ms(0);
        let err = service.download("sf6", true).await.unwrap_err();
        assert!(
            err.contains("SHA-256 mismatch"),
            "unexpected error: {}",
            err
        );

        assert_eq!(
            std::fs::read(sf6_dir.join("characters").join("ryu.webp")).unwrap(),
            b"ryu-v1"
        );
        let states = replicants
            .get_typed::<BTreeMap<String, PackDownloadState>>("downloadStates")
            .unwrap_or_default();
        assert_eq!(states.get("sf6").map(|s| s.status.as_str()), Some("error"));

        let staging_dir = packs_dir.join(".staging");
        assert!(!staging_dir.exists() || std::fs::read_dir(&staging_dir).unwrap().next().is_none());

        server_handle.abort();
    }

    #[tokio::test]
    async fn cancel_and_immediate_reinstall_does_not_clobber_new_download() {
        use axum::{http::StatusCode, routing::get, Router};
        use std::sync::atomic::AtomicUsize;
        use tokio::net::TcpListener;
        use tokio::sync::Notify;

        let ryu_bytes = b"ryu-valid-bytes";
        let manifest = PackManifest {
            id: "sf6".to_string(),
            name: "Street Fighter 6".to_string(),
            game_version: "1.0.0".to_string(),
            palette: PackPalette {
                start: "#000".to_string(),
                end: "#fff".to_string(),
            },
            format: None,
            assist_label: None,
            default_pair: None,
            characters: vec![PackCharacter {
                name: "Ryu".to_string(),
                slug: "ryu".to_string(),
                dlc: Some(false),
                size_bytes: ryu_bytes.len() as u64,
                sha256: Some(sha256_hex(ryu_bytes)),
                thumb_sha256: None,
            }],
            assists: vec![],
        };
        let manifest_json = serde_json::to_string(&manifest).unwrap();
        let first_req_started = Arc::new(Notify::new());
        let first_req_hits = Arc::new(AtomicUsize::new(0));

        let mock_router = Router::new()
            .route(
                "/owner/repo/raw/branch/main/sf6/manifest.json",
                get({
                    let body = manifest_json.clone();
                    move || {
                        let body = body.clone();
                        async move { (StatusCode::OK, body) }
                    }
                }),
            )
            .route(
                "/owner/repo/raw/branch/main/sf6/characters/ryu.webp",
                get({
                    let started = first_req_started.clone();
                    let hits = first_req_hits.clone();
                    move || {
                        let started = started.clone();
                        let hits = hits.clone();
                        async move {
                            let n = hits.fetch_add(1, Ordering::SeqCst);
                            if n == 0 {
                                started.notify_one();
                                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                            }
                            (StatusCode::OK, ryu_bytes.as_slice())
                        }
                    }
                }),
            );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_handle = tokio::spawn(async move {
            let _ = axum::serve(listener, mock_router).await;
        });

        let root = create_temp_dir("cancel-reinstall");
        let replicants = Arc::new(
            ReplicantStore::new(root.join("replicants"), &BundleConfig::default()).unwrap(),
        );
        let packs_dir = root.join("packs");
        replicants
            .set_typed(
                "packsConfig",
                &PacksConfig {
                    base_url: format!("http://{}", addr),
                    owner: "owner".to_string(),
                    repo: "repo".to_string(),
                    branch: "main".to_string(),
                },
            )
            .unwrap();

        let service = Arc::new(
            PacksService::new(replicants.clone(), packs_dir.clone()).with_retry_delay_ms(0),
        );

        let svc1 = service.clone();
        let first_task = tokio::spawn(async move { svc1.download("sf6", false).await });

        first_req_started.notified().await;
        assert!(service.cancel_download("sf6"));

        let svc2 = service.clone();
        let second_task = tokio::spawn(async move { svc2.download("sf6", false).await });

        let (first_res, second_res) = tokio::join!(first_task, second_task);
        assert!(first_res.unwrap().is_err());
        assert!(second_res.unwrap().is_ok());

        assert_eq!(
            std::fs::read(packs_dir.join("sf6").join("characters").join("ryu.webp")).unwrap(),
            ryu_bytes
        );
        let states = replicants
            .get_typed::<BTreeMap<String, PackDownloadState>>("downloadStates")
            .unwrap_or_default();
        assert_eq!(states.get("sf6").map(|s| s.status.as_str()), Some("done"));

        server_handle.abort();
    }

    #[tokio::test]
    async fn get_storage_info_and_reuse_existing_character_work_accurately() {
        let root = create_temp_dir("storage-and-reuse");
        let replicants = Arc::new(
            ReplicantStore::new(root.join("replicants"), &BundleConfig::default()).unwrap(),
        );
        let packs_dir = root.join("packs");
        let existing_chars = packs_dir.join("sf6").join("characters");
        let staging_chars = packs_dir.join(".staging").join("sf6").join("characters");
        std::fs::create_dir_all(&existing_chars).unwrap();
        std::fs::create_dir_all(&staging_chars).unwrap();

        let ryu_bytes = b"ryu-main-bytes";
        let ryu_thumb = b"ryu-thumb-bytes";
        std::fs::write(existing_chars.join("ryu.webp"), ryu_bytes).unwrap();
        std::fs::write(existing_chars.join("ryu-thumb.webp"), ryu_thumb).unwrap();

        let character = PackCharacter {
            name: "Ryu".to_string(),
            slug: "ryu".to_string(),
            dlc: Some(false),
            size_bytes: (ryu_bytes.len() + ryu_thumb.len()) as u64,
            sha256: Some(sha256_hex(ryu_bytes)),
            thumb_sha256: Some(sha256_hex(ryu_thumb)),
        };

        assert!(try_reuse_existing_asset(&existing_chars, &staging_chars, &character).await);
        assert_eq!(
            std::fs::read(staging_chars.join("ryu.webp")).unwrap(),
            ryu_bytes
        );

        let manifest = PackManifest {
            id: "sf6".to_string(),
            name: "Street Fighter 6".to_string(),
            game_version: "1.0.0".to_string(),
            palette: PackPalette {
                start: "#000".to_string(),
                end: "#fff".to_string(),
            },
            format: None,
            assist_label: None,
            default_pair: None,
            characters: vec![character],
            assists: vec![],
        };
        let manifest_json = serde_json::to_string(&manifest).unwrap();
        std::fs::write(packs_dir.join("sf6").join("manifest.json"), &manifest_json).unwrap();

        replicants
            .set_typed("installedPacks", &vec!["sf6".to_string()])
            .unwrap();

        let service = PacksService::new(replicants, packs_dir.clone());
        let storage = service.get_storage_info().await;
        let expected_size = (ryu_bytes.len() + ryu_thumb.len() + manifest_json.len()) as u64;
        assert_eq!(storage.total_bytes, expected_size);
        assert_eq!(storage.packs.get("sf6"), Some(&expected_size));
    }

    #[test]
    fn fallback_config_only_activates_for_default_primary() {
        let root = create_temp_dir("fallback-policy");
        let replicants = Arc::new(
            ReplicantStore::new(root.join("replicants"), &BundleConfig::default()).unwrap(),
        );
        let service = PacksService::new(replicants, root.join("packs"));

        let default_primary = PacksConfig::default();
        assert_eq!(default_primary.base_url, DEFAULT_PACKS_REPO_BASE_URL);
        let fallback = service.fallback_config(&default_primary).unwrap();
        assert_eq!(fallback.base_url, FALLBACK_PACKS_REPO_BASE_URL);
        assert_eq!(fallback.owner, default_primary.owner);
        assert_eq!(fallback.repo, default_primary.repo);
        assert_eq!(fallback.branch, default_primary.branch);

        let custom_override = PacksConfig {
            base_url: "https://mirror.example.com/".to_string(),
            ..default_primary
        };
        assert!(service.fallback_config(&custom_override).is_none());
    }

    #[tokio::test]
    async fn fetch_repo_json_falls_back_and_recovers_packs_config_replicant() {
        use axum::{http::StatusCode, routing::get, Router};
        use std::sync::atomic::AtomicBool;
        use tokio::net::TcpListener;

        let primary_up = Arc::new(AtomicBool::new(false));
        let registry_body = serde_json::to_string(&crate::packs::PackRegistry {
            schema_version: 1,
            updated_at: "2026-01-01T00:00:00Z".to_string(),
            packs: vec![],
        })
        .unwrap();

        let primary_router = Router::new().route(
            "/owner/repo/raw/branch/main/registry.json",
            get({
                let up = primary_up.clone();
                let body = registry_body.clone();
                move || {
                    let up = up.clone();
                    let body = body.clone();
                    async move {
                        if up.load(Ordering::SeqCst) {
                            (StatusCode::OK, body)
                        } else {
                            (StatusCode::INTERNAL_SERVER_ERROR, String::new())
                        }
                    }
                }
            }),
        );
        let fallback_router = Router::new().route(
            "/owner/repo/raw/branch/main/registry.json",
            get({
                let body = registry_body.clone();
                move || {
                    let body = body.clone();
                    async move { (StatusCode::OK, body) }
                }
            }),
        );

        let primary_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let primary_addr = primary_listener.local_addr().unwrap();
        let primary_handle = tokio::spawn(async move {
            let _ = axum::serve(primary_listener, primary_router).await;
        });

        let fallback_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let fallback_addr = fallback_listener.local_addr().unwrap();
        let fallback_handle = tokio::spawn(async move {
            let _ = axum::serve(fallback_listener, fallback_router).await;
        });

        let primary_url = format!("http://{}", primary_addr);
        let fallback_url = format!("http://{}", fallback_addr);

        let root = create_temp_dir("fetch-fallback-recovery");
        let replicants = Arc::new(
            ReplicantStore::new(root.join("replicants"), &BundleConfig::default()).unwrap(),
        );
        replicants
            .set_typed(
                "packsConfig",
                &PacksConfig {
                    base_url: primary_url.clone(),
                    owner: "owner".to_string(),
                    repo: "repo".to_string(),
                    branch: "main".to_string(),
                },
            )
            .unwrap();

        let service = PacksService::new(replicants.clone(), root.join("packs"))
            .with_retry_delay_ms(0)
            .with_fallback_base_url(Some(fallback_url.clone()));

        let (_, used_cfg) = service
            .fetch_repo_json::<crate::packs::PackRegistry>("registry.json", None)
            .await
            .unwrap();
        assert_eq!(used_cfg.base_url, fallback_url);
        assert_eq!(service.packs_config().base_url, fallback_url);

        primary_up.store(true, Ordering::SeqCst);
        let (_, recovered_cfg) = service
            .fetch_repo_json::<crate::packs::PackRegistry>("registry.json", None)
            .await
            .unwrap();
        assert_eq!(recovered_cfg.base_url, primary_url);
        assert_eq!(service.packs_config().base_url, primary_url);

        primary_handle.abort();
        fallback_handle.abort();
    }

    #[tokio::test]
    async fn download_uses_fallback_when_primary_is_down_or_asset_fails() {
        use axum::{http::StatusCode, routing::get, Router};
        use tokio::net::TcpListener;

        let ryu_bytes = b"ryu-from-fallback";
        let manifest = PackManifest {
            id: "sf6".to_string(),
            name: "Street Fighter 6".to_string(),
            game_version: "1.0.0".to_string(),
            palette: PackPalette {
                start: "#000".to_string(),
                end: "#fff".to_string(),
            },
            format: None,
            assist_label: None,
            default_pair: None,
            characters: vec![PackCharacter {
                name: "Ryu".to_string(),
                slug: "ryu".to_string(),
                dlc: Some(false),
                size_bytes: ryu_bytes.len() as u64,
                sha256: Some(sha256_hex(ryu_bytes)),
                thumb_sha256: None,
            }],
            assists: vec![],
        };
        let manifest_json = serde_json::to_string(&manifest).unwrap();

        let primary_router = Router::new()
            .route(
                "/owner/repo/raw/branch/main/sf6/manifest.json",
                get({
                    let body = manifest_json.clone();
                    move || {
                        let body = body.clone();
                        async move { (StatusCode::OK, body) }
                    }
                }),
            )
            .route(
                "/owner/repo/raw/branch/main/sf6/characters/ryu.webp",
                get(|| async { StatusCode::INTERNAL_SERVER_ERROR }),
            );

        let fallback_router = Router::new()
            .route(
                "/owner/repo/raw/branch/main/sf6/manifest.json",
                get({
                    let body = manifest_json.clone();
                    move || {
                        let body = body.clone();
                        async move { (StatusCode::OK, body) }
                    }
                }),
            )
            .route(
                "/owner/repo/raw/branch/main/sf6/characters/ryu.webp",
                get(|| async { (StatusCode::OK, ryu_bytes.as_slice()) }),
            );

        let primary_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let primary_addr = primary_listener.local_addr().unwrap();
        let primary_handle = tokio::spawn(async move {
            let _ = axum::serve(primary_listener, primary_router).await;
        });

        let fallback_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let fallback_addr = fallback_listener.local_addr().unwrap();
        let fallback_handle = tokio::spawn(async move {
            let _ = axum::serve(fallback_listener, fallback_router).await;
        });

        let root1 = create_temp_dir("download-mid-fallback");
        let replicants1 = Arc::new(
            ReplicantStore::new(root1.join("replicants"), &BundleConfig::default()).unwrap(),
        );
        replicants1
            .set_typed(
                "packsConfig",
                &PacksConfig {
                    base_url: format!("http://{}", primary_addr),
                    owner: "owner".to_string(),
                    repo: "repo".to_string(),
                    branch: "main".to_string(),
                },
            )
            .unwrap();
        let service1 = PacksService::new(replicants1, root1.join("packs"))
            .with_retry_delay_ms(0)
            .with_fallback_base_url(Some(format!("http://{}", fallback_addr)));
        service1.download("sf6", false).await.unwrap();
        assert_eq!(
            std::fs::read(root1.join("packs/sf6/characters/ryu.webp")).unwrap(),
            ryu_bytes
        );

        let root2 = create_temp_dir("download-full-fallback");
        let replicants2 = Arc::new(
            ReplicantStore::new(root2.join("replicants"), &BundleConfig::default()).unwrap(),
        );
        replicants2
            .set_typed(
                "packsConfig",
                &PacksConfig {
                    base_url: "http://127.0.0.1:1".to_string(),
                    owner: "owner".to_string(),
                    repo: "repo".to_string(),
                    branch: "main".to_string(),
                },
            )
            .unwrap();
        let service2 = PacksService::new(replicants2, root2.join("packs"))
            .with_retry_delay_ms(0)
            .with_fallback_base_url(Some(format!("http://{}", fallback_addr)));
        service2.download("sf6", false).await.unwrap();
        assert_eq!(
            std::fs::read(root2.join("packs/sf6/characters/ryu.webp")).unwrap(),
            ryu_bytes
        );

        primary_handle.abort();
        fallback_handle.abort();
    }

    #[tokio::test]
    async fn uninstall_during_active_download_aborts_and_leaves_pack_uninstalled() {
        use axum::{http::StatusCode, routing::get, Router};
        use tokio::net::TcpListener;
        use tokio::sync::Notify;

        let ryu_bytes = b"ryu-valid-bytes";
        let manifest = PackManifest {
            id: "sf6".to_string(),
            name: "Street Fighter 6".to_string(),
            game_version: "1.0.0".to_string(),
            palette: PackPalette {
                start: "#000".to_string(),
                end: "#fff".to_string(),
            },
            format: None,
            assist_label: None,
            default_pair: None,
            characters: vec![PackCharacter {
                name: "Ryu".to_string(),
                slug: "ryu".to_string(),
                dlc: Some(false),
                size_bytes: ryu_bytes.len() as u64,
                sha256: Some(sha256_hex(ryu_bytes)),
                thumb_sha256: None,
            }],
            assists: vec![],
        };
        let manifest_json = serde_json::to_string(&manifest).unwrap();
        let req_started = Arc::new(Notify::new());

        let mock_router = Router::new()
            .route(
                "/owner/repo/raw/branch/main/sf6/manifest.json",
                get({
                    let body = manifest_json.clone();
                    move || {
                        let body = body.clone();
                        async move { (StatusCode::OK, body) }
                    }
                }),
            )
            .route(
                "/owner/repo/raw/branch/main/sf6/characters/ryu.webp",
                get({
                    let started = req_started.clone();
                    move || {
                        let started = started.clone();
                        async move {
                            started.notify_one();
                            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                            (StatusCode::OK, ryu_bytes.as_slice())
                        }
                    }
                }),
            );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_handle = tokio::spawn(async move {
            let _ = axum::serve(listener, mock_router).await;
        });

        let root = create_temp_dir("uninstall-during-download");
        let replicants = Arc::new(
            ReplicantStore::new(root.join("replicants"), &BundleConfig::default()).unwrap(),
        );
        let packs_dir = root.join("packs");
        replicants
            .set_typed(
                "packsConfig",
                &PacksConfig {
                    base_url: format!("http://{}", addr),
                    owner: "owner".to_string(),
                    repo: "repo".to_string(),
                    branch: "main".to_string(),
                },
            )
            .unwrap();

        let service = Arc::new(
            PacksService::new(replicants.clone(), packs_dir.clone()).with_retry_delay_ms(0),
        );

        let svc_dl = service.clone();
        let dl_task = tokio::spawn(async move { svc_dl.download("sf6", false).await });

        req_started.notified().await;
        service.uninstall("sf6").await.unwrap();

        let dl_res = dl_task.await.unwrap();
        assert!(dl_res.is_err());
        assert!(!packs_dir.join("sf6").exists());

        let installed = replicants
            .get_typed::<Vec<String>>("installedPacks")
            .unwrap_or_default();
        assert!(!installed.contains(&"sf6".to_string()));

        let staging_dir = packs_dir.join(".staging");
        assert!(!staging_dir.exists() || std::fs::read_dir(&staging_dir).unwrap().next().is_none());

        server_handle.abort();
    }
}
