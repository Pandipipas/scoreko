use serde_json::Value;

use crate::startgg::service::StartggService;
use crate::startgg::UpdateSeedMappingInput;
use crate::util::helpers::get_string_prop;
use crate::util::oauth::{
    create_oauth_session_response, get_oauth_session_status_response, set_manual_token_response,
};
use crate::RpcResponse;

fn require_startgg_token(service: &StartggService) -> Result<String, String> {
    service
        .token_store
        .get_token("startgg")
        .filter(|t| !t.trim().is_empty())
        .ok_or_else(|| "Missing start.gg API token".to_string())
}

pub async fn handle_startgg_rpc(
    service: &StartggService,
    method: &str,
    params: &Value,
) -> Option<RpcResponse> {
    let result = match method {
        "startgg:createOAuthSession" => handle_create_oauth_session(service).await,
        "startgg:getOAuthSessionStatus" => handle_get_oauth_session_status(service, params),
        "startgg:fetchRecentTournaments" => handle_fetch_recent_tournaments(service).await,
        "startgg:fetchTournamentPlayers" => handle_fetch_tournament_players(service, params).await,
        "startgg:setManualToken" => handle_set_manual_token(service, params),
        "startgg:fetchEvents" => handle_fetch_events(service, params).await,
        "startgg:fetchPhases" => handle_fetch_phases(service, params).await,
        "startgg:fetchGroups" => handle_fetch_groups(service, params).await,
        "startgg:fetchSets" => handle_fetch_sets(service, params).await,
        "startgg:reportSet" => handle_report_set(service, params).await,
        "startgg:fetchStreamQueue" => handle_fetch_stream_queue(service, params).await,
        "startgg:fetchStandings" => handle_fetch_standings(service, params).await,
        "startgg:resetSet" => handle_reset_set(service, params).await,
        "startgg:markSetInProgress" => handle_mark_set_in_progress(service, params).await,
        "startgg:markSetCalled" => handle_mark_set_called(service, params).await,
        "startgg:fetchTournamentDetails" => handle_fetch_tournament_details(service, params).await,
        "startgg:assignStream" => handle_assign_stream(service, params).await,
        "startgg:fetchPhaseSeeds" => handle_fetch_phase_seeds(service, params).await,
        "startgg:updatePhaseSeeding" => handle_update_phase_seeding(service, params).await,
        "startgg:fetchStations" => handle_fetch_stations(service, params).await,
        "startgg:assignStation" => handle_assign_station(service, params).await,
        "startgg:createStation" => handle_create_station(service, params).await,
        "startgg:deleteStation" => handle_delete_station(service, params).await,
        "startgg:lookupProfile" => handle_lookup_profile(service, params).await,
        "startgg:searchParticipants" => handle_search_participants(service, params).await,
        _ => return None,
    };

    Some(match result {
        Ok(data) => RpcResponse::success(data),
        Err(message) => RpcResponse::error(message),
    })
}

pub async fn handle_create_oauth_session(service: &StartggService) -> Result<Value, String> {
    create_oauth_session_response(
        &service.oauth_server,
        &service.api_client.http_client,
        "startgg",
        service.oauth_mode(),
    )
    .await
}

pub fn handle_get_oauth_session_status(
    service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    get_oauth_session_status_response(
        &service.oauth_server,
        &service.token_store,
        "startgg",
        params,
    )
}

pub async fn handle_fetch_recent_tournaments(service: &StartggService) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let tournaments = service.fetch_recent_tournaments(&token).await?;
    serde_json::to_value(tournaments).map_err(|e| e.to_string())
}

pub async fn handle_fetch_tournament_players(
    service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let slug = get_string_prop(params, "slug");
    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }

    let players = service.fetch_tournament_players(&slug, &token).await?;
    serde_json::to_value(players).map_err(|e| e.to_string())
}

pub fn handle_set_manual_token(service: &StartggService, params: &Value) -> Result<Value, String> {
    service.request_cache.invalidate("startgg:");
    set_manual_token_response(&service.token_store, "startgg", params)
}

pub async fn handle_fetch_events(
    service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let slug = get_string_prop(params, "slug");
    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }

    let events = service.fetch_events(&slug, &token).await?;
    serde_json::to_value(events).map_err(|e| e.to_string())
}

pub async fn handle_fetch_phases(
    service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let event_id = get_string_prop(params, "eventId");
    if event_id.is_empty() {
        return Err("Missing event ID".to_string());
    }

    let phases = service.fetch_phases(&event_id, &token).await?;
    serde_json::to_value(phases).map_err(|e| e.to_string())
}

pub async fn handle_fetch_groups(
    service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let phase_id = get_string_prop(params, "phaseId");
    if phase_id.is_empty() {
        return Err("Missing phase ID".to_string());
    }

    let groups = service.fetch_groups(&phase_id, &token).await?;
    serde_json::to_value(groups).map_err(|e| e.to_string())
}

pub async fn handle_fetch_sets(service: &StartggService, params: &Value) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let phase_group_id = get_string_prop(params, "phaseGroupId");
    if phase_group_id.is_empty() {
        return Err("Missing phase group ID".to_string());
    }

    let sets = service.fetch_sets(&phase_group_id, &token).await?;
    serde_json::to_value(sets).map_err(|e| e.to_string())
}

pub async fn handle_report_set(service: &StartggService, params: &Value) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let set_id = get_string_prop(params, "setId");
    let winner_participant_id = get_string_prop(params, "winnerId");
    let scores_csv = get_string_prop(params, "scoresCsv");
    let is_dq = params
        .get("isDq")
        .or_else(|| params.get("isDQ"))
        .and_then(Value::as_bool)
        .unwrap_or(false);

    if set_id.is_empty() {
        return Err("Missing set ID".to_string());
    }
    if winner_participant_id.is_empty() {
        return Err("Missing winner ID".to_string());
    }

    service
        .report_set(&set_id, &winner_participant_id, &scores_csv, is_dq, &token)
        .await
}

pub async fn handle_fetch_stream_queue(
    service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let slug = get_string_prop(params, "slug");
    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }

    let queue = service.fetch_stream_queue(&slug, &token).await?;
    serde_json::to_value(queue).map_err(|e| e.to_string())
}

pub async fn handle_fetch_standings(
    service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let event_id = get_string_prop(params, "eventId");
    if event_id.is_empty() {
        return Err("Missing event ID".to_string());
    }

    let standings = service.fetch_event_standings(&event_id, &token).await?;
    serde_json::to_value(standings).map_err(|e| e.to_string())
}

pub async fn handle_reset_set(service: &StartggService, params: &Value) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let set_id = get_string_prop(params, "setId");
    if set_id.is_empty() {
        return Err("Missing set ID".to_string());
    }

    service.reset_set(&set_id, &token).await
}

pub async fn handle_mark_set_in_progress(
    service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let set_id = get_string_prop(params, "setId");
    if set_id.is_empty() {
        return Err("Missing set ID".to_string());
    }

    service.mark_set_in_progress(&set_id, &token).await
}

pub async fn handle_fetch_stations(
    service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let slug = get_string_prop(params, "slug");
    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }

    let stations = service.fetch_stations(&slug, &token).await?;
    serde_json::to_value(stations).map_err(|e| e.to_string())
}

pub async fn handle_assign_station(
    service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let set_id = get_string_prop(params, "setId");
    let station_id = get_string_prop(params, "stationId");

    if set_id.is_empty() {
        return Err("Missing set ID".to_string());
    }
    if station_id.is_empty() {
        return Err("Missing station ID".to_string());
    }

    service.assign_station(&set_id, &station_id, &token).await
}

pub async fn handle_mark_set_called(
    service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let set_id = get_string_prop(params, "setId");
    if set_id.is_empty() {
        return Err("Missing set ID".to_string());
    }

    service.mark_set_called(&set_id, &token).await
}

pub async fn handle_fetch_tournament_details(
    service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let slug = get_string_prop(params, "slug");
    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }

    let details = service.fetch_tournament_details(&slug, &token).await?;
    serde_json::to_value(details).map_err(|e| e.to_string())
}

pub async fn handle_assign_stream(
    service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let set_id = get_string_prop(params, "setId");
    let stream_id = get_string_prop(params, "streamId");

    if set_id.is_empty() {
        return Err("Missing set ID".to_string());
    }
    if stream_id.is_empty() {
        return Err("Missing stream ID".to_string());
    }

    service.assign_stream(&set_id, &stream_id, &token).await
}

pub async fn handle_fetch_phase_seeds(
    service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let phase_id = get_string_prop(params, "phaseId");
    if phase_id.is_empty() {
        return Err("Missing phase ID".to_string());
    }

    let seeds = service.fetch_phase_seeds(&phase_id, &token).await?;
    serde_json::to_value(seeds).map_err(|e| e.to_string())
}

pub async fn handle_update_phase_seeding(
    service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let phase_id = get_string_prop(params, "phaseId");
    if phase_id.is_empty() {
        return Err("Missing phase ID".to_string());
    }

    let raw_mapping = params
        .get("seedMapping")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let seed_mapping: Vec<UpdateSeedMappingInput> = raw_mapping
        .iter()
        .filter_map(|item| {
            let obj = item.as_object()?;
            let seed_id = obj
                .get("seedId")
                .map(|v| match v {
                    Value::String(s) => s.trim().to_string(),
                    Value::Number(n) => n.to_string(),
                    _ => String::new(),
                })
                .filter(|s| !s.is_empty())?;
            let seed_num = obj
                .get("seedNum")
                .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)))?;
            Some(UpdateSeedMappingInput { seed_id, seed_num })
        })
        .collect();

    if seed_mapping.is_empty() {
        return Err("Missing seed mapping".to_string());
    }

    service
        .update_phase_seeding(&phase_id, &seed_mapping, &token)
        .await
}

pub async fn handle_create_station(
    service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let slug = get_string_prop(params, "slug");
    let tournament_id = get_string_prop(params, "tournamentId");
    let number = params
        .get("number")
        .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)))
        .ok_or_else(|| "Valid station number is required".to_string())?;

    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }
    if number <= 0 {
        return Err("Station number must be positive".to_string());
    }

    let tid_opt = (!tournament_id.is_empty()).then_some(tournament_id.as_str());
    let stations = service
        .create_station(&slug, tid_opt, number, &token)
        .await?;
    serde_json::to_value(stations).map_err(|e| e.to_string())
}

pub async fn handle_delete_station(
    service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let slug = get_string_prop(params, "slug");
    let station_id = get_string_prop(params, "stationId");

    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }
    if station_id.is_empty() {
        return Err("Missing station ID".to_string());
    }

    let stations = service.delete_station(&slug, &station_id, &token).await?;
    serde_json::to_value(stations).map_err(|e| e.to_string())
}

pub async fn handle_lookup_profile(
    service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let query = get_string_prop(params, "query");
    if query.is_empty() {
        return Err("Missing start.gg profile URL, slug, or ID".to_string());
    }

    let profile = service.lookup_profile(&query, &token).await?;
    serde_json::to_value(profile).map_err(|e| e.to_string())
}

pub async fn handle_search_participants(
    service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_startgg_token(service)?;
    let query = get_string_prop(params, "query");
    if query.is_empty() {
        return Ok(serde_json::json!([]));
    }

    let results = service.search_participants(&query, &token).await?;
    serde_json::to_value(results).map_err(|e| e.to_string())
}
