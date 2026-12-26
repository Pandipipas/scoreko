use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use parking_lot::RwLock;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::{broadcast, Mutex as AsyncMutex};
use tracing::{debug, error, warn};

use crate::config::BundleConfig;
use crate::util::fs::{backup_corrupt_file, read_to_string_with_retry, write_atomic};

const SCHEMA_ATTACHED_BRACKET: &str = include_str!("../../schemas/attachedBracket.json");
const SCHEMA_AVAILABLE_UPDATES: &str = include_str!("../../schemas/availableUpdates.json");
const SCHEMA_CHALLONGE_PARTICIPANTS_MAP: &str =
    include_str!("../../schemas/challongeParticipantsMap.json");
const SCHEMA_COMMENTARY: &str = include_str!("../../schemas/commentary.json");
const SCHEMA_DOWNLOAD_STATES: &str = include_str!("../../schemas/downloadStates.json");
const SCHEMA_GRAPHICS_SETTINGS: &str = include_str!("../../schemas/graphicsSettings.json");
const SCHEMA_INSTALLED_PACKS: &str = include_str!("../../schemas/installedPacks.json");
const SCHEMA_PACK_REGISTRY: &str = include_str!("../../schemas/packRegistry.json");
const SCHEMA_PACKS_CONFIG: &str = include_str!("../../schemas/packsConfig.json");
const SCHEMA_PLAYERS: &str = include_str!("../../schemas/players.json");
const SCHEMA_SCOREBOARD: &str = include_str!("../../schemas/scoreboard.json");
const SCHEMA_STARTGG_PARTICIPANT_ENTRANT_MAP: &str =
    include_str!("../../schemas/startggParticipantEntrantMap.json");

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReplicantUpdateEvent {
    pub name: String,
    pub value: Value,
    pub revision: u64,
}

#[derive(Debug, Clone)]
struct ReplicantEntry {
    value: Value,
    default_value: Value,
    persistent: bool,
    revision: u64,
    dirty: bool,
    persist_in_flight: bool,
    file_mutex: Arc<AsyncMutex<()>>,
}

struct PendingReplicantMutation {
    value: Value,
    persistent: bool,
    revision: u64,
    should_spawn_bg: bool,
    file_mutex: Arc<AsyncMutex<()>>,
}

#[derive(Debug)]
pub struct ReplicantStore {
    replicants_dir: PathBuf,
    entries: Arc<RwLock<BTreeMap<String, ReplicantEntry>>>,
    tx: broadcast::Sender<ReplicantUpdateEvent>,
}

struct ReplicantSpec {
    name: &'static str,
    default_value: Value,
    persistent: bool,
}

fn extract_schema_default(name: &str, schema_raw: &str) -> Result<Value> {
    let parsed: Value = serde_json::from_str(schema_raw)
        .with_context(|| format!("Failed to parse embedded JSON schema for '{}'", name))?;

    let obj = parsed
        .as_object()
        .ok_or_else(|| anyhow!("Schema '{}' root is not a JSON object", name))?;

    if let Some(default_val) = obj.get("default") {
        Ok(default_val.clone())
    } else {
        bail!("Schema '{}' does not define a 'default' property", name);
    }
}

fn build_replicant_specs(bundle_config: &BundleConfig) -> Result<Vec<ReplicantSpec>> {
    let sanitized_cfg = bundle_config.clone().sanitize();
    let mut packs_config_default = extract_schema_default("packsConfig", SCHEMA_PACKS_CONFIG)?;
    if let Some(obj) = packs_config_default.as_object_mut() {
        obj.insert(
            "baseUrl".to_string(),
            json!(sanitized_cfg.packs_repo_base_url),
        );
        obj.insert("owner".to_string(), json!(sanitized_cfg.packs_repo_owner));
        obj.insert("repo".to_string(), json!(sanitized_cfg.packs_repo_name));
        obj.insert("branch".to_string(), json!(sanitized_cfg.packs_repo_branch));
    }

    Ok(vec![
        ReplicantSpec {
            name: "players",
            default_value: extract_schema_default("players", SCHEMA_PLAYERS)?,
            persistent: true,
        },
        ReplicantSpec {
            name: "scoreboard",
            default_value: extract_schema_default("scoreboard", SCHEMA_SCOREBOARD)?,
            persistent: true,
        },
        ReplicantSpec {
            name: "graphicsSettings",
            default_value: extract_schema_default("graphicsSettings", SCHEMA_GRAPHICS_SETTINGS)?,
            persistent: true,
        },
        ReplicantSpec {
            name: "commentary",
            default_value: extract_schema_default("commentary", SCHEMA_COMMENTARY)?,
            persistent: true,
        },
        ReplicantSpec {
            name: "attachedBracket",
            default_value: extract_schema_default("attachedBracket", SCHEMA_ATTACHED_BRACKET)?,
            persistent: true,
        },
        ReplicantSpec {
            name: "installedPacks",
            default_value: extract_schema_default("installedPacks", SCHEMA_INSTALLED_PACKS)?,
            persistent: true,
        },
        ReplicantSpec {
            name: "packRegistry",
            default_value: extract_schema_default("packRegistry", SCHEMA_PACK_REGISTRY)?,
            persistent: true,
        },
        ReplicantSpec {
            name: "downloadStates",
            default_value: extract_schema_default("downloadStates", SCHEMA_DOWNLOAD_STATES)?,
            persistent: false,
        },
        ReplicantSpec {
            name: "availableUpdates",
            default_value: extract_schema_default("availableUpdates", SCHEMA_AVAILABLE_UPDATES)?,
            persistent: false,
        },
        ReplicantSpec {
            name: "packsConfig",
            default_value: packs_config_default,
            persistent: false,
        },
        ReplicantSpec {
            name: "startggParticipantEntrantMap",
            default_value: extract_schema_default(
                "startggParticipantEntrantMap",
                SCHEMA_STARTGG_PARTICIPANT_ENTRANT_MAP,
            )?,
            persistent: true,
        },
        ReplicantSpec {
            name: "challongeParticipantsMap",
            default_value: extract_schema_default(
                "challongeParticipantsMap",
                SCHEMA_CHALLONGE_PARTICIPANTS_MAP,
            )?,
            persistent: true,
        },
        ReplicantSpec {
            name: "integration_tokens",
            default_value: json!({}),
            persistent: true,
        },
        ReplicantSpec {
            name: "integration_auth_state",
            default_value: json!({}),
            persistent: false,
        },
        ReplicantSpec {
            name: "apiStatus",
            default_value: json!({
                "startgg": "disconnected",
                "challonge": "disconnected"
            }),
            persistent: false,
        },
    ])
}

impl ReplicantStore {
    pub fn new(replicants_dir: PathBuf, bundle_config: &BundleConfig) -> Result<Self> {
        fs::create_dir_all(&replicants_dir).with_context(|| {
            format!(
                "Failed to create replicants directory at {}",
                replicants_dir.display()
            )
        })?;

        let specs = build_replicant_specs(bundle_config)?;
        let mut entries = BTreeMap::new();

        for spec in specs {
            let value = if spec.persistent {
                let file_path = Self::file_path_for(&replicants_dir, spec.name)?;
                if file_path.is_file() {
                    match read_to_string_with_retry(&file_path, 3, Duration::from_millis(50)) {
                        Ok(raw) => match serde_json::from_str::<Value>(&raw) {
                            Ok(loaded) => loaded,
                            Err(parse_err) => {
                                let backup_path =
                                    backup_corrupt_file(&file_path).with_context(|| {
                                        format!(
                                            "Failed to back up corrupted replicant file {:?} ({})",
                                            file_path, parse_err
                                        )
                                    })?;
                                warn!(
                                    "Corrupted replicant file {:?} ({}); backed up to {:?} and resetting to default",
                                    file_path, parse_err, backup_path
                                );
                                Self::write_replicant_file_sync(
                                    &file_path,
                                    &serde_json::to_string_pretty(&spec.default_value)?,
                                )?;
                                spec.default_value.clone()
                            }
                        },
                        Err(io_err) if io_err.kind() == std::io::ErrorKind::InvalidData => {
                            let backup_path =
                                backup_corrupt_file(&file_path).with_context(|| {
                                    format!(
                                        "Failed to back up non-UTF8 replicant file {:?} ({})",
                                        file_path, io_err
                                    )
                                })?;
                            warn!(
                                "Unreadable (non-UTF8) replicant file {:?} ({}); backed up to {:?} and resetting to default",
                                file_path, io_err, backup_path
                            );
                            Self::write_replicant_file_sync(
                                &file_path,
                                &serde_json::to_string_pretty(&spec.default_value)?,
                            )?;
                            spec.default_value.clone()
                        }
                        Err(io_err) => {
                            return Err(io_err).with_context(|| {
                                format!(
                                    "Failed to read replicant file {:?}; refusing to overwrite with default",
                                    file_path
                                )
                            });
                        }
                    }
                } else {
                    Self::write_replicant_file_sync(
                        &file_path,
                        &serde_json::to_string_pretty(&spec.default_value)?,
                    )?;
                    spec.default_value.clone()
                }
            } else {
                spec.default_value.clone()
            };

            entries.insert(
                spec.name.to_string(),
                ReplicantEntry {
                    value,
                    default_value: spec.default_value,
                    persistent: spec.persistent,
                    revision: 0,
                    dirty: false,
                    persist_in_flight: false,
                    file_mutex: Arc::new(AsyncMutex::new(())),
                },
            );
        }

        // restore connected status on startup from whatever tokens are already on disk
        let active_integrations: Vec<String> = entries
            .get("integration_tokens")
            .and_then(|entry| entry.value.as_object())
            .map(|obj| {
                obj.iter()
                    .filter_map(|(k, v)| {
                        let s = v.as_str()?;
                        (!s.trim().is_empty()).then(|| k.clone())
                    })
                    .collect()
            })
            .unwrap_or_default();

        if !active_integrations.is_empty() {
            if let Some(auth_state) = entries.get_mut("integration_auth_state") {
                if let Some(obj) = auth_state.value.as_object_mut() {
                    for integration in &active_integrations {
                        obj.insert(integration.clone(), json!(true));
                    }
                }
            }
            if let Some(api_status) = entries.get_mut("apiStatus") {
                if let Some(obj) = api_status.value.as_object_mut() {
                    for integration in &active_integrations {
                        obj.insert(integration.clone(), json!("connected"));
                    }
                }
            }
        }

        let (tx, _) = broadcast::channel(256);

        Ok(Self {
            replicants_dir,
            entries: Arc::new(RwLock::new(entries)),
            tx,
        })
    }

    fn validate_replicant_name(name: &str) -> Result<()> {
        if name.is_empty()
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            bail!("Invalid replicant name: '{}'", name);
        }
        Ok(())
    }

    fn file_path_for(replicants_dir: &Path, name: &str) -> Result<PathBuf> {
        Self::validate_replicant_name(name)?;
        Ok(replicants_dir.join(format!("{}.json", name)))
    }

    fn write_replicant_file_sync(file_path: &Path, serialized: &str) -> Result<()> {
        write_atomic(file_path, serialized.as_bytes())
    }

    pub async fn write_replicant_file_async(file_path: &Path, value: &Value) -> Result<()> {
        let serialized = serde_json::to_string_pretty(value)?;
        let path = file_path.to_path_buf();
        tokio::task::spawn_blocking(move || Self::write_replicant_file_sync(&path, &serialized))
            .await
            .map_err(|e| anyhow!("Failed to join replicant write task: {}", e))?
    }

    async fn persist_latest_once(
        entries: &Arc<RwLock<BTreeMap<String, ReplicantEntry>>>,
        replicants_dir: &Path,
        name: &str,
        file_mutex: &AsyncMutex<()>,
        clear_in_flight_when_clean: bool,
    ) -> Result<bool> {
        let _file_guard = file_mutex.lock().await;

        let snapshot = {
            let mut guard = entries.write();
            let Some(entry) = guard.get_mut(name) else {
                return Ok(false);
            };
            if !entry.dirty {
                if clear_in_flight_when_clean {
                    entry.persist_in_flight = false;
                }
                return Ok(false);
            }
            (entry.value.clone(), entry.revision)
        };

        let (val, target_rev) = snapshot;
        let file_path = Self::file_path_for(replicants_dir, name)?;
        Self::write_replicant_file_async(&file_path, &val).await?;

        let mut guard = entries.write();
        if let Some(entry) = guard.get_mut(name) {
            // only clear dirty if no newer write landed while we were flushing to disk
            if entry.revision == target_rev {
                entry.dirty = false;
                if clear_in_flight_when_clean {
                    entry.persist_in_flight = false;
                }
                return Ok(false);
            }
            return Ok(entry.dirty);
        }
        Ok(false)
    }

    fn persist_latest_sync(
        entries: &Arc<RwLock<BTreeMap<String, ReplicantEntry>>>,
        replicants_dir: &Path,
        name: &str,
        file_mutex: &AsyncMutex<()>,
    ) -> Result<()> {
        let _file_guard = file_mutex.blocking_lock();

        let (val, target_rev) = {
            let guard = entries.read();
            let Some(entry) = guard.get(name) else {
                return Ok(());
            };
            if !entry.dirty {
                return Ok(());
            }
            (entry.value.clone(), entry.revision)
        };

        let file_path = Self::file_path_for(replicants_dir, name)?;
        let serialized = serde_json::to_string_pretty(&val)?;
        Self::write_replicant_file_sync(&file_path, &serialized)?;

        let mut guard = entries.write();
        if let Some(entry) = guard.get_mut(name) {
            // only clear dirty if no newer write landed while we were flushing to disk
            if entry.revision == target_rev {
                entry.dirty = false;
            }
        }
        Ok(())
    }

    pub fn exists(&self, name: &str) -> bool {
        self.entries.read().contains_key(name)
    }

    pub fn get(&self, name: &str) -> Option<Value> {
        self.entries.read().get(name).map(|e| e.value.clone())
    }

    pub fn get_default(&self, name: &str) -> Option<Value> {
        self.entries
            .read()
            .get(name)
            .map(|e| e.default_value.clone())
    }

    pub fn get_typed<T: DeserializeOwned>(&self, name: &str) -> Result<T> {
        let val = self
            .get(name)
            .ok_or_else(|| anyhow!("Replicant '{}' not found", name))?;
        serde_json::from_value(val)
            .with_context(|| format!("Failed to deserialize replicant '{}'", name))
    }

    // strips private replicants like integration_tokens before sending over HTTP/WS
    pub fn get_all_public(&self) -> BTreeMap<String, Value> {
        self.entries
            .read()
            .iter()
            .filter(|(k, _)| k.as_str() != "integration_tokens")
            .map(|(k, v)| (k.clone(), v.value.clone()))
            .collect()
    }

    fn apply_in_memory_mutation<F>(
        &self,
        name: &str,
        mutator: F,
        allow_bg_spawn: bool,
    ) -> Result<Option<PendingReplicantMutation>>
    where
        F: FnOnce(&mut Value),
    {
        let mut guard = self.entries.write();
        let entry = guard
            .get_mut(name)
            .ok_or_else(|| anyhow!("Replicant '{}' not found", name))?;

        let mut next = entry.value.clone();
        mutator(&mut next);

        if entry.value == next {
            return Ok(None);
        }

        entry.value = next;
        entry.revision = entry.revision.wrapping_add(1);
        entry.dirty = entry.persistent;

        let should_spawn_bg = allow_bg_spawn
            && entry.persistent
            && !entry.persist_in_flight
            && tokio::runtime::Handle::try_current().is_ok();
        if should_spawn_bg {
            entry.persist_in_flight = true;
        }

        Ok(Some(PendingReplicantMutation {
            value: entry.value.clone(),
            persistent: entry.persistent,
            revision: entry.revision,
            should_spawn_bg,
            file_mutex: entry.file_mutex.clone(),
        }))
    }

    fn finish_sync_update(&self, name: &str, mutation: PendingReplicantMutation) -> Result<Value> {
        let PendingReplicantMutation {
            value: updated_val,
            persistent,
            revision,
            should_spawn_bg,
            file_mutex,
        } = mutation;

        if persistent {
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                if should_spawn_bg {
                    let entries = self.entries.clone();
                    let replicants_dir = self.replicants_dir.clone();
                    let name_owned = name.to_string();
                    handle.spawn(async move {
                        loop {
                            match Self::persist_latest_once(
                                &entries,
                                &replicants_dir,
                                &name_owned,
                                &file_mutex,
                                true,
                            )
                            .await
                            {
                                Ok(true) => continue,
                                Ok(false) => break,
                                Err(err) => {
                                    error!("Failed to persist replicant file: {:#}", err);
                                    if let Some(entry) = entries.write().get_mut(&name_owned) {
                                        entry.persist_in_flight = false;
                                    }
                                    break;
                                }
                            }
                        }
                    });
                }
            } else {
                Self::persist_latest_sync(&self.entries, &self.replicants_dir, name, &file_mutex)?;
            }
        }

        debug!("Updated '{}' (rev {})", name, revision);
        let _ = self.tx.send(ReplicantUpdateEvent {
            name: name.to_string(),
            value: updated_val.clone(),
            revision,
        });

        Ok(updated_val)
    }

    pub fn flush_all_sync(&self) {
        let pending: Vec<(String, Arc<AsyncMutex<()>>)> = {
            let guard = self.entries.read();
            guard
                .iter()
                .filter(|(_, entry)| entry.persistent && (entry.dirty || entry.persist_in_flight))
                .map(|(name, entry)| (name.clone(), entry.file_mutex.clone()))
                .collect()
        };

        for (name, file_mutex) in pending {
            if let Err(err) =
                Self::persist_latest_sync(&self.entries, &self.replicants_dir, &name, &file_mutex)
            {
                error!(
                    "Failed to flush replicant '{}' on shutdown: {:#}",
                    name, err
                );
            }
        }
    }

    pub fn set(&self, name: &str, value: Value) -> Result<Value> {
        let Some(mutation) =
            self.apply_in_memory_mutation(name, |current| *current = value, true)?
        else {
            return self
                .get(name)
                .ok_or_else(|| anyhow!("Replicant '{}' not found", name));
        };

        self.finish_sync_update(name, mutation)
    }

    pub fn set_typed<T: Serialize>(&self, name: &str, value: &T) -> Result<Value> {
        let json_val = serde_json::to_value(value)?;
        self.set(name, json_val)
    }

    pub fn mutate<F>(&self, name: &str, mutator: F) -> Result<Value>
    where
        F: FnOnce(&mut Value),
    {
        let Some(mutation) = self.apply_in_memory_mutation(name, mutator, true)? else {
            return self
                .get(name)
                .ok_or_else(|| anyhow!("Replicant '{}' not found", name));
        };

        self.finish_sync_update(name, mutation)
    }

    pub fn reset_to_default(&self, name: &str) -> Result<Value> {
        let default_val = self
            .get_default(name)
            .ok_or_else(|| anyhow!("Replicant '{}' not found", name))?;
        self.set(name, default_val)
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ReplicantUpdateEvent> {
        self.tx.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn create_temp_replicants_dir(test_name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "scoreko-replicants-test-{}-{}-{}",
            test_name,
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn initializes_all_15_replicants_with_schema_defaults() {
        let dir = create_temp_replicants_dir("defaults");
        let store = ReplicantStore::new(dir.clone(), &BundleConfig::default()).unwrap();

        let public = store.get_all_public();
        assert_eq!(public.len(), 14);
        assert!(!public.contains_key("integration_tokens"));
        assert_eq!(store.get("integration_tokens"), Some(json!({})));
        assert_eq!(public.get("players"), Some(&json!({})));
        assert_eq!(
            public
                .get("packsConfig")
                .and_then(|v| v.get("baseUrl"))
                .and_then(|v| v.as_str()),
            Some(crate::brand::DEFAULT_PACKS_REPO_BASE_URL)
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn persists_persistent_replicants_to_disk_and_resets_transient_ones_on_reload() {
        let dir = create_temp_replicants_dir("persistence");
        let cfg = BundleConfig::default();

        {
            let store = ReplicantStore::new(dir.clone(), &cfg).unwrap();
            store
                .mutate("scoreboard", |sb| {
                    if let Some(obj) = sb.as_object_mut() {
                        obj.insert("leftScore".to_string(), json!(3));
                        obj.insert("round".to_string(), json!("Grand Final"));
                    }
                })
                .unwrap();

            store
                .set(
                    "downloadStates",
                    json!({ "sf6": { "status": "downloading", "progress": 50 } }),
                )
                .unwrap();

            store
                .set(
                    "integration_tokens",
                    json!({ "startgg": "encrypted_token_data" }),
                )
                .unwrap();
        }

        let reloaded = ReplicantStore::new(dir.clone(), &cfg).unwrap();
        let sb = reloaded.get("scoreboard").unwrap();
        assert_eq!(sb.get("leftScore"), Some(&json!(3)));
        assert_eq!(sb.get("round"), Some(&json!("Grand Final")));

        assert_eq!(reloaded.get("downloadStates").unwrap(), json!({}));

        assert_eq!(
            reloaded.get("integration_auth_state").unwrap(),
            json!({ "startgg": true })
        );
        assert_eq!(
            reloaded.get("apiStatus").unwrap(),
            json!({ "startgg": "connected", "challonge": "disconnected" })
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn broadcasts_updates_and_resets_to_default() {
        let dir = create_temp_replicants_dir("broadcast");
        let store = ReplicantStore::new(dir.clone(), &BundleConfig::default()).unwrap();
        let mut rx = store.subscribe();

        store
            .set(
                "commentary",
                json!({
                    "leftCommentator": "Sajam",
                    "leftCommentatorTwitter": "Sajam",
                    "rightCommentator": "TastySteve",
                    "rightCommentatorTwitter": "Tasty_Steve"
                }),
            )
            .unwrap();

        let evt = rx.try_recv().unwrap();
        assert_eq!(evt.name, "commentary");
        assert_eq!(evt.revision, 1);
        assert_eq!(
            evt.value.get("leftCommentator").and_then(|v| v.as_str()),
            Some("Sajam")
        );

        let reset = store.reset_to_default("commentary").unwrap();
        assert_eq!(
            reset.get("leftCommentator").and_then(|v| v.as_str()),
            Some("")
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn serializes_burst_mutations_without_races_or_leftover_temp_files() {
        let dir = create_temp_replicants_dir("burst_mutations");
        let cfg = BundleConfig::default();
        let store = Arc::new(ReplicantStore::new(dir.clone(), &cfg).unwrap());

        for idx in 0..80 {
            store
                .mutate("startggParticipantEntrantMap", |val| {
                    if let Some(obj) = val.as_object_mut() {
                        obj.insert(format!("p_{}", idx), json!(format!("e_{}", idx)));
                    }
                })
                .unwrap();
        }

        let mut handles = Vec::new();
        for idx in 80..110 {
            let store_clone = store.clone();
            handles.push(tokio::spawn(async move {
                store_clone
                    .mutate("startggParticipantEntrantMap", |val| {
                        if let Some(obj) = val.as_object_mut() {
                            obj.insert(format!("p_{}", idx), json!(format!("e_{}", idx)));
                        }
                    })
                    .unwrap();
            }));
        }
        for handle in handles {
            handle.await.unwrap();
        }

        store
            .mutate("startggParticipantEntrantMap", |val| {
                if let Some(obj) = val.as_object_mut() {
                    obj.insert("final".to_string(), json!("ok"));
                }
            })
            .unwrap();

        let deadline = tokio::time::Instant::now() + tokio::time::Duration::from_secs(3);
        let file_path = dir.join("startggParticipantEntrantMap.json");
        loop {
            if let Ok(raw) = fs::read_to_string(&file_path) {
                if let Ok(parsed) = serde_json::from_str::<Value>(&raw) {
                    if parsed.as_object().map(|o| o.len()).unwrap_or(0) == 111 {
                        assert_eq!(parsed.get("final"), Some(&json!("ok")));
                        break;
                    }
                }
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "Timed out waiting for coalesced replicant file to contain all 111 keys"
            );
            tokio::time::sleep(tokio::time::Duration::from_millis(15)).await;
        }

        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            assert_ne!(
                path.extension().and_then(|e| e.to_str()),
                Some("tmp"),
                "Found leftover temp file {:?}",
                path
            );
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn backs_up_corrupt_players_file_before_resetting_to_default() {
        let dir = create_temp_replicants_dir("corrupt_players");
        let players_path = dir.join("players.json");
        let broken_json = r#"{"p1":{"gamertag":"Daigo""#;
        fs::write(&players_path, broken_json).unwrap();

        let store = ReplicantStore::new(dir.clone(), &BundleConfig::default()).unwrap();
        assert_eq!(store.get("players"), Some(json!({})));

        let backup_path = dir.join("players.json.corrupt");
        assert!(backup_path.is_file());
        assert_eq!(fs::read_to_string(&backup_path).unwrap(), broken_json);
        assert_eq!(fs::read_to_string(&players_path).unwrap().trim(), "{}");

        // Second corruption should keep the first .corrupt backup intact
        fs::write(&players_path, "{still-broken").unwrap();
        let store2 = ReplicantStore::new(dir.clone(), &BundleConfig::default()).unwrap();
        assert_eq!(store2.get("players"), Some(json!({})));
        assert_eq!(fs::read_to_string(&backup_path).unwrap(), broken_json);

        let corrupt_files: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_name()
                    .to_str()
                    .map(|n| n.starts_with("players.json.") && n.ends_with(".corrupt"))
                    .unwrap_or(false)
            })
            .collect();
        assert_eq!(corrupt_files.len(), 2);

        let _ = fs::remove_dir_all(&dir);
    }
}
