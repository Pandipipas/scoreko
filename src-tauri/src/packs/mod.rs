pub mod downloader;
pub mod handlers;
pub mod integrity;
pub mod registry;
pub mod server;
pub mod service;
pub mod validation;

use ring::digest::{digest, SHA256};
use serde::{Deserialize, Serialize};

use crate::config::{
    DEFAULT_PACKS_REPO_BASE_URL, DEFAULT_PACKS_REPO_BRANCH, DEFAULT_PACKS_REPO_NAME,
    DEFAULT_PACKS_REPO_OWNER,
};
use crate::util::token_store::hex_encode;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PackPalette {
    pub start: String,
    pub end: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PackAssistLabel {
    pub singular: String,
    pub plural: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PackGameFormat {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub characters_per_side: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_players_per_side: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_players_per_side: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PackDefaultPair {
    pub left: String,
    pub right: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left_tag: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub right_tag: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_assist: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_assist: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PackCharacter {
    pub name: String,
    pub slug: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dlc: Option<bool>,
    #[serde(default)]
    pub size_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumb_sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PackManifest {
    pub id: String,
    pub name: String,
    pub game_version: String,
    pub palette: PackPalette,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<PackGameFormat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assist_label: Option<PackAssistLabel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_pair: Option<PackDefaultPair>,
    #[serde(default)]
    pub characters: Vec<PackCharacter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assists: Vec<PackCharacter>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PackRegistryEntry {
    pub id: String,
    pub name: String,
    pub game_version: String,
    pub total_size_bytes: u64,
    pub logo_path: String,
    pub character_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assist_count: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assist_label: Option<PackAssistLabel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<PackGameFormat>,
    pub palette: PackPalette,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PackRegistry {
    pub schema_version: u32,
    pub updated_at: String,
    #[serde(default)]
    pub packs: Vec<PackRegistryEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PackDownloadState {
    pub status: String,
    pub progress: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Default for PackDownloadState {
    fn default() -> Self {
        Self {
            status: "idle".to_string(),
            progress: 0,
            error: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AvailableUpdateInfo {
    pub installed_version: String,
    pub latest_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PackIntegrityReport {
    pub pack_id: String,
    pub valid: bool,
    pub manifest_valid: bool,
    pub checked_characters: usize,
    #[serde(default)]
    pub checked_assists: usize,
    pub missing_files: Vec<String>,
    pub corrupted_files: Vec<String>,
    pub disk_size_bytes: u64,
    pub checked_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PacksStorageInfo {
    pub packs_dir: String,
    pub total_bytes: u64,
    pub packs: std::collections::BTreeMap<String, u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PacksConfig {
    pub base_url: String,
    pub owner: String,
    pub repo: String,
    pub branch: String,
}

impl Default for PacksConfig {
    fn default() -> Self {
        Self {
            base_url: DEFAULT_PACKS_REPO_BASE_URL.to_string(),
            owner: DEFAULT_PACKS_REPO_OWNER.to_string(),
            repo: DEFAULT_PACKS_REPO_NAME.to_string(),
            branch: DEFAULT_PACKS_REPO_BRANCH.to_string(),
        }
    }
}

pub fn raw_url(config: &PacksConfig, repo_path: &str) -> String {
    let clean_path = repo_path.trim_start_matches('/');
    if config.base_url.contains("github.com") {
        format!(
            "https://raw.githubusercontent.com/{}/{}/{}/{}",
            config.owner, config.repo, config.branch, clean_path
        )
    } else {
        let base = config.base_url.trim_end_matches('/');
        format!(
            "{}/{}/{}/raw/branch/{}/{}",
            base, config.owner, config.repo, config.branch, clean_path
        )
    }
}

pub fn get_registry_url(config: &PacksConfig) -> String {
    raw_url(config, "registry.json")
}

pub fn get_manifest_url(config: &PacksConfig, id: &str) -> String {
    raw_url(config, &format!("{}/manifest.json", id))
}

pub fn get_pack_logo_url(config: &PacksConfig, id: &str) -> String {
    raw_url(config, &format!("{}/logo.webp", id))
}

pub fn get_pack_hero_url(config: &PacksConfig, id: &str) -> String {
    raw_url(config, &format!("{}/hero.webp", id))
}

pub fn get_pack_header_url(config: &PacksConfig, id: &str) -> String {
    raw_url(config, &format!("{}/header.webp", id))
}

pub fn get_pack_ingame_url(config: &PacksConfig, id: &str) -> String {
    raw_url(config, &format!("{}/ingame.webp", id))
}

pub fn get_character_image_repo_url(
    config: &PacksConfig,
    id: &str,
    slug: &str,
    ext: &str,
    suffix: &str,
) -> String {
    raw_url(
        config,
        &format!("{}/characters/{}{}.{}", id, slug, suffix, ext),
    )
}

pub fn get_assist_image_repo_url(
    config: &PacksConfig,
    id: &str,
    slug: &str,
    ext: &str,
    suffix: &str,
) -> String {
    raw_url(
        config,
        &format!("{}/assists/{}{}.{}", id, slug, suffix, ext),
    )
}

pub fn sha256_hex(data: &[u8]) -> String {
    let hash = digest(&SHA256, data);
    hex_encode(hash.as_ref())
}
