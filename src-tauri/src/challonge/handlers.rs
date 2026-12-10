use serde_json::Value;

use crate::challonge::api::normalize_tournament_slug;
use crate::challonge::service::ChallongeService;
use crate::challonge::{
    BulkParticipantInput, CreateTournamentParams, UpdateParticipantParams, UpdateTournamentParams,
};
use crate::startgg::service::StartggService;
use crate::util::helpers::get_string_prop;
use crate::util::oauth::{
    create_oauth_session_response, get_oauth_session_status_response, set_manual_token_response,
};
use crate::RpcResponse;

fn require_challonge_token(service: &ChallongeService) -> Result<String, String> {
    service
        .token_store
        .get_token("challonge")
        .filter(|t| !t.trim().is_empty())
        .ok_or_else(|| "Missing Challonge API token".to_string())
}

pub async fn handle_challonge_rpc(
    service: &ChallongeService,
    startgg_service: &StartggService,
    method: &str,
    params: &Value,
) -> Option<RpcResponse> {
    let result = match method {
        "challonge:createOAuthSession" => handle_create_oauth_session(service).await,
        "challonge:getOAuthSessionStatus" => handle_get_oauth_session_status(service, params),
        "challonge:fetchRecentTournaments" => handle_fetch_recent_tournaments(service).await,
        "challonge:fetchTournamentPlayers" => {
            handle_fetch_tournament_players(service, startgg_service, params).await
        }
        "challonge:setManualToken" => handle_set_manual_token(service, params),
        "challonge:fetchMatches" => handle_fetch_matches(service, params).await,
        "challonge:reportMatch" => handle_report_match(service, params).await,
        "challonge:changeMatchState" => handle_change_match_state(service, params).await,
        "challonge:createTournament" => handle_create_tournament(service, params).await,
        "challonge:fetchTournamentDetails" => {
            handle_fetch_tournament_details(service, params).await
        }
        "challonge:updateTournament" => handle_update_tournament(service, params).await,
        "challonge:deleteTournament" => handle_delete_tournament(service, params).await,
        "challonge:changeTournamentState" => handle_change_tournament_state(service, params).await,
        "challonge:createParticipant" => {
            handle_create_participant(service, startgg_service, params).await
        }
        "challonge:bulkCreateParticipants" => {
            handle_bulk_create_participants(service, startgg_service, params).await
        }
        "challonge:updateParticipant" => {
            handle_update_participant(service, startgg_service, params).await
        }
        "challonge:checkInParticipant" => handle_check_in_participant(service, params, false).await,
        "challonge:undoCheckInParticipant" => {
            handle_check_in_participant(service, params, true).await
        }
        "challonge:clearParticipants" => handle_clear_participants(service, params).await,
        "challonge:randomizeParticipants" => handle_randomize_participants(service, params).await,
        "challonge:deleteParticipant" => handle_delete_participant(service, params).await,
        "challonge:fetchStandings" => handle_fetch_standings(service, params).await,
        "challonge:fetchStations" => handle_fetch_stations(service, params).await,
        "challonge:assignStation" => handle_assign_station(service, params).await,
        "challonge:createStation" => handle_create_station(service, params).await,
        "challonge:deleteStation" => handle_delete_station(service, params).await,
        "challonge:searchParticipants" => handle_search_participants(service, params).await,
        _ => return None,
    };

    Some(match result {
        Ok(data) => RpcResponse::success(data),
        Err(message) => RpcResponse::error(message),
    })
}

pub async fn handle_create_oauth_session(service: &ChallongeService) -> Result<Value, String> {
    create_oauth_session_response(
        &service.oauth_server,
        &service.api_client.http_client,
        "challonge",
        service.oauth_mode(),
    )
    .await
}

pub fn handle_get_oauth_session_status(
    service: &ChallongeService,
    params: &Value,
) -> Result<Value, String> {
    let response = get_oauth_session_status_response(
        &service.oauth_server,
        &service.token_store,
        "challonge",
        params,
    )?;
    if response.get("status").and_then(Value::as_str) == Some("completed") {
        service.request_cache.invalidate("challonge:");
    }
    Ok(response)
}

pub async fn handle_fetch_recent_tournaments(service: &ChallongeService) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let tournaments = service.fetch_recent_tournaments(&token).await?;
    serde_json::to_value(tournaments).map_err(|e| e.to_string())
}

pub async fn handle_fetch_tournament_players(
    service: &ChallongeService,
    startgg_service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let slug = normalize_tournament_slug(&get_string_prop(params, "slug"));
    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }

    let mut players = service.fetch_tournament_players(&slug, &token).await?;
    startgg_service
        .enrich_players_from_my_tournaments(&mut players)
        .await;
    serde_json::to_value(players).map_err(|e| e.to_string())
}

pub fn handle_set_manual_token(
    service: &ChallongeService,
    params: &Value,
) -> Result<Value, String> {
    service.request_cache.invalidate("challonge:");
    set_manual_token_response(&service.token_store, "challonge", params)
}

pub async fn handle_fetch_matches(
    service: &ChallongeService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let slug = normalize_tournament_slug(&get_string_prop(params, "slug"));
    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }

    let matches = service.fetch_matches(&slug, &token).await?;
    serde_json::to_value(matches).map_err(|e| e.to_string())
}

pub async fn handle_report_match(
    service: &ChallongeService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let slug = normalize_tournament_slug(&get_string_prop(params, "slug"));
    let match_id = get_string_prop(params, "matchId");
    let winner_id = get_string_prop(params, "winnerId");
    let scores_csv = get_string_prop(params, "scoresCsv");
    let player1_id = get_string_prop(params, "player1Id");
    let player2_id = get_string_prop(params, "player2Id");

    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }
    if match_id.is_empty() {
        return Err("Missing match ID".to_string());
    }
    if winner_id.is_empty() {
        return Err("Missing winner ID".to_string());
    }

    let p1_opt = (!player1_id.is_empty()).then_some(player1_id.as_str());
    let p2_opt = (!player2_id.is_empty()).then_some(player2_id.as_str());

    service
        .report_match(
            &slug,
            &match_id,
            &winner_id,
            &scores_csv,
            p1_opt,
            p2_opt,
            &token,
        )
        .await
}

pub async fn handle_change_match_state(
    service: &ChallongeService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let slug = normalize_tournament_slug(&get_string_prop(params, "slug"));
    let match_id = get_string_prop(params, "matchId");
    let action = get_string_prop(params, "action");

    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }
    if match_id.is_empty() {
        return Err("Missing match ID".to_string());
    }
    if !matches!(
        action.as_str(),
        "reopen" | "mark_underway" | "unmark_underway" | "mark_as_underway" | "unmark_as_underway"
    ) {
        return Err("Invalid match action".to_string());
    }

    service
        .change_match_state(&slug, &match_id, &action, &token)
        .await
}

pub async fn handle_create_tournament(
    service: &ChallongeService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;

    let Some(obj) = params.as_object() else {
        return Err("Tournament name is required".to_string());
    };
    let name = obj
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if name.is_empty() {
        return Err("Tournament name is required".to_string());
    }
    let create_params = CreateTournamentParams {
        name: name.to_string(),
        url: obj
            .get("url")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        tournament_type: obj
            .get("tournamentType")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        game_name: obj
            .get("gameName")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        description: obj
            .get("description")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        open_signup: obj.get("openSignup").and_then(Value::as_bool),
        check_in_duration: extract_seed(obj.get("checkInDuration")),
        hold_third_place_match: obj.get("holdThirdPlaceMatch").and_then(Value::as_bool),
        grand_finals_modifier: obj
            .get("grandFinalsModifier")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
    };

    let tournament = service.create_tournament(&create_params, &token).await?;
    serde_json::to_value(tournament).map_err(|e| e.to_string())
}

pub async fn handle_change_tournament_state(
    service: &ChallongeService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let slug = normalize_tournament_slug(&get_string_prop(params, "slug"));
    let action = get_string_prop(params, "action");

    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }
    if !matches!(
        action.as_str(),
        "start"
            | "finalize"
            | "reset"
            | "process_check_in"
            | "abort_check_in"
            | "open_for_predictions"
    ) {
        return Err("Invalid tournament state action".to_string());
    }

    service
        .change_tournament_state(&slug, &action, &token)
        .await
}

fn extract_seed(val: Option<&Value>) -> Option<i64> {
    let v = val?;
    v.as_i64()
        .or_else(|| v.as_f64().filter(|f| f.is_finite()).map(|f| f as i64))
}

pub async fn handle_create_participant(
    service: &ChallongeService,
    startgg_service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let slug = normalize_tournament_slug(&get_string_prop(params, "slug"));
    let name = get_string_prop(params, "name");
    let seed = extract_seed(params.get("seed"));
    let misc = params
        .get("misc")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string());

    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }
    if name.is_empty() {
        return Err("Participant name is required".to_string());
    }

    let input = BulkParticipantInput { name, seed, misc };
    let mut players = service.create_participant(&slug, &input, &token).await?;
    startgg_service
        .enrich_players_from_my_tournaments(&mut players)
        .await;
    serde_json::to_value(players).map_err(|e| e.to_string())
}

pub async fn handle_bulk_create_participants(
    service: &ChallongeService,
    startgg_service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let slug = normalize_tournament_slug(&get_string_prop(params, "slug"));

    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }

    let participants_raw = params
        .get("participants")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let participants: Vec<BulkParticipantInput> = participants_raw
        .iter()
        .filter_map(|item| {
            let obj = item.as_object()?;
            let name = obj
                .get("name")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_string())?;
            let seed = extract_seed(obj.get("seed"));
            let misc = obj
                .get("misc")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_string());
            Some(BulkParticipantInput { name, seed, misc })
        })
        .collect();

    if participants.is_empty() {
        return Err("No participants provided".to_string());
    }

    let mut players = service
        .bulk_create_participants(&slug, &participants, &token)
        .await?;
    startgg_service
        .enrich_players_from_my_tournaments(&mut players)
        .await;
    serde_json::to_value(players).map_err(|e| e.to_string())
}

pub async fn handle_randomize_participants(
    service: &ChallongeService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let slug = normalize_tournament_slug(&get_string_prop(params, "slug"));
    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }

    let players = service.randomize_participants(&slug, &token).await?;
    serde_json::to_value(players).map_err(|e| e.to_string())
}

pub async fn handle_delete_participant(
    service: &ChallongeService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let slug = normalize_tournament_slug(&get_string_prop(params, "slug"));
    let participant_id = get_string_prop(params, "participantId");

    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }
    if participant_id.is_empty() {
        return Err("Missing participant ID".to_string());
    }

    let players = service
        .delete_participant(&slug, &participant_id, &token)
        .await?;
    serde_json::to_value(players).map_err(|e| e.to_string())
}

pub async fn handle_fetch_stations(
    service: &ChallongeService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let slug = normalize_tournament_slug(&get_string_prop(params, "slug"));
    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }

    let stations = service.fetch_stations(&slug, &token).await?;
    serde_json::to_value(stations).map_err(|e| e.to_string())
}

pub async fn handle_assign_station(
    service: &ChallongeService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let slug = normalize_tournament_slug(&get_string_prop(params, "slug"));
    let match_id = get_string_prop(params, "matchId");
    let station_name = params
        .get("stationName")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }
    if match_id.is_empty() {
        return Err("Missing match ID".to_string());
    }

    let stations = service
        .assign_station(&slug, &match_id, station_name, &token)
        .await?;
    serde_json::to_value(stations).map_err(|e| e.to_string())
}

pub async fn handle_fetch_tournament_details(
    service: &ChallongeService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let slug = normalize_tournament_slug(&get_string_prop(params, "slug"));
    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }

    let details = service.fetch_tournament_details(&slug, &token).await?;
    serde_json::to_value(details).map_err(|e| e.to_string())
}

pub async fn handle_update_tournament(
    service: &ChallongeService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let slug = normalize_tournament_slug(&get_string_prop(params, "slug"));
    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }

    let obj = params
        .as_object()
        .ok_or_else(|| "Invalid parameters".to_string())?;
    let update = UpdateTournamentParams {
        name: obj.get("name").and_then(Value::as_str).map(String::from),
        url: obj.get("url").and_then(Value::as_str).map(String::from),
        tournament_type: obj
            .get("tournamentType")
            .and_then(Value::as_str)
            .map(String::from),
        game_name: obj
            .get("gameName")
            .and_then(Value::as_str)
            .map(String::from),
        description: obj
            .get("description")
            .and_then(Value::as_str)
            .map(String::from),
        open_signup: obj.get("openSignup").and_then(Value::as_bool),
        check_in_duration: extract_seed(obj.get("checkInDuration")),
        hold_third_place_match: obj.get("holdThirdPlaceMatch").and_then(Value::as_bool),
        grand_finals_modifier: obj
            .get("grandFinalsModifier")
            .and_then(Value::as_str)
            .map(String::from),
    };

    let updated = service.update_tournament(&slug, &update, &token).await?;
    serde_json::to_value(updated).map_err(|e| e.to_string())
}

pub async fn handle_delete_tournament(
    service: &ChallongeService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let slug = normalize_tournament_slug(&get_string_prop(params, "slug"));
    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }

    service.delete_tournament(&slug, &token).await
}

pub async fn handle_update_participant(
    service: &ChallongeService,
    startgg_service: &StartggService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let slug = normalize_tournament_slug(&get_string_prop(params, "slug"));
    let participant_id = get_string_prop(params, "participantId");
    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }
    if participant_id.is_empty() {
        return Err("Missing participant ID".to_string());
    }

    let update = UpdateParticipantParams {
        name: params.get("name").and_then(Value::as_str).map(String::from),
        seed: extract_seed(params.get("seed")),
        misc: params.get("misc").and_then(Value::as_str).map(String::from),
    };

    let mut players = service
        .update_participant(&slug, &participant_id, &update, &token)
        .await?;
    startgg_service
        .enrich_players_from_my_tournaments(&mut players)
        .await;
    serde_json::to_value(players).map_err(|e| e.to_string())
}

pub async fn handle_check_in_participant(
    service: &ChallongeService,
    params: &Value,
    undo: bool,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let slug = normalize_tournament_slug(&get_string_prop(params, "slug"));
    let participant_id = get_string_prop(params, "participantId");
    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }
    if participant_id.is_empty() {
        return Err("Missing participant ID".to_string());
    }

    let players = service
        .check_in_participant(&slug, &participant_id, undo, &token)
        .await?;
    serde_json::to_value(players).map_err(|e| e.to_string())
}

pub async fn handle_clear_participants(
    service: &ChallongeService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let slug = normalize_tournament_slug(&get_string_prop(params, "slug"));
    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }

    let players = service.clear_participants(&slug, &token).await?;
    serde_json::to_value(players).map_err(|e| e.to_string())
}

pub async fn handle_fetch_standings(
    service: &ChallongeService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let slug = normalize_tournament_slug(&get_string_prop(params, "slug"));
    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }

    let standings = service.fetch_standings(&slug, &token).await?;
    serde_json::to_value(standings).map_err(|e| e.to_string())
}

pub async fn handle_create_station(
    service: &ChallongeService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let slug = normalize_tournament_slug(&get_string_prop(params, "slug"));
    let name = get_string_prop(params, "name");
    let stream_url = params.get("streamUrl").and_then(Value::as_str);

    if slug.is_empty() {
        return Err("Missing tournament slug".to_string());
    }
    if name.is_empty() {
        return Err("Station name is required".to_string());
    }

    let stations = service
        .create_station(&slug, &name, stream_url, &token)
        .await?;
    serde_json::to_value(stations).map_err(|e| e.to_string())
}

pub async fn handle_delete_station(
    service: &ChallongeService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let slug = normalize_tournament_slug(&get_string_prop(params, "slug"));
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

pub async fn handle_search_participants(
    service: &ChallongeService,
    params: &Value,
) -> Result<Value, String> {
    let token = require_challonge_token(service)?;
    let query = get_string_prop(params, "query");
    if query.is_empty() {
        return Ok(serde_json::json!([]));
    }

    let results = service.search_participants(&query, &token).await?;
    serde_json::to_value(results).map_err(|e| e.to_string())
}
