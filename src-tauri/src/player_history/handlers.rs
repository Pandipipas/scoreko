use serde_json::{json, Value};

use crate::player_history::service::PlayerHistoryService;
use crate::player_history::{LocalSetRecordInput, PlayerProfileQuery, StandingsSnapshotInput};
use crate::util::helpers::get_string_prop;
use crate::RpcResponse;

pub async fn handle_player_history_rpc(
    service: &PlayerHistoryService,
    method: &str,
    params: &Value,
) -> Option<RpcResponse> {
    let result = match method {
        "playerHistory:getSummary" => {
            Ok(serde_json::to_value(service.get_summary()).unwrap_or(Value::Null))
        }
        "playerHistory:getPlayerProfile" => handle_get_player_profile(service, params),
        "playerHistory:syncTournaments" => handle_sync_tournaments(service, params).await,
        "playerHistory:recordLocalSet" => handle_record_local_set(service, params).await,
        "playerHistory:removeLocalSet" => handle_remove_local_set(service, params).await,
        "playerHistory:recordStandingsSnapshot" => {
            handle_record_standings_snapshot(service, params).await
        }
        "playerHistory:clearCache" => handle_clear_cache(service).await,
        _ => return None,
    };

    Some(match result {
        Ok(data) => RpcResponse::success(data),
        Err(message) => RpcResponse::error(message),
    })
}

fn handle_get_player_profile(
    service: &PlayerHistoryService,
    params: &Value,
) -> Result<Value, String> {
    let query: PlayerProfileQuery = serde_json::from_value(params.clone()).unwrap_or_default();
    let profile = service.get_player_profile(&query);
    serde_json::to_value(profile).map_err(|e| e.to_string())
}

async fn handle_sync_tournaments(
    service: &PlayerHistoryService,
    params: &Value,
) -> Result<Value, String> {
    let raw_provider = get_string_prop(params, "provider");
    let provider = match raw_provider.to_ascii_lowercase().as_str() {
        "startgg" => "startgg",
        "challonge" => "challonge",
        _ => "all",
    };
    let force = params
        .get("force")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let max_tournaments = params
        .get("maxTournaments")
        .and_then(Value::as_u64)
        .map(|v| v as usize);

    let res = service
        .sync_tournaments(provider, force, max_tournaments)
        .await?;
    serde_json::to_value(res).map_err(|e| e.to_string())
}

async fn handle_record_local_set(
    service: &PlayerHistoryService,
    params: &Value,
) -> Result<Value, String> {
    let input: LocalSetRecordInput = serde_json::from_value(params.clone())
        .map_err(|e| format!("Invalid set payload: {}", e))?;
    service.record_local_set(input).await?;
    Ok(json!({ "success": true }))
}

async fn handle_remove_local_set(
    service: &PlayerHistoryService,
    params: &Value,
) -> Result<Value, String> {
    let provider = get_string_prop(params, "provider");
    let tournament_slug = get_string_prop(params, "tournamentSlug");
    let event_id = get_string_prop(params, "eventId");
    let set_id = get_string_prop(params, "setId");
    if provider.is_empty() || tournament_slug.is_empty() || set_id.is_empty() {
        return Err("Missing provider, tournamentSlug, or setId".to_string());
    }
    let event_opt = (!event_id.is_empty()).then_some(event_id.as_str());
    service
        .remove_local_set(&provider, &tournament_slug, event_opt, &set_id)
        .await?;
    Ok(json!({ "success": true }))
}

async fn handle_record_standings_snapshot(
    service: &PlayerHistoryService,
    params: &Value,
) -> Result<Value, String> {
    let input: StandingsSnapshotInput = serde_json::from_value(params.clone())
        .map_err(|e| format!("Invalid standings payload: {}", e))?;
    service.record_standings_snapshot(input).await?;
    Ok(json!({ "success": true }))
}

async fn handle_clear_cache(service: &PlayerHistoryService) -> Result<Value, String> {
    service.clear_cache().await?;
    Ok(json!({ "success": true }))
}
