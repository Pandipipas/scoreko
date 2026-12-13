use std::collections::BTreeMap;
use std::path::Path;

use serde_json::json;
use tracing::info;

use crate::packs::validation::validate_pack_id_in_dir;
use crate::packs::{AvailableUpdateInfo, PackManifest, PackRegistry};
use crate::replicants::ReplicantStore;

pub async fn check_for_updates(
    replicants: &ReplicantStore,
    packs_dir: &Path,
) -> BTreeMap<String, AvailableUpdateInfo> {
    let registry = replicants
        .get_typed::<Option<PackRegistry>>("packRegistry")
        .ok()
        .flatten();
    let installed = replicants
        .get_typed::<Vec<String>>("installedPacks")
        .unwrap_or_default();

    let Some(registry) = registry else {
        let _ = replicants.set("availableUpdates", json!({}));
        return BTreeMap::new();
    };

    if installed.is_empty() {
        let _ = replicants.set("availableUpdates", json!({}));
        return BTreeMap::new();
    }

    let mut updates = BTreeMap::new();

    for pack_id in installed {
        if !validate_pack_id_in_dir(&pack_id, packs_dir) {
            continue;
        }

        let Some(registry_entry) = registry.packs.iter().find(|p| p.id == pack_id) else {
            continue;
        };

        let manifest_path = packs_dir.join(&pack_id).join("manifest.json");
        let Ok(raw_manifest) = tokio::fs::read_to_string(&manifest_path).await else {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<PackManifest>(&raw_manifest) else {
            continue;
        };

        if manifest.game_version != registry_entry.game_version {
            info!(
                "Update available for '{}': {} -> {}",
                pack_id, manifest.game_version, registry_entry.game_version
            );
            updates.insert(
                pack_id,
                AvailableUpdateInfo {
                    installed_version: manifest.game_version,
                    latest_version: registry_entry.game_version.clone(),
                },
            );
        }
    }

    let _ = replicants.set_typed("availableUpdates", &updates);
    updates
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::BundleConfig;
    use crate::packs::{PackPalette, PackRegistryEntry};
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn create_temp_dir(test_name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "scoreko-pack-registry-test-{}-{}-{}",
            test_name,
            std::process::id(),
            nanos
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[tokio::test]
    async fn detects_available_updates_when_local_and_registry_versions_differ() {
        let root = create_temp_dir("updates");
        let replicants_dir = root.join("replicants");
        let packs_dir = root.join("packs");
        std::fs::create_dir_all(&packs_dir).unwrap();

        let replicants = ReplicantStore::new(replicants_dir, &BundleConfig::default()).unwrap();

        let sf6_dir = packs_dir.join("sf6");
        std::fs::create_dir_all(&sf6_dir).unwrap();
        let local_manifest = PackManifest {
            id: "sf6".to_string(),
            name: "Street Fighter 6".to_string(),
            game_version: "1.0.0".to_string(),
            palette: PackPalette {
                start: "#000000".to_string(),
                end: "#ffffff".to_string(),
            },
            default_pair: None,
            characters: vec![],
        };
        std::fs::write(
            sf6_dir.join("manifest.json"),
            serde_json::to_string_pretty(&local_manifest).unwrap(),
        )
        .unwrap();

        let registry = PackRegistry {
            schema_version: 1,
            updated_at: "2026-01-01T00:00:00Z".to_string(),
            packs: vec![PackRegistryEntry {
                id: "sf6".to_string(),
                name: "Street Fighter 6".to_string(),
                game_version: "2.1.0".to_string(),
                total_size_bytes: 1000,
                logo_path: "sf6/logo.webp".to_string(),
                character_count: 1,
                palette: PackPalette {
                    start: "#000000".to_string(),
                    end: "#ffffff".to_string(),
                },
            }],
        };

        replicants.set_typed("packRegistry", &registry).unwrap();
        replicants
            .set_typed("installedPacks", &vec!["sf6".to_string()])
            .unwrap();

        let updates = check_for_updates(&replicants, &packs_dir).await;
        assert_eq!(updates.len(), 1);
        assert_eq!(
            updates.get("sf6"),
            Some(&AvailableUpdateInfo {
                installed_version: "1.0.0".to_string(),
                latest_version: "2.1.0".to_string(),
            })
        );
        assert_eq!(
            replicants.get("availableUpdates").unwrap(),
            json!({
                "sf6": {
                    "installedVersion": "1.0.0",
                    "latestVersion": "2.1.0"
                }
            })
        );

        let _ = std::fs::remove_dir_all(&root);
    }
}
