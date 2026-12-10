use std::collections::BTreeMap;

use serde_json::{json, Value};
use tracing::error;

use crate::packs::registry::check_for_updates;
use crate::packs::service::{PackDownloadMode, PacksService};
use crate::packs::validation::validate_pack_id_in_dir;
use crate::packs::{
    get_manifest_url, get_registry_url, PackDownloadState, PackManifest, PackRegistry,
};
use crate::RpcResponse;

fn extract_pack_id(params: &Value) -> Option<&str> {
    match params {
        Value::String(s) => Some(s.as_str()),
        Value::Object(map) => map
            .get("packId")
            .or_else(|| map.get("id"))
            .and_then(Value::as_str),
        _ => None,
    }
}

fn validate_non_empty_pack_id<'a>(
    params: &'a Value,
    service: &PacksService,
    method_name: &str,
) -> Result<&'a str, String> {
    let Some(pack_id) = extract_pack_id(params) else {
        return Err(format!("{} requires a valid non-empty packId", method_name));
    };

    if pack_id.is_empty() || !validate_pack_id_in_dir(pack_id, &service.packs_dir) {
        return Err(format!("{} requires a valid non-empty packId", method_name));
    }

    Ok(pack_id)
}

pub async fn handle_pack_rpc(
    service: &PacksService,
    method: &str,
    params: &Value,
) -> Option<RpcResponse> {
    let result = match method {
        "fetchPackRegistry" => handle_fetch_pack_registry(service).await,
        "downloadPack" => handle_download_pack(service, params).await,
        "cancelPackDownload" => handle_cancel_pack_download(service, params),
        "uninstallPack" => handle_uninstall_pack(service, params).await,
        "updatePack" => handle_update_pack(service, params).await,
        "repairPack" => handle_repair_pack(service, params).await,
        "verifyPackIntegrity" => handle_verify_pack_integrity(service, params).await,
        "verifyAllPacks" => handle_verify_all_packs(service).await,
        "getPacksStorageInfo" => handle_get_packs_storage_info(service).await,
        "readLocalManifest" => handle_read_local_manifest(service, params).await,
        "getPackManifest" => handle_get_pack_manifest(service, params).await,
        "getRemotePackManifest" => handle_get_remote_pack_manifest(service, params).await,
        _ => return None,
    };

    Some(match result {
        Ok(data) => RpcResponse::success(data),
        Err(message) => RpcResponse::error(message),
    })
}

pub async fn handle_fetch_pack_registry(service: &PacksService) -> Result<Value, String> {
    let config = service.packs_config();
    let registry_url = get_registry_url(&config);

    let res: Result<PackRegistry, String> = async {
        let (status, bytes) = service
            .http_client
            .get_raw(&registry_url, None)
            .await
            .map_err(|e| {
                error!("HTTP error fetching registry: {}", e);
                "Failed to fetch pack registry".to_string()
            })?;

        if !status.is_success() {
            return Err(format!("HTTP {}", status.as_u16()));
        }

        serde_json::from_slice::<PackRegistry>(&bytes).map_err(|e| {
            error!("Invalid registry JSON payload: {}", e);
            "Invalid pack registry format".to_string()
        })
    }
    .await;

    match res {
        Ok(registry) => {
            let val = serde_json::to_value(&registry).map_err(|e| {
                error!("Failed to serialize registry: {}", e);
                "Failed to process pack registry".to_string()
            })?;
            let _ = service.replicants.set("packRegistry", val.clone());
            check_for_updates(&service.replicants, &service.packs_dir).await;
            Ok(val)
        }
        Err(message) => {
            error!("Failed to fetch registry: {}", message);
            Err(message)
        }
    }
}

fn ensure_pack_not_busy(
    service: &PacksService,
    pack_id: &str,
    operation: &str,
) -> Result<(), String> {
    let download_states = service
        .replicants
        .get_typed::<BTreeMap<String, PackDownloadState>>("downloadStates")
        .unwrap_or_default();
    if download_states
        .get(pack_id)
        .map(|s| s.status == "downloading" || s.status == "fetching-manifest")
        .unwrap_or(false)
    {
        return Err(format!(
            "Pack \"{}\" {} already in progress",
            pack_id, operation
        ));
    }
    Ok(())
}

pub async fn handle_download_pack(service: &PacksService, params: &Value) -> Result<Value, String> {
    let pack_id = validate_non_empty_pack_id(params, service, "downloadPack")?;

    let installed = service
        .replicants
        .get_typed::<Vec<String>>("installedPacks")
        .unwrap_or_default();
    if installed.iter().any(|id| id == pack_id) {
        return Ok(json!({ "alreadyInstalled": true }));
    }

    ensure_pack_not_busy(service, pack_id, "download")?;
    service.perform_pack_download(pack_id, false).await
}

pub fn handle_cancel_pack_download(
    service: &PacksService,
    params: &Value,
) -> Result<Value, String> {
    let pack_id = validate_non_empty_pack_id(params, service, "cancelPackDownload")?;

    if service.perform_cancel_pack_download(pack_id) {
        Ok(Value::Null)
    } else {
        Err(format!("No active download for pack \"{}\"", pack_id))
    }
}

pub async fn handle_uninstall_pack(
    service: &PacksService,
    params: &Value,
) -> Result<Value, String> {
    let pack_id = validate_non_empty_pack_id(params, service, "uninstallPack")?;

    match service.perform_pack_uninstall(pack_id).await {
        Ok(()) => Ok(Value::Null),
        Err(message) => {
            error!("Failed to uninstall '{}': {}", pack_id, message);
            Err(message)
        }
    }
}

pub async fn handle_update_pack(service: &PacksService, params: &Value) -> Result<Value, String> {
    let pack_id = validate_non_empty_pack_id(params, service, "updatePack")?;

    let installed = service
        .replicants
        .get_typed::<Vec<String>>("installedPacks")
        .unwrap_or_default();
    if !installed.iter().any(|id| id == pack_id) {
        return Err(format!("Pack \"{}\" is not installed", pack_id));
    }

    ensure_pack_not_busy(service, pack_id, "update")?;

    service
        .perform_pack_download_with_mode(pack_id, PackDownloadMode::Update)
        .await
}

pub async fn handle_repair_pack(service: &PacksService, params: &Value) -> Result<Value, String> {
    let pack_id = validate_non_empty_pack_id(params, service, "repairPack")?;
    ensure_pack_not_busy(service, pack_id, "download")?;
    service.perform_pack_repair(pack_id).await
}

pub async fn handle_verify_pack_integrity(
    service: &PacksService,
    params: &Value,
) -> Result<Value, String> {
    let pack_id = validate_non_empty_pack_id(params, service, "verifyPackIntegrity")?;
    let report = service.verify_pack(pack_id).await;
    serde_json::to_value(report).map_err(|e| format!("Failed to serialize integrity report: {}", e))
}

pub async fn handle_verify_all_packs(service: &PacksService) -> Result<Value, String> {
    let reports = service.verify_all_packs().await;
    serde_json::to_value(reports)
        .map_err(|e| format!("Failed to serialize integrity reports: {}", e))
}

pub async fn handle_get_packs_storage_info(service: &PacksService) -> Result<Value, String> {
    let info = service.get_storage_info().await;
    serde_json::to_value(info).map_err(|e| format!("Failed to serialize storage info: {}", e))
}

pub async fn handle_read_local_manifest(
    service: &PacksService,
    params: &Value,
) -> Result<Value, String> {
    let pack_id = validate_non_empty_pack_id(params, service, "readLocalManifest")?;
    let manifest_path = service.packs_dir.join(pack_id).join("manifest.json");

    let raw = tokio::fs::read_to_string(&manifest_path)
        .await
        .map_err(|e| {
            error!("Cannot read local manifest file for '{}': {}", pack_id, e);
            format!("Cannot read manifest for \"{}\"", pack_id)
        })?;
    let manifest: PackManifest = serde_json::from_str(&raw).map_err(|e| {
        error!("Invalid local manifest JSON for '{}': {}", pack_id, e);
        format!("Cannot read manifest for \"{}\"", pack_id)
    })?;

    serde_json::to_value(manifest).map_err(|e| {
        error!("Cannot serialize local manifest for '{}': {}", pack_id, e);
        format!("Cannot read manifest for \"{}\"", pack_id)
    })
}

async fn fetch_remote_manifest_json(
    service: &PacksService,
    pack_id: &str,
) -> Result<Value, String> {
    let config = service.packs_config();
    let manifest_url = get_manifest_url(&config, pack_id);
    let (status, bytes) = service
        .http_client
        .get_raw(&manifest_url, None)
        .await
        .map_err(|e| {
            error!("HTTP error fetching manifest for '{}': {}", pack_id, e);
            "Failed to fetch pack manifest".to_string()
        })?;
    if !status.is_success() {
        return Err(format!("HTTP {}", status.as_u16()));
    }
    let manifest: PackManifest = serde_json::from_slice(&bytes).map_err(|e| {
        error!("Invalid remote manifest JSON for '{}': {}", pack_id, e);
        "Invalid pack manifest format".to_string()
    })?;
    serde_json::to_value(manifest).map_err(|e| {
        error!("Cannot serialize remote manifest for '{}': {}", pack_id, e);
        "Failed to process pack manifest".to_string()
    })
}

pub async fn handle_get_pack_manifest(
    service: &PacksService,
    params: &Value,
) -> Result<Value, String> {
    let pack_id = validate_non_empty_pack_id(params, service, "getPackManifest")?;
    let manifest_path = service.packs_dir.join(pack_id).join("manifest.json");

    if let Ok(raw) = tokio::fs::read_to_string(&manifest_path).await {
        if let Ok(manifest) = serde_json::from_str::<PackManifest>(&raw) {
            if let Ok(val) = serde_json::to_value(manifest) {
                return Ok(val);
            }
        }
    }

    match fetch_remote_manifest_json(service, pack_id).await {
        Ok(val) => Ok(val),
        Err(message) => {
            error!(
                "Failed to fetch remote manifest for '{}': {}",
                pack_id, message
            );
            Err(message)
        }
    }
}

pub async fn handle_get_remote_pack_manifest(
    service: &PacksService,
    params: &Value,
) -> Result<Value, String> {
    let pack_id = validate_non_empty_pack_id(params, service, "getRemotePackManifest")?;
    fetch_remote_manifest_json(service, pack_id)
        .await
        .map_err(|message| {
            format!(
                "Cannot fetch remote manifest for \"{}\": {}",
                pack_id, message
            )
        })
}
