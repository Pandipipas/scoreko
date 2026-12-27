use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use anyhow::anyhow;
use serde_json::{json, Map, Value};
use tracing::warn;

use crate::challonge::api::{
    encode_uri_component, parse_history_participants, parse_history_tournaments,
    parse_imported_players, parse_match_completed_timestamps, parse_matches,
    parse_recent_tournaments, parse_scores_csv, parse_stations, parse_tournament_details,
    ChallongeApiClient, ChallongeHistoryTournament, ChallongeRequestSpec, RECENT_TOURNAMENTS_LIMIT,
};
use crate::challonge::oauth::{
    exchange_oauth_code_for_token, get_oauth_mode_with_proxy, CHALLONGE_OAUTH_TOKEN_ENDPOINT,
    OAUTH_PROXY_BASE_URL,
};
use crate::challonge::{
    BracketSet, BracketStanding, BulkParticipantInput, ChallongeStation,
    ChallongeTournamentDetails, CreateTournamentParams, ImportedPlayer, OAuthMode,
    RecentTournament, UpdateParticipantParams, UpdateTournamentParams,
};
use crate::config::BundleConfig;
use crate::replicants::ReplicantStore;
use crate::util::cache::RequestCache;
use crate::util::oauth_server::OAuthServer;
use crate::util::token_store::TokenStore;

const MAX_PARTICIPANTS_MAP_ENTRIES: usize = 500;

fn save_participants_to_map(replicants: &ReplicantStore, players: &[ImportedPlayer]) {
    if players.is_empty() {
        return;
    }

    let current_ids: HashSet<&str> = players.iter().map(|p| p.id.as_str()).collect();
    let _ = replicants.mutate("challongeParticipantsMap", |val| {
        let Some(obj) = val.as_object_mut() else {
            return;
        };
        for p in players {
            if let Ok(p_val) = serde_json::to_value(p) {
                obj.insert(p.id.clone(), p_val);
            }
        }
        if obj.len() > MAX_PARTICIPANTS_MAP_ENTRIES {
            let overflow = obj.len() - MAX_PARTICIPANTS_MAP_ENTRIES;
            // Challonge participant IDs increase over time, so dropping the lowest numeric IDs trims oldest tournaments first.
            let mut stale_keys: Vec<(u64, String)> = obj
                .keys()
                .filter(|k| !current_ids.contains(k.as_str()))
                .map(|k| (k.parse::<u64>().unwrap_or(0), k.clone()))
                .collect();
            stale_keys.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
            for (_, key) in stale_keys.into_iter().take(overflow) {
                obj.remove(&key);
            }
        }
    });
}

pub struct ChallongeService {
    pub replicants: Arc<ReplicantStore>,
    pub bundle_config: Arc<BundleConfig>,
    pub token_store: Arc<TokenStore>,
    pub oauth_server: Arc<OAuthServer>,
    pub api_client: ChallongeApiClient,
    pub request_cache: Arc<RequestCache>,
    pub proxy_base_url: String,
    pub token_endpoint: String,
}

impl ChallongeService {
    pub fn new(
        replicants: Arc<ReplicantStore>,
        bundle_config: Arc<BundleConfig>,
        token_store: Arc<TokenStore>,
        oauth_server: Arc<OAuthServer>,
    ) -> Self {
        let service = Self {
            replicants,
            bundle_config,
            token_store,
            oauth_server,
            api_client: ChallongeApiClient::new(),
            request_cache: Arc::new(RequestCache::new(5 * 60 * 1000, 100)),
            proxy_base_url: crate::config::resolve_oauth_proxy_base_url(OAUTH_PROXY_BASE_URL),
            token_endpoint: CHALLONGE_OAUTH_TOKEN_ENDPOINT.to_string(),
        };
        service.configure_oauth_exchange();
        service
    }

    pub fn with_api_client(mut self, api_client: ChallongeApiClient) -> Self {
        self.api_client = api_client;
        self.configure_oauth_exchange();
        self
    }

    pub fn with_proxy_base_url(mut self, proxy_base_url: impl Into<String>) -> Self {
        self.proxy_base_url = proxy_base_url.into();
        self.configure_oauth_exchange();
        self
    }

    fn configure_oauth_exchange(&self) {
        let http_client = self.api_client.http_client.clone();
        let bundle_config = self.bundle_config.clone();
        let proxy_base_url = self.proxy_base_url.clone();
        let token_endpoint = self.token_endpoint.clone();

        self.oauth_server
            .set_exchange_token_fn(Arc::new(move |code, redirect_uri, _cfg| {
                let http_client = http_client.clone();
                let mode = get_oauth_mode_with_proxy(&bundle_config, &proxy_base_url);
                let token_endpoint = token_endpoint.clone();
                Box::pin(async move {
                    exchange_oauth_code_for_token(
                        &http_client,
                        &mode,
                        &token_endpoint,
                        &code,
                        &redirect_uri,
                    )
                    .await
                })
            }));
    }

    pub fn oauth_mode(&self) -> OAuthMode {
        get_oauth_mode_with_proxy(&self.bundle_config, &self.proxy_base_url)
    }

    pub async fn initialize(&self) {
        crate::util::oauth::warm_oauth_proxy(
            "challonge",
            "challonge",
            &self.api_client.http_client,
            self.oauth_mode(),
        );
    }

    pub async fn fetch_recent_tournaments(
        &self,
        token: &str,
    ) -> Result<Vec<RecentTournament>, String> {
        let api_client = self.api_client.clone();
        let token_owned = token.to_string();

        self.request_cache
            .wrap("challonge:tournaments", 5 * 60 * 1000, move || async move {
                let raw = api_client
                    .request_challonge("/tournaments.json", &token_owned, "GET", None)
                    .await
                    .map_err(|e| anyhow!(e))?;

                let mut tournaments = parse_recent_tournaments(&raw);
                tournaments
                    .sort_by_key(|a| std::cmp::Reverse(a.start_at.or(a.end_at).unwrap_or(0)));
                tournaments.truncate(RECENT_TOURNAMENTS_LIMIT);
                Ok(tournaments)
            })
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn fetch_tournament_players(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<Vec<ImportedPlayer>, String> {
        let cache_key = format!("challonge:players:{}", slug);
        let api_client = self.api_client.clone();
        let slug_owned = slug.to_string();
        let token_owned = token.to_string();
        let replicants = self.replicants.clone();

        self.request_cache
            .wrap(&cache_key, 10 * 60 * 1000, move || async move {
                let path = format!(
                    "/tournaments/{}/participants.json",
                    encode_uri_component(&slug_owned)
                );

                match api_client
                    .request_challonge(&path, &token_owned, "GET", None)
                    .await
                {
                    Ok(raw) => {
                        let players = parse_imported_players(&raw);
                        save_participants_to_map(&replicants, &players);
                        Ok(players)
                    }
                    Err(err) => Err(anyhow!(err)),
                }
            })
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn fetch_matches(&self, slug: &str, token: &str) -> Result<Vec<BracketSet>, String> {
        let cache_key = format!("challonge:matches:{}", slug);

        self.request_cache
            .wrap(&cache_key, 30 * 1000, || async {
                let encoded_slug = encode_uri_component(slug);
                let matches_path = format!("/tournaments/{}/matches.json", encoded_slug);

                let (matches_res, participants_res, stations_res) = tokio::join!(
                    self.api_client
                        .request_challonge(&matches_path, token, "GET", None),
                    self.fetch_tournament_players(slug, token),
                    self.fetch_stations(slug, token),
                );

                let raw_matches = matches_res.map_err(|e| anyhow!(e))?;

                let players = match participants_res {
                    Ok(players) => players,
                    Err(err_msg) => {
                        warn!(
                            "Failed to fetch participants for '{}': {}. Using cached data.",
                            slug, err_msg
                        );
                        Vec::new()
                    }
                };

                let stations = match stations_res {
                    Ok(stations) => stations,
                    Err(err_msg) => {
                        warn!("Failed to fetch stations for '{}': {}", slug, err_msg);
                        Vec::new()
                    }
                };

                let mut match_station_map: HashMap<String, String> = HashMap::new();
                for st in &stations {
                    if let Some(ref mid) = st.match_id {
                        match_station_map
                            .entry(mid.clone())
                            .or_insert_with(|| st.name.clone());
                    }
                }

                let mut players_map: HashMap<String, String> =
                    players.into_iter().map(|p| (p.id, p.gamertag)).collect();

                let mut parsed_matches = parse_matches(&raw_matches);
                let has_unresolved_player = parsed_matches.iter().any(|m| {
                    m.player1
                        .as_ref()
                        .is_some_and(|p| !players_map.contains_key(&p.id))
                        || m.player2
                            .as_ref()
                            .is_some_and(|p| !players_map.contains_key(&p.id))
                });

                if has_unresolved_player {
                    if let Some(rep_obj) = self
                        .replicants
                        .get("challongeParticipantsMap")
                        .and_then(|v| v.as_object().cloned())
                    {
                        for (id, p_data) in rep_obj {
                            if let Some(gt) = p_data.get("gamertag").and_then(Value::as_str) {
                                players_map.entry(id).or_insert_with(|| gt.to_string());
                            }
                        }
                    }
                }

                for m in &mut parsed_matches {
                    if let Some(ref mut p1) = m.player1 {
                        if let Some(gt) = players_map.get(&p1.id) {
                            p1.gamertag = gt.clone();
                        }
                    }
                    if let Some(ref mut p2) = m.player2 {
                        if let Some(gt) = players_map.get(&p2.id) {
                            p2.gamertag = gt.clone();
                        }
                    }
                    if let Some(station_name) = match_station_map.get(&m.id) {
                        m.station_name = Some(station_name.clone());
                    }
                }

                Ok(parsed_matches)
            })
            .await
            .map_err(|e| e.to_string())
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn report_match(
        &self,
        slug: &str,
        match_id: &str,
        winner_id: &str,
        scores_csv: &str,
        player1_id: Option<&str>,
        player2_id: Option<&str>,
        token: &str,
    ) -> Result<Value, String> {
        let mut v1_match = Map::new();
        v1_match.insert("winner_id".to_string(), json!(winner_id));
        if !scores_csv.is_empty() {
            v1_match.insert("scores_csv".to_string(), json!(scores_csv));
        }

        // Challonge v2.1 expects one entry per participant with their own score_set
        // (e.g. "0" and "-1" for a DQ); sending the combined "0--1" on only the winner
        // causes Challonge to store 0-0.
        let v2_match_entries: Vec<Value> =
            match (player1_id, player2_id, parse_scores_csv(scores_csv)) {
                (Some(p1), Some(p2), Some((s1, s2))) if !p1.is_empty() && !p2.is_empty() => vec![
                    json!({
                        "participant_id": p1,
                        "score_set": s1.to_string(),
                        "advancing": p1 == winner_id,
                    }),
                    json!({
                        "participant_id": p2,
                        "score_set": s2.to_string(),
                        "advancing": p2 == winner_id,
                    }),
                ],
                _ => {
                    let mut v2_match = Map::new();
                    v2_match.insert("participant_id".to_string(), json!(winner_id));
                    v2_match.insert("advancing".to_string(), json!(true));
                    if !scores_csv.is_empty() {
                        v2_match.insert("score_set".to_string(), json!(scores_csv));
                    }
                    vec![Value::Object(v2_match)]
                }
            };

        let body = json!({
            "v1": {
                "match": v1_match,
            },
            "v2": {
                "data": {
                    "type": "Match",
                    "attributes": {
                        "match": v2_match_entries,
                    }
                }
            }
        });

        let path = format!(
            "/tournaments/{}/matches/{}.json",
            encode_uri_component(slug),
            encode_uri_component(match_id)
        );
        self.api_client
            .request_challonge(&path, token, "PUT", Some(&body))
            .await?;

        self.request_cache
            .invalidate_exact(&format!("challonge:matches:{}", slug));
        Ok(json!({ "success": true }))
    }

    pub async fn change_match_state(
        &self,
        slug: &str,
        match_id: &str,
        action: &str,
        token: &str,
    ) -> Result<Value, String> {
        let endpoint_action = match action {
            "mark_underway" => "mark_as_underway",
            "unmark_underway" => "unmark_as_underway",
            other => other,
        };

        let encoded_slug = encode_uri_component(slug);
        let encoded_match_id = encode_uri_component(match_id);
        let v2_path = format!(
            "/tournaments/{}/matches/{}/change_state.json",
            encoded_slug, encoded_match_id
        );
        let v1_path = format!(
            "/tournaments/{}/matches/{}/{}.json",
            encoded_slug, encoded_match_id, endpoint_action
        );
        let v2_body = json!({
            "data": {
                "type": "MatchState",
                "attributes": {
                    "state": endpoint_action,
                }
            }
        });

        let v2_spec = ChallongeRequestSpec {
            method: "PUT",
            path: &v2_path,
            body: Some(&v2_body),
        };
        let v1_spec = ChallongeRequestSpec {
            method: "POST",
            path: &v1_path,
            body: None,
        };

        if let Err(err) = self
            .api_client
            .request_challonge_versioned(v2_spec, v1_spec, token)
            .await
        {
            if endpoint_action == "reopen" {
                let fallback_v1_path = format!(
                    "/tournaments/{}/matches/{}/unmark_as_underway.json",
                    encoded_slug, encoded_match_id
                );
                let fallback_v2_body = json!({
                    "data": {
                        "type": "MatchState",
                        "attributes": {
                            "state": "unmark_as_underway",
                        }
                    }
                });
                let fallback_v2 = ChallongeRequestSpec {
                    method: "PUT",
                    path: &v2_path,
                    body: Some(&fallback_v2_body),
                };
                let fallback_v1 = ChallongeRequestSpec {
                    method: "POST",
                    path: &fallback_v1_path,
                    body: None,
                };
                if self
                    .api_client
                    .request_challonge_versioned(fallback_v2, fallback_v1, token)
                    .await
                    .is_err()
                {
                    return Err(err);
                }
            } else {
                return Err(err);
            }
        }

        self.request_cache
            .invalidate_exact(&format!("challonge:matches:{}", slug));
        Ok(json!({ "success": true }))
    }

    pub async fn create_tournament(
        &self,
        params: &CreateTournamentParams,
        token: &str,
    ) -> Result<RecentTournament, String> {
        let tournament_type = params
            .tournament_type
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("double elimination");

        let mut attrs = Map::new();
        attrs.insert("name".to_string(), json!(params.name.trim()));
        attrs.insert("tournament_type".to_string(), json!(tournament_type));

        if let Some(url) = params
            .url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            attrs.insert("url".to_string(), json!(url));
        }
        if let Some(game_name) = params
            .game_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            attrs.insert("game_name".to_string(), json!(game_name));
        }
        if let Some(description) = params
            .description
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            attrs.insert("description".to_string(), json!(description));
        }
        if let Some(open_signup) = params.open_signup {
            attrs.insert("open_signup".to_string(), json!(open_signup));
        }
        if let Some(check_in_duration) = params.check_in_duration.filter(|&v| v > 0) {
            attrs.insert("check_in_duration".to_string(), json!(check_in_duration));
        }
        if let Some(hold_third) = params.hold_third_place_match {
            attrs.insert("hold_third_place_match".to_string(), json!(hold_third));
        }
        if let Some(gfm) = params
            .grand_finals_modifier
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            attrs.insert("grand_finals_modifier".to_string(), json!(gfm));
        }

        let body = json!({
            "v1": {
                "tournament": attrs.clone(),
            },
            "v2": {
                "data": {
                    "type": "Tournament",
                    "attributes": attrs,
                }
            }
        });

        let raw = self
            .api_client
            .request_challonge("/tournaments.json", token, "POST", Some(&body))
            .await?;

        let parsed = parse_recent_tournaments(&raw);
        let Some(first) = parsed.into_iter().next() else {
            return Err("Failed to parse created Challonge tournament".to_string());
        };

        self.request_cache.invalidate_exact("challonge:tournaments");
        Ok(first)
    }

    pub async fn change_tournament_state(
        &self,
        slug: &str,
        state_action: &str,
        token: &str,
    ) -> Result<Value, String> {
        let encoded_slug = encode_uri_component(slug);
        let v2_state = match state_action {
            "process_check_in" => "process_checkin",
            "abort_check_in" => "abort_checkin",
            "open_for_predictions" => "open_predictions",
            other => other,
        };
        let v2_path = format!("/tournaments/{}/change_state.json", encoded_slug);
        let v1_path = format!("/tournaments/{}/{}.json", encoded_slug, state_action);
        let v2_body = json!({
            "data": {
                "type": "TournamentState",
                "attributes": {
                    "state": v2_state,
                }
            }
        });

        self.api_client
            .request_challonge_versioned(
                ChallongeRequestSpec {
                    method: "PUT",
                    path: &v2_path,
                    body: Some(&v2_body),
                },
                ChallongeRequestSpec {
                    method: "POST",
                    path: &v1_path,
                    body: None,
                },
                token,
            )
            .await?;

        self.request_cache
            .invalidate_exact(&format!("challonge:matches:{}", slug));
        self.request_cache
            .invalidate_exact(&format!("challonge:players:{}", slug));
        self.request_cache
            .invalidate_exact(&format!("challonge:details:{}", slug));
        self.request_cache.invalidate_exact("challonge:tournaments");
        Ok(json!({ "success": true }))
    }

    pub async fn fetch_tournament_details(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<ChallongeTournamentDetails, String> {
        let cache_key = format!("challonge:details:{}", slug);
        let api_client = self.api_client.clone();
        let slug_owned = slug.to_string();
        let token_owned = token.to_string();

        self.request_cache
            .wrap(&cache_key, 5 * 60 * 1000, move || async move {
                let path = format!("/tournaments/{}.json", encode_uri_component(&slug_owned));
                let raw = api_client
                    .request_challonge(&path, &token_owned, "GET", None)
                    .await
                    .map_err(|e| anyhow!(e))?;
                parse_tournament_details(&raw)
                    .ok_or_else(|| anyhow!("Failed to parse Challonge tournament details"))
            })
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn update_tournament(
        &self,
        slug: &str,
        params: &UpdateTournamentParams,
        token: &str,
    ) -> Result<ChallongeTournamentDetails, String> {
        let mut attrs = Map::new();
        if let Some(name) = params
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            attrs.insert("name".to_string(), json!(name));
        }
        if let Some(url) = params
            .url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            attrs.insert("url".to_string(), json!(url));
        }
        if let Some(tt) = params
            .tournament_type
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            attrs.insert("tournament_type".to_string(), json!(tt));
        }
        if let Some(game) = params.game_name.as_deref().map(str::trim) {
            attrs.insert("game_name".to_string(), json!(game));
        }
        if let Some(desc) = params.description.as_deref().map(str::trim) {
            attrs.insert("description".to_string(), json!(desc));
        }
        if let Some(open_signup) = params.open_signup {
            attrs.insert("open_signup".to_string(), json!(open_signup));
        }
        if let Some(cid) = params.check_in_duration {
            if cid > 0 {
                attrs.insert("check_in_duration".to_string(), json!(cid));
            } else {
                attrs.insert("check_in_duration".to_string(), Value::Null);
            }
        }
        if let Some(hold_third) = params.hold_third_place_match {
            attrs.insert("hold_third_place_match".to_string(), json!(hold_third));
        }
        if let Some(ref gfm) = params.grand_finals_modifier {
            let trimmed = gfm.trim();
            if trimmed.is_empty() {
                attrs.insert("grand_finals_modifier".to_string(), Value::Null);
            } else {
                attrs.insert("grand_finals_modifier".to_string(), json!(trimmed));
            }
        }

        let body = json!({
            "v1": {
                "tournament": attrs.clone(),
            },
            "v2": {
                "data": {
                    "type": "Tournament",
                    "attributes": attrs,
                }
            }
        });

        let path = format!("/tournaments/{}.json", encode_uri_component(slug));
        let raw = self
            .api_client
            .request_challonge(&path, token, "PUT", Some(&body))
            .await?;

        self.request_cache
            .invalidate_exact(&format!("challonge:details:{}", slug));
        self.request_cache.invalidate_exact("challonge:tournaments");

        parse_tournament_details(&raw)
            .ok_or_else(|| "Failed to parse updated Challonge tournament".to_string())
    }

    pub async fn delete_tournament(&self, slug: &str, token: &str) -> Result<Value, String> {
        let path = format!("/tournaments/{}.json", encode_uri_component(slug));
        self.api_client
            .request_challonge(&path, token, "DELETE", None)
            .await?;

        self.request_cache
            .invalidate_exact(&format!("challonge:details:{}", slug));
        self.request_cache
            .invalidate_exact(&format!("challonge:matches:{}", slug));
        self.request_cache
            .invalidate_exact(&format!("challonge:players:{}", slug));
        self.request_cache
            .invalidate_exact(&format!("challonge:stations:{}", slug));
        self.request_cache.invalidate_exact("challonge:tournaments");
        Ok(json!({ "success": true }))
    }

    pub async fn update_participant(
        &self,
        slug: &str,
        participant_id: &str,
        params: &UpdateParticipantParams,
        token: &str,
    ) -> Result<Vec<ImportedPlayer>, String> {
        let mut attrs = Map::new();
        if let Some(name) = params
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            attrs.insert("name".to_string(), json!(name));
        }
        if let Some(seed) = params.seed.filter(|&s| s > 0) {
            attrs.insert("seed".to_string(), json!(seed));
        }
        if let Some(ref misc) = params.misc {
            attrs.insert("misc".to_string(), json!(misc.trim()));
        }

        let body = json!({
            "v1": {
                "participant": attrs.clone(),
            },
            "v2": {
                "data": {
                    "type": "Participant",
                    "attributes": attrs,
                }
            }
        });

        let path = format!(
            "/tournaments/{}/participants/{}.json",
            encode_uri_component(slug),
            encode_uri_component(participant_id)
        );
        self.api_client
            .request_challonge(&path, token, "PUT", Some(&body))
            .await?;

        self.request_cache
            .invalidate_exact(&format!("challonge:players:{}", slug));
        self.request_cache
            .invalidate_exact(&format!("challonge:matches:{}", slug));
        self.fetch_tournament_players(slug, token).await
    }

    pub async fn check_in_participant(
        &self,
        slug: &str,
        participant_id: &str,
        undo: bool,
        token: &str,
    ) -> Result<Vec<ImportedPlayer>, String> {
        let action = if undo { "undo_check_in" } else { "check_in" };
        let path = format!(
            "/tournaments/{}/participants/{}/{}.json",
            encode_uri_component(slug),
            encode_uri_component(participant_id),
            action
        );
        self.api_client
            .request_challonge(&path, token, "POST", None)
            .await?;

        self.request_cache
            .invalidate_exact(&format!("challonge:players:{}", slug));
        self.fetch_tournament_players(slug, token).await
    }

    pub async fn clear_participants(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<Vec<ImportedPlayer>, String> {
        let path = format!(
            "/tournaments/{}/participants/clear.json",
            encode_uri_component(slug)
        );
        self.api_client
            .request_challonge(&path, token, "DELETE", None)
            .await?;

        self.request_cache
            .invalidate_exact(&format!("challonge:players:{}", slug));
        self.request_cache
            .invalidate_exact(&format!("challonge:matches:{}", slug));
        self.request_cache
            .invalidate_exact(&format!("challonge:details:{}", slug));
        Ok(Vec::new())
    }

    pub async fn fetch_standings(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<Vec<BracketStanding>, String> {
        self.request_cache
            .invalidate_exact(&format!("challonge:players:{}", slug));
        let (players_res, matches_res) = tokio::join!(
            self.fetch_tournament_players(slug, token),
            self.fetch_matches(slug, token),
        );
        let players = players_res?;
        let matches = matches_res.unwrap_or_default();

        let mut wins_map: HashMap<String, i64> = HashMap::new();
        let mut losses_map: HashMap<String, i64> = HashMap::new();
        for m in &matches {
            if m.state != "completed" {
                continue;
            }
            if let Some(ref wid) = m.winner_id {
                *wins_map.entry(wid.clone()).or_insert(0) += 1;
                if let Some(ref p1) = m.player1 {
                    if &p1.id != wid {
                        *losses_map.entry(p1.id.clone()).or_insert(0) += 1;
                    }
                }
                if let Some(ref p2) = m.player2 {
                    if &p2.id != wid {
                        *losses_map.entry(p2.id.clone()).or_insert(0) += 1;
                    }
                }
            }
        }

        let any_final_rank = players.iter().any(|p| p.final_rank.is_some());

        let mut ranked_entries: Vec<(Option<i64>, i64, i64, i64, ImportedPlayer)> = players
            .into_iter()
            .map(|p| {
                let w = *wins_map.get(&p.id).unwrap_or(&0);
                let l = *losses_map.get(&p.id).unwrap_or(&0);
                let seed = p.seed.unwrap_or(i64::MAX);
                (p.final_rank, w, l, seed, p)
            })
            .collect();

        ranked_entries.sort_by(|a, b| match (a.0, b.0) {
            (Some(ra), Some(rb)) => ra.cmp(&rb),
            (Some(_), None) if any_final_rank => std::cmp::Ordering::Greater,
            (None, Some(_)) if any_final_rank => std::cmp::Ordering::Less,
            _ => {
                b.1.cmp(&a.1)
                    .then_with(|| a.2.cmp(&b.2))
                    .then_with(|| a.3.cmp(&b.3))
            }
        });

        let mut standings = Vec::with_capacity(ranked_entries.len());
        for (idx, (final_rank, w, l, _seed, p)) in ranked_entries.into_iter().enumerate() {
            let placement = final_rank.unwrap_or((idx + 1) as i64);
            let resolved = final_rank.is_some();
            let display_name = if !p.team.is_empty() {
                format!("{} | {}", p.team, p.gamertag)
            } else {
                p.gamertag
            };
            standings.push(BracketStanding {
                placement,
                entrant_id: p.id,
                entrant_name: display_name,
                is_placement_resolved: Some(resolved),
                wins: Some(w),
                losses: Some(l),
                seed: p.seed,
            });
        }

        Ok(standings)
    }

    pub async fn create_participant(
        &self,
        slug: &str,
        data: &BulkParticipantInput,
        token: &str,
    ) -> Result<Vec<ImportedPlayer>, String> {
        let mut attrs = Map::new();
        attrs.insert("name".to_string(), json!(data.name.trim()));
        if let Some(seed) = data.seed {
            attrs.insert("seed".to_string(), json!(seed));
        }
        if let Some(misc) = data
            .misc
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            attrs.insert("misc".to_string(), json!(misc));
        }

        let body = json!({
            "v1": {
                "participant": attrs.clone(),
            },
            "v2": {
                "data": {
                    "type": "Participant",
                    "attributes": attrs,
                }
            }
        });

        let path = format!(
            "/tournaments/{}/participants.json",
            encode_uri_component(slug)
        );
        self.api_client
            .request_challonge(&path, token, "POST", Some(&body))
            .await?;

        self.request_cache
            .invalidate_exact(&format!("challonge:players:{}", slug));
        self.request_cache
            .invalidate_exact(&format!("challonge:matches:{}", slug));
        self.fetch_tournament_players(slug, token).await
    }

    pub async fn bulk_create_participants(
        &self,
        slug: &str,
        participants: &[BulkParticipantInput],
        token: &str,
    ) -> Result<Vec<ImportedPlayer>, String> {
        let mapped_participants: Vec<Value> = participants
            .iter()
            .map(|p| {
                let mut item = Map::new();
                item.insert("name".to_string(), json!(p.name.trim()));
                if let Some(seed) = p.seed {
                    item.insert("seed".to_string(), json!(seed));
                }
                if let Some(misc) = p.misc.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    item.insert("misc".to_string(), json!(misc));
                }
                Value::Object(item)
            })
            .collect();

        let body = json!({
            "v1": {
                "participants": mapped_participants.clone(),
            },
            "v2": {
                "data": {
                    "type": "Participants",
                    "attributes": {
                        "participants": mapped_participants,
                    }
                }
            }
        });

        let path = format!(
            "/tournaments/{}/participants/bulk_add.json",
            encode_uri_component(slug)
        );
        self.api_client
            .request_challonge(&path, token, "POST", Some(&body))
            .await?;

        self.request_cache
            .invalidate_exact(&format!("challonge:players:{}", slug));
        self.request_cache
            .invalidate_exact(&format!("challonge:matches:{}", slug));
        self.fetch_tournament_players(slug, token).await
    }

    pub async fn randomize_participants(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<Vec<ImportedPlayer>, String> {
        let path = format!(
            "/tournaments/{}/participants/randomize.json",
            encode_uri_component(slug)
        );
        self.api_client
            .request_challonge_versioned(
                ChallongeRequestSpec {
                    method: "PUT",
                    path: &path,
                    body: None,
                },
                ChallongeRequestSpec {
                    method: "POST",
                    path: &path,
                    body: None,
                },
                token,
            )
            .await?;

        self.request_cache
            .invalidate_exact(&format!("challonge:players:{}", slug));
        self.request_cache
            .invalidate_exact(&format!("challonge:matches:{}", slug));
        self.fetch_tournament_players(slug, token).await
    }

    pub async fn delete_participant(
        &self,
        slug: &str,
        participant_id: &str,
        token: &str,
    ) -> Result<Vec<ImportedPlayer>, String> {
        let path = format!(
            "/tournaments/{}/participants/{}.json",
            encode_uri_component(slug),
            encode_uri_component(participant_id)
        );
        self.api_client
            .request_challonge(&path, token, "DELETE", None)
            .await?;

        let _ = self.replicants.mutate("challongeParticipantsMap", |val| {
            if let Some(obj) = val.as_object_mut() {
                obj.remove(participant_id);
            }
        });

        self.request_cache
            .invalidate_exact(&format!("challonge:players:{}", slug));
        self.request_cache
            .invalidate_exact(&format!("challonge:matches:{}", slug));
        self.fetch_tournament_players(slug, token).await
    }

    pub async fn fetch_stations(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<Vec<ChallongeStation>, String> {
        let cache_key = format!("challonge:stations:{}", slug);
        let api_client = self.api_client.clone();
        let slug_owned = slug.to_string();
        let token_owned = token.to_string();

        self.request_cache
            .wrap(&cache_key, 5 * 60 * 1000, move || async move {
                let path = format!(
                    "/tournaments/{}/stations.json",
                    encode_uri_component(&slug_owned)
                );
                let raw = api_client
                    .request_challonge_v2(&path, &token_owned, "GET", None)
                    .await
                    .map_err(|e| anyhow!(e))?;
                Ok(parse_stations(&raw))
            })
            .await
            .map_err(|e| e.to_string())
    }

    async fn update_station_match(
        &self,
        encoded_slug: &str,
        station_id: &str,
        match_id: Option<&str>,
        token: &str,
    ) -> Result<Value, String> {
        let match_val = match match_id {
            Some(mid) => match mid.trim().parse::<i64>() {
                Ok(num) => json!(num),
                Err(_) => json!(mid.trim()),
            },
            None => Value::Null,
        };
        let path = format!(
            "/tournaments/{}/stations/{}.json",
            encoded_slug,
            encode_uri_component(station_id)
        );
        let body = json!({
            "data": {
                "type": "Station",
                "attributes": {
                    "match_id": match_val,
                }
            }
        });
        self.api_client
            .request_challonge_v2(&path, token, "PUT", Some(&body))
            .await
    }

    pub async fn assign_station(
        &self,
        slug: &str,
        match_id: &str,
        station_name: Option<&str>,
        token: &str,
    ) -> Result<Vec<ChallongeStation>, String> {
        let encoded_slug = encode_uri_component(slug);
        self.request_cache
            .invalidate_exact(&format!("challonge:stations:{}", slug));
        let mut stations = self.fetch_stations(slug, token).await?;

        let trimmed_name = station_name.map(str::trim).filter(|s| !s.is_empty());

        if let Some(target_name) = trimmed_name {
            let existing_id = stations
                .iter()
                .find(|s| s.name.trim().eq_ignore_ascii_case(target_name))
                .map(|s| s.id.clone());

            let target_station_id = if let Some(id) = existing_id {
                id
            } else {
                let create_path = format!("/tournaments/{}/stations.json", encoded_slug);
                let create_body = json!({
                    "data": {
                        "type": "Station",
                        "attributes": {
                            "name": target_name,
                        }
                    }
                });
                let created_raw = self
                    .api_client
                    .request_challonge_v2(&create_path, token, "POST", Some(&create_body))
                    .await?;
                if let Some(created) = parse_stations(&created_raw).into_iter().next() {
                    let id = created.id.clone();
                    stations.push(created);
                    id
                } else {
                    self.request_cache
                        .invalidate_exact(&format!("challonge:stations:{}", slug));
                    stations = self.fetch_stations(slug, token).await?;
                    stations
                        .iter()
                        .find(|s| s.name.trim().eq_ignore_ascii_case(target_name))
                        .map(|s| s.id.clone())
                        .ok_or_else(|| {
                            "Failed to resolve created Challonge station ID".to_string()
                        })?
                }
            };

            // unassign the match from any other station first so it doesn't show up twice
            for st in &stations {
                if st.id != target_station_id && st.match_id.as_deref() == Some(match_id) {
                    self.update_station_match(&encoded_slug, &st.id, None, token)
                        .await?;
                }
            }

            self.update_station_match(&encoded_slug, &target_station_id, Some(match_id), token)
                .await?;
        } else {
            for st in &stations {
                if st.match_id.as_deref() == Some(match_id) {
                    self.update_station_match(&encoded_slug, &st.id, None, token)
                        .await?;
                }
            }
        }

        self.request_cache
            .invalidate_exact(&format!("challonge:matches:{}", slug));
        self.request_cache
            .invalidate_exact(&format!("challonge:stations:{}", slug));
        self.fetch_stations(slug, token).await
    }

    pub async fn create_station(
        &self,
        slug: &str,
        name: &str,
        stream_url: Option<&str>,
        token: &str,
    ) -> Result<Vec<ChallongeStation>, String> {
        let mut attrs = Map::new();
        attrs.insert("name".to_string(), json!(name.trim()));
        if let Some(url) = stream_url.map(str::trim).filter(|s| !s.is_empty()) {
            attrs.insert("stream_url".to_string(), json!(url));
        }

        let path = format!("/tournaments/{}/stations.json", encode_uri_component(slug));
        let body = json!({
            "data": {
                "type": "Station",
                "attributes": attrs,
            }
        });
        self.api_client
            .request_challonge_v2(&path, token, "POST", Some(&body))
            .await?;

        self.request_cache
            .invalidate_exact(&format!("challonge:stations:{}", slug));
        self.fetch_stations(slug, token).await
    }

    pub async fn delete_station(
        &self,
        slug: &str,
        station_id: &str,
        token: &str,
    ) -> Result<Vec<ChallongeStation>, String> {
        let path = format!(
            "/tournaments/{}/stations/{}.json",
            encode_uri_component(slug),
            encode_uri_component(station_id)
        );
        self.api_client
            .request_challonge_v2(&path, token, "DELETE", None)
            .await?;

        self.request_cache
            .invalidate_exact(&format!("challonge:stations:{}", slug));
        self.request_cache
            .invalidate_exact(&format!("challonge:matches:{}", slug));
        self.fetch_stations(slug, token).await
    }

    pub async fn search_participants(
        &self,
        query: &str,
        token: &str,
    ) -> Result<Vec<ChallongeProfileCandidate>, String> {
        let needle = query.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return Ok(Vec::new());
        }

        let tournaments = self.fetch_recent_tournaments(token).await?;
        let recent_subset: Vec<RecentTournament> = tournaments.into_iter().take(6).collect();
        if recent_subset.is_empty() {
            return Ok(Vec::new());
        }

        let mut results: Vec<ChallongeProfileCandidate> = Vec::new();
        let mut seen: HashMap<String, usize> = HashMap::new();

        for tournament in recent_subset {
            let Ok(players) = self.fetch_tournament_players(&tournament.slug, token).await else {
                continue;
            };

            for p in players {
                let matches = p.gamertag.to_ascii_lowercase().contains(&needle)
                    || p.team.to_ascii_lowercase().contains(&needle)
                    || p.id.to_ascii_lowercase().contains(&needle);
                if !matches {
                    continue;
                }

                let avatar_url = p.avatar_url.unwrap_or_default();
                let candidate = ChallongeProfileCandidate {
                    challonge_id: p.challonge_id.unwrap_or(p.id),
                    gamertag: p.gamertag.clone(),
                    team: p.team,
                    country: p.country,
                    twitter: p.twitter,
                    avatar_url: avatar_url.clone(),
                    tournament_name: Some(tournament.name.clone()),
                };

                let key = candidate.gamertag.to_ascii_lowercase();
                if let Some(&idx) = seen.get(&key) {
                    if results[idx].avatar_url.is_empty() && !avatar_url.is_empty() {
                        results[idx] = candidate;
                    }
                } else {
                    seen.insert(key, results.len());
                    results.push(candidate);
                }

                if results.len() >= 15 {
                    break;
                }
            }

            if results.len() >= 15 {
                break;
            }
        }

        Ok(results)
    }

    pub async fn fetch_tournaments_for_history(
        &self,
        token: &str,
        max_tournaments: usize,
    ) -> Result<Vec<ChallongeHistoryTournament>, String> {
        let cap = max_tournaments.clamp(1, 100);
        let raw = self
            .api_client
            .request_challonge("/tournaments.json", token, "GET", None)
            .await?;

        let mut tournaments = parse_history_tournaments(&raw);
        tournaments.sort_by_key(|a| std::cmp::Reverse(a.start_at.or(a.end_at).unwrap_or(0)));
        tournaments.truncate(cap);
        Ok(tournaments)
    }

    pub async fn fetch_tournament_history_snapshot(
        &self,
        tournament: &ChallongeHistoryTournament,
        token: &str,
    ) -> Result<crate::player_history::TournamentHistoryRecord, String> {
        let encoded_slug = encode_uri_component(&tournament.slug);
        let participants_path = format!("/tournaments/{}/participants.json", encoded_slug);
        let matches_path = format!("/tournaments/{}/matches.json", encoded_slug);

        let (participants_res, matches_res) = tokio::join!(
            self.api_client
                .request_challonge(&participants_path, token, "GET", None),
            self.api_client
                .request_challonge(&matches_path, token, "GET", None),
        );

        let raw_participants = participants_res?;
        let participants = parse_history_participants(&raw_participants);

        let mut participant_by_id: HashMap<String, (String, String)> = HashMap::new();
        for p in &participants {
            participant_by_id.insert(p.entrant_id.clone(), (p.gamertag.clone(), p.team.clone()));
        }

        let mut sets: Vec<crate::player_history::HistorySet> = Vec::new();
        if let Ok(raw_matches) = matches_res {
            let parsed_matches = parse_matches(&raw_matches);
            let completed_ts = parse_match_completed_timestamps(&raw_matches);

            for m in parsed_matches {
                if m.state != "completed" {
                    continue;
                }
                let (Some(p1), Some(p2), Some(winner_id)) = (m.player1, m.player2, m.winner_id)
                else {
                    continue;
                };
                let winner_side = if winner_id == p1.id {
                    1
                } else if winner_id == p2.id {
                    2
                } else {
                    continue;
                };

                let (p1_tag, p1_team) = participant_by_id
                    .get(&p1.id)
                    .cloned()
                    .unwrap_or_else(|| (p1.gamertag.clone(), p1.team.clone().unwrap_or_default()));
                let (p2_tag, p2_team) = participant_by_id
                    .get(&p2.id)
                    .cloned()
                    .unwrap_or_else(|| (p2.gamertag.clone(), p2.team.clone().unwrap_or_default()));

                let p1_score = extract_json_score(p1.score.as_ref());
                let p2_score = extract_json_score(p2.score.as_ref());
                let is_dq = p1_score == Some(-1) || p2_score == Some(-1);

                sets.push(crate::player_history::HistorySet {
                    id: m.id.clone(),
                    round_text: m.full_round_text,
                    round: m.round,
                    p1_entrant_id: p1.id,
                    p1_gamertag: p1_tag,
                    p1_team,
                    p1_score,
                    p2_entrant_id: p2.id,
                    p2_gamertag: p2_tag,
                    p2_team,
                    p2_score,
                    winner_side,
                    is_dq,
                    completed_at: completed_ts.get(&m.id).copied().or(tournament.end_at),
                });
            }
        }

        let num_entrants = tournament
            .participants_count
            .or_else(|| (!participants.is_empty()).then_some(participants.len() as i64));

        Ok(crate::player_history::TournamentHistoryRecord {
            key: crate::player_history::build_history_key("challonge", &tournament.slug, None),
            provider: "challonge".to_string(),
            tournament_id: Some(tournament.id.clone()),
            tournament_slug: tournament.slug.clone(),
            tournament_name: tournament.name.clone(),
            tournament_url: tournament
                .url
                .clone()
                .or_else(|| Some(format!("https://challonge.com/{}", tournament.slug))),
            event_id: None,
            event_name: None,
            game_name: tournament.game_name.clone(),
            start_at: tournament.start_at,
            end_at: tournament.end_at,
            completed: tournament.completed,
            num_entrants,
            synced_at: chrono::Utc::now().timestamp(),
            participants,
            sets,
        })
    }
}

fn extract_json_score(val: Option<&Value>) -> Option<i64> {
    let v = val?;
    v.as_i64()
        .or_else(|| v.as_f64().filter(|f| f.is_finite()).map(|f| f as i64))
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChallongeProfileCandidate {
    pub challonge_id: String,
    pub gamertag: String,
    pub team: String,
    pub country: String,
    pub twitter: String,
    pub avatar_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tournament_name: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::{HeaderMap, StatusCode};
    use axum::response::IntoResponse;
    use axum::routing::{get, put};
    use axum::{Json, Router};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::net::TcpListener;

    #[test]
    fn parse_imported_players_splits_team_pipe_gamertag_and_resolves_countries() {
        let payload = json!({
            "data": [
                {
                    "id": "501",
                    "attributes": {
                        "display_name": "Beast | Daigo",
                        "country": "Japan",
                        "twitter_handle": "daigothebeast",
                        "portrait_url": "https://img.example/daigo.png",
                        "seed": 1
                    }
                },
                {
                    "id": "502",
                    "attributes": {
                        "name": "MenaRD",
                        "team_name": "Bandits",
                        "country": "Dominican Republic",
                        "seed": "2"
                    }
                },
                {
                    "id": "503",
                    "attributes": {
                        "username": "SoloPlayer"
                    }
                }
            ]
        });

        let players = parse_imported_players(&payload);
        assert_eq!(players.len(), 3);

        assert_eq!(players[0].id, "501");
        assert_eq!(players[0].team, "Beast");
        assert_eq!(players[0].gamertag, "Daigo");
        assert_eq!(players[0].country, "JP");
        assert_eq!(players[0].twitter, "daigothebeast");
        assert_eq!(
            players[0].avatar_url.as_deref(),
            Some("https://img.example/daigo.png")
        );
        assert_eq!(players[0].challonge_id.as_deref(), Some("501"));
        assert_eq!(players[0].seed, Some(1));

        assert_eq!(players[1].id, "502");
        assert_eq!(players[1].team, "Bandits");
        assert_eq!(players[1].gamertag, "MenaRD");
        assert_eq!(players[1].country, "DO");
        assert_eq!(players[1].seed, Some(2));

        assert_eq!(players[2].id, "503");
        assert_eq!(players[2].team, "");
        assert_eq!(players[2].gamertag, "SoloPlayer");
        assert_eq!(players[2].seed, None);
    }

    #[test]
    fn parse_matches_computes_double_elimination_round_names_including_reset_and_losers() {
        let v1_double_elim = json!([
            { "match": { "id": 1, "round": 1, "state": "complete", "player1_id": 101, "player2_id": 102, "winner_id": 101, "scores_csv": "2-0" } },
            { "match": { "id": 2, "round": 1, "state": "complete", "player1_id": 103, "player2_id": 104, "winner_id": 103, "scores_csv": "2-1" } },
            { "match": { "id": 3, "round": 1, "state": "complete", "player1_id": 105, "player2_id": 106, "winner_id": 105, "scores_csv": "2-0" } },
            { "match": { "id": 4, "round": 1, "state": "complete", "player1_id": 107, "player2_id": 108, "winner_id": 107, "scores_csv": "2-1" } },
            { "match": { "id": 5, "round": 2, "state": "complete", "player1_id": 101, "player2_id": 103, "winner_id": 101, "scores_csv": "2-0" } },
            { "match": { "id": 6, "round": 2, "state": "underway", "player1_id": 105, "player2_id": 107, "scores_csv": "1-1" } },
            { "match": { "id": 7, "round": 3, "state": "open", "underway_at": "2026-05-01T12:00:00Z", "player1_id": 101, "player2_id": 105 } },
            { "match": { "id": 8, "round": 4, "state": "open", "player1_id": 101, "player2_id": 103 } },
            { "match": { "id": 9, "round": 5, "state": "open", "player1_id": 101, "player2_id": 103 } },
            { "match": { "id": 10, "round": -1, "state": "complete", "player1_id": 102, "player2_id": 104, "winner_id": 102, "scores_csv": "2-0" } },
            { "match": { "id": 11, "round": -2, "state": "complete", "player1_id": 102, "player2_id": 107, "winner_id": 107, "scores_csv": "1-2" } },
            { "match": { "id": 12, "round": -3, "state": "open", "player1_id": 107, "player2_id": 103 } },
            { "match": { "id": 13, "round": -4, "state": "open", "player1_id": 103, "player2_id": 105 } }
        ]);

        let matches = parse_matches(&v1_double_elim);
        assert_eq!(matches.len(), 13);

        let by_id: HashMap<String, &BracketSet> =
            matches.iter().map(|m| (m.id.clone(), m)).collect();

        assert_eq!(by_id["1"].full_round_text, "Winners Quarter-Finals");
        assert_eq!(by_id["1"].state, "completed");
        assert_eq!(by_id["1"].winner_id.as_deref(), Some("101"));
        assert_eq!(by_id["1"].player1.as_ref().unwrap().score, Some(json!(2)));
        assert_eq!(by_id["1"].player2.as_ref().unwrap().score, Some(json!(0)));

        assert_eq!(by_id["5"].full_round_text, "Winners Semi-Finals");
        assert_eq!(by_id["6"].state, "in_progress");
        assert_eq!(by_id["7"].full_round_text, "Winners Final");
        assert_eq!(by_id["7"].state, "in_progress");
        assert_eq!(by_id["8"].full_round_text, "Grand Final");
        assert_eq!(by_id["8"].state, "pending");
        assert_eq!(by_id["9"].full_round_text, "Grand Final Reset");

        assert_eq!(by_id["10"].full_round_text, "Losers Round 1");
        assert_eq!(by_id["11"].full_round_text, "Losers Quarter-Finals");
        assert_eq!(by_id["12"].full_round_text, "Losers Semi-Finals");
        assert_eq!(by_id["13"].full_round_text, "Losers Final");
    }

    #[test]
    fn parse_matches_computes_single_elimination_and_v2_points_by_participant() {
        let v2_single_elim = json!({
            "data": [
                { "id": "m1", "attributes": { "round": 1, "state": "open" } },
                { "id": "m2", "attributes": { "round": 1, "state": "open" } },
                { "id": "m3", "attributes": { "round": 2, "state": "open" } },
                { "id": "m4", "attributes": { "round": 2, "state": "open" } },
                { "id": "m5", "attributes": { "round": 3, "state": "open" } },
                { "id": "m6", "attributes": { "round": 3, "state": "open" } },
                {
                    "id": "m7",
                    "attributes": {
                        "round": 4,
                        "state": "complete",
                        "winner_id": 201,
                        "points_by_participant": [
                            { "participant_id": 201, "scores": [3] },
                            { "participant_id": 202, "scores": [1] }
                        ]
                    }
                }
            ]
        });

        let matches = parse_matches(&v2_single_elim);
        let by_id: HashMap<String, &BracketSet> =
            matches.iter().map(|m| (m.id.clone(), m)).collect();

        assert_eq!(by_id["m1"].full_round_text, "Round 1");
        assert_eq!(by_id["m3"].full_round_text, "Quarter-Finals");
        assert_eq!(by_id["m5"].full_round_text, "Semi-Finals");
        assert_eq!(by_id["m7"].full_round_text, "Grand Final");
        assert_eq!(by_id["m7"].state, "completed");
        assert_eq!(by_id["m7"].winner_id.as_deref(), Some("201"));
        assert_eq!(by_id["m7"].player1.as_ref().unwrap().id, "201");
        assert_eq!(by_id["m7"].player1.as_ref().unwrap().score, Some(json!(3)));
        assert_eq!(by_id["m7"].player2.as_ref().unwrap().id, "202");
        assert_eq!(by_id["m7"].player2.as_ref().unwrap().score, Some(json!(1)));
    }

    #[tokio::test]
    async fn challonge_api_client_uses_v1_for_api_key_and_v2_with_v1_fallback_for_oauth_token() {
        let v2_hits = Arc::new(AtomicUsize::new(0));
        let v1_hits = Arc::new(AtomicUsize::new(0));
        let last_v1_auth = Arc::new(parking_lot::Mutex::new(String::new()));
        let last_v1_query = Arc::new(parking_lot::Mutex::new(String::new()));
        let last_v1_body = Arc::new(parking_lot::Mutex::new(Value::Null));
        let last_v2_auth_type = Arc::new(parking_lot::Mutex::new(String::new()));

        let v2_hits_ref = v2_hits.clone();
        let v1_hits_ref = v1_hits.clone();
        let last_v1_auth_ref = last_v1_auth.clone();
        let last_v1_query_put = last_v1_query.clone();
        let last_v1_body_ref = last_v1_body.clone();
        let last_v2_auth_type_ref = last_v2_auth_type.clone();

        let mock_app = Router::new()
            .route(
                "/v2.1/tournaments.json",
                get(move || {
                    let hits = v2_hits_ref.clone();
                    async move {
                        hits.fetch_add(1, Ordering::SeqCst);
                        (
                            StatusCode::UNPROCESSABLE_ENTITY,
                            Json(json!({ "errors": [{ "detail": "v2 rejected" }] })),
                        )
                            .into_response()
                    }
                }),
            )
            .route(
                "/v1/tournaments.json",
                get({
                    let hits = v1_hits_ref.clone();
                    let auth_store = last_v1_auth_ref.clone();
                    move |headers: HeaderMap| {
                        let hits = hits.clone();
                        let auth_store = auth_store.clone();
                        async move {
                            hits.fetch_add(1, Ordering::SeqCst);
                            if let Some(auth) =
                                headers.get("authorization").and_then(|v| v.to_str().ok())
                            {
                                *auth_store.lock() = auth.to_string();
                            }
                            Json(json!([
                                { "tournament": { "id": 1, "name": "Fallback Cup", "url": "fallback_cup" } }
                            ]))
                        }
                    }
                }),
            )
            .route(
                "/v1/tournaments/fallback_cup/matches/10.json",
                put(
                    move |axum::extract::RawQuery(raw_query): axum::extract::RawQuery,
                          Json(body): Json<Value>| {
                        let query_store = last_v1_query_put.clone();
                        let body_store = last_v1_body_ref.clone();
                        async move {
                            *query_store.lock() = raw_query.unwrap_or_default();
                            *body_store.lock() = body;
                            Json(json!({ "match": { "id": 10 } }))
                        }
                    },
                ),
            )
            .route(
                "/v1/tournaments/fallback_cup/reset.json",
                axum::routing::post(|| async {
                    (
                        StatusCode::NOT_FOUND,
                        Json(json!({ "errors": ["Not found"] })),
                    )
                }),
            )
            .route(
                "/v2.1/tournaments/fallback_cup/change_state.json",
                put(move |headers: HeaderMap, Json(body): Json<Value>| {
                    let auth_type_store = last_v2_auth_type_ref.clone();
                    async move {
                        if let Some(val) = headers
                            .get("authorization-type")
                            .and_then(|v| v.to_str().ok())
                        {
                            *auth_type_store.lock() = val.to_string();
                        }
                        Json(json!({ "received": body }))
                    }
                }),
            );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, mock_app).await;
        });

        let client = ChallongeApiClient::new().with_endpoints(
            format!("http://{}/v2.1", addr),
            format!("http://{}/v1", addr),
        );

        let res = client
            .request_challonge("/tournaments.json", "header.payload.sig", "GET", None)
            .await
            .unwrap();
        assert_eq!(v2_hits.load(Ordering::SeqCst), 1);
        assert_eq!(v1_hits.load(Ordering::SeqCst), 1);
        assert_eq!(*last_v1_auth.lock(), "Bearer header.payload.sig");
        let parsed = parse_recent_tournaments(&res);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].slug, "fallback_cup");

        let dual_body = json!({
            "v1": { "match": { "winner_id": "101", "scores_csv": "2-1" } },
            "v2": { "data": { "type": "Match" } }
        });
        client
            .request_challonge(
                "/tournaments/fallback_cup/matches/10.json",
                "my_v1_api_key",
                "PUT",
                Some(&dual_body),
            )
            .await
            .unwrap();
        assert_eq!(v2_hits.load(Ordering::SeqCst), 1);
        assert_eq!(*last_v1_query.lock(), "api_key=my_v1_api_key");
        assert_eq!(
            *last_v1_body.lock(),
            json!({ "match": { "winner_id": "101", "scores_csv": "2-1" } })
        );

        let v2_reset_body = json!({
            "data": { "type": "TournamentState", "attributes": { "state": "reset" } }
        });
        let fallback_res = client
            .request_challonge_versioned(
                ChallongeRequestSpec {
                    method: "PUT",
                    path: "/tournaments/fallback_cup/change_state.json",
                    body: Some(&v2_reset_body),
                },
                ChallongeRequestSpec {
                    method: "POST",
                    path: "/tournaments/fallback_cup/reset.json",
                    body: None,
                },
                "my_v1_api_key",
            )
            .await
            .unwrap();
        assert_eq!(*last_v2_auth_type.lock(), "v1");
        assert_eq!(fallback_res["received"], v2_reset_body);
    }

    #[test]
    fn parse_stations_handles_jsonapi_list_and_single_station_payloads() {
        let list_payload = json!({
            "data": [
                {
                    "id": "801",
                    "type": "station",
                    "attributes": {
                        "name": "Setup 1",
                        "match_id": 1001,
                        "stream_url": "https://twitch.tv/main"
                    }
                },
                {
                    "id": "802",
                    "type": "station",
                    "attributes": {
                        "name": "Setup 2",
                        "match_id": null
                    }
                },
                {
                    "id": "803",
                    "type": "station",
                    "attributes": {
                        "name": "Setup 3",
                        "match_id": 0
                    },
                    "relationships": {
                        "match": {
                            "data": { "id": "1003", "type": "match" }
                        }
                    }
                }
            ]
        });

        let parsed = parse_stations(&list_payload);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].id, "801");
        assert_eq!(parsed[0].name, "Setup 1");
        assert_eq!(parsed[0].match_id.as_deref(), Some("1001"));
        assert_eq!(
            parsed[0].stream_url.as_deref(),
            Some("https://twitch.tv/main")
        );
        assert_eq!(parsed[1].match_id, None);
        assert_eq!(parsed[2].match_id.as_deref(), Some("1003"));
    }

    #[tokio::test]
    async fn challonge_service_creates_assigns_moves_and_clears_stations_with_api_key_and_oauth() {
        #[derive(Clone)]
        struct StationRecord {
            id: String,
            name: String,
            match_id: Option<i64>,
        }

        let stations_state = Arc::new(parking_lot::Mutex::new(vec![StationRecord {
            id: "10".to_string(),
            name: "Main Stream".to_string(),
            match_id: Some(501),
        }]));
        let next_id = Arc::new(AtomicUsize::new(11));
        let auth_headers = Arc::new(parking_lot::Mutex::new(Vec::<(String, String)>::new()));

        let st_get = stations_state.clone();
        let st_post = stations_state.clone();
        let st_put = stations_state.clone();
        let auth_get = auth_headers.clone();
        let auth_post = auth_headers.clone();

        let mock_app = Router::new()
            .route(
                "/v2.1/tournaments/cup/stations.json",
                get(move |headers: HeaderMap| {
                    let st = st_get.clone();
                    let auth = auth_get.clone();
                    async move {
                        assert_eq!(
                            headers.get("content-type").and_then(|v| v.to_str().ok()),
                            Some("application/vnd.api+json")
                        );
                        let a_type = headers
                            .get("authorization-type")
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or("")
                            .to_string();
                        let a_val = headers
                            .get("authorization")
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or("")
                            .to_string();
                        auth.lock().push((a_type, a_val));
                        let list: Vec<Value> = st
                            .lock()
                            .iter()
                            .map(|s| {
                                json!({
                                    "id": s.id,
                                    "type": "station",
                                    "attributes": {
                                        "name": s.name,
                                        "match_id": s.match_id
                                    }
                                })
                            })
                            .collect();
                        Json(json!({ "data": list }))
                    }
                })
                .post(move |headers: HeaderMap, Json(body): Json<Value>| {
                    let st = st_post.clone();
                    let next = next_id.clone();
                    let auth = auth_post.clone();
                    async move {
                        assert_eq!(
                            headers.get("content-type").and_then(|v| v.to_str().ok()),
                            Some("application/vnd.api+json")
                        );
                        let a_type = headers
                            .get("authorization-type")
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or("")
                            .to_string();
                        let a_val = headers
                            .get("authorization")
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or("")
                            .to_string();
                        auth.lock().push((a_type, a_val));
                        let name = body["data"]["attributes"]["name"]
                            .as_str()
                            .unwrap_or("")
                            .to_string();
                        let id = next.fetch_add(1, Ordering::SeqCst).to_string();
                        st.lock().push(StationRecord {
                            id: id.clone(),
                            name: name.clone(),
                            match_id: None,
                        });
                        Json(json!({
                            "data": {
                                "id": id,
                                "type": "station",
                                "attributes": { "name": name, "match_id": null }
                            }
                        }))
                    }
                }),
            )
            .route(
                "/v2.1/tournaments/cup/stations/{station_file}",
                put(
                    move |axum::extract::Path(station_file): axum::extract::Path<String>,
                          Json(body): Json<Value>| {
                        let st = st_put.clone();
                        async move {
                            let station_id = station_file.trim_end_matches(".json");
                            let match_id = body["data"]["attributes"]["match_id"].as_i64();
                            let mut guard = st.lock();
                            let found = guard.iter_mut().find(|s| s.id == station_id).unwrap();
                            found.match_id = match_id;
                            Json(json!({
                                "data": {
                                    "id": found.id,
                                    "type": "station",
                                    "attributes": { "name": found.name, "match_id": found.match_id }
                                }
                            }))
                        }
                    },
                ),
            );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, mock_app).await;
        });

        let api_client = ChallongeApiClient::new().with_endpoints(
            format!("http://{}/v2.1", addr),
            format!("http://{}/v1", addr),
        );
        let temp_dir =
            std::env::temp_dir().join(format!("scoreko_challonge_st_{}", std::process::id()));
        let bundle_config = Arc::new(BundleConfig::default());
        let replicants = Arc::new(ReplicantStore::new(temp_dir.clone(), &bundle_config).unwrap());
        let token_store = Arc::new(TokenStore::new(
            replicants.clone(),
            temp_dir.join("key.txt"),
        ));
        let oauth_server = Arc::new(OAuthServer::default_challonge(9090));
        let service = ChallongeService::new(replicants, bundle_config, token_store, oauth_server)
            .with_api_client(api_client);

        let updated = service
            .assign_station("cup", "501", Some("Setup 1"), "my_api_key")
            .await
            .unwrap();
        assert_eq!(updated.len(), 2);
        let main = updated.iter().find(|s| s.name == "Main Stream").unwrap();
        let setup1 = updated.iter().find(|s| s.name == "Setup 1").unwrap();
        assert_eq!(main.match_id, None);
        assert_eq!(setup1.match_id.as_deref(), Some("501"));
        assert!(auth_headers
            .lock()
            .iter()
            .any(|(t, v)| t == "v1" && v == "my_api_key"));

        let cleared = service
            .assign_station("cup", "501", None, "header.payload.sig")
            .await
            .unwrap();
        assert!(cleared.iter().all(|s| s.match_id.is_none()));
        assert!(auth_headers
            .lock()
            .iter()
            .any(|(t, v)| t == "v2" && v == "Bearer header.payload.sig"));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn parse_tournament_details_extracts_v1_and_v2_fields() {
        let v1_payload = json!({
            "tournament": {
                "id": 999,
                "name": "Friday Local #12",
                "url": "friday_local_12",
                "state": "underway",
                "tournament_type": "double elimination",
                "game_name": "Street Fighter 6",
                "participants_count": 16,
                "progress_meter": 45,
                "check_in_duration": 30,
                "open_signup": true
            }
        });

        let details = parse_tournament_details(&v1_payload).unwrap();
        assert_eq!(details.id, "999");
        assert_eq!(details.name, "Friday Local #12");
        assert_eq!(details.slug, "friday_local_12");
        assert_eq!(details.state, "underway");
        assert_eq!(details.progress_meter, Some(45));
        assert_eq!(details.check_in_duration, Some(30));
        assert_eq!(
            details.full_challonge_url.as_deref(),
            Some("https://challonge.com/friday_local_12")
        );

        let participants_payload = json!([
            {
                "participant": {
                    "id": 10,
                    "name": "BST | Daigo",
                    "seed": 1,
                    "final_rank": 1,
                    "checked_in": true,
                    "attached_participatable_portrait_url": "//assets.challonge.com/users/avatars/10/daigo.png"
                }
            }
        ]);
        let players = parse_imported_players(&participants_payload);
        assert_eq!(players.len(), 1);
        assert_eq!(players[0].final_rank, Some(1));
        assert_eq!(players[0].checked_in, Some(true));
        assert_eq!(
            players[0].avatar_url.as_deref(),
            Some("https://assets.challonge.com/users/avatars/10/daigo.png")
        );
    }

    #[tokio::test]
    async fn report_match_sends_both_participants_in_v2_and_supports_v1_with_fallback() {
        use axum::extract::State;
        use axum::http::{HeaderMap, StatusCode};
        use axum::routing::put;
        use axum::{Json, Router};
        use parking_lot::Mutex;

        #[derive(Clone)]
        struct MockState {
            v2_bodies: Arc<Mutex<Vec<(String, Value)>>>,
            v1_bodies: Arc<Mutex<Vec<Value>>>,
            fail_v1_with_422: Arc<Mutex<bool>>,
        }

        let state = MockState {
            v2_bodies: Arc::new(Mutex::new(Vec::new())),
            v1_bodies: Arc::new(Mutex::new(Vec::new())),
            fail_v1_with_422: Arc::new(Mutex::new(false)),
        };

        let app =
            Router::new()
                .route(
                    "/v2.1/tournaments/{slug}/matches/{id}",
                    put(
                        |State(st): State<MockState>,
                         headers: HeaderMap,
                         Json(body): Json<Value>| async move {
                            let auth_type = headers
                                .get("authorization-type")
                                .and_then(|v| v.to_str().ok())
                                .unwrap_or("")
                                .to_string();
                            st.v2_bodies.lock().push((auth_type, body));
                            (StatusCode::OK, Json(json!({ "data": { "id": "501" } })))
                        },
                    ),
                )
                .route(
                    "/v1/tournaments/{slug}/matches/{id}",
                    put(
                        |State(st): State<MockState>, Json(body): Json<Value>| async move {
                            st.v1_bodies.lock().push(body);
                            if *st.fail_v1_with_422.lock() {
                                return (
                                    StatusCode::UNPROCESSABLE_ENTITY,
                                    Json(json!({ "errors": ["invalid score"] })),
                                );
                            }
                            (StatusCode::OK, Json(json!({ "match": { "id": 501 } })))
                        },
                    ),
                )
                .with_state(state.clone());

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let api_client = ChallongeApiClient::new().with_endpoints(
            format!("http://{}/v2.1", addr),
            format!("http://{}/v1", addr),
        );
        let temp_dir =
            std::env::temp_dir().join(format!("scoreko_challonge_report_{}", std::process::id()));
        let bundle_config = Arc::new(BundleConfig::default());
        let replicants = Arc::new(ReplicantStore::new(temp_dir.clone(), &bundle_config).unwrap());
        let token_store = Arc::new(TokenStore::new(
            replicants.clone(),
            temp_dir.join("key.txt"),
        ));
        let oauth_server = Arc::new(OAuthServer::default_challonge(9090));
        let service = ChallongeService::new(replicants, bundle_config, token_store, oauth_server)
            .with_api_client(api_client);

        service
            .report_match(
                "cup",
                "501",
                "101",
                "0--1",
                Some("101"),
                Some("102"),
                "header.payload.sig",
            )
            .await
            .unwrap();

        {
            let v2_calls = state.v2_bodies.lock();
            assert_eq!(v2_calls.len(), 1);
            assert_eq!(v2_calls[0].0, "v2");
            let entries = v2_calls[0].1["data"]["attributes"]["match"]
                .as_array()
                .unwrap();
            assert_eq!(entries.len(), 2);
            assert_eq!(entries[0]["participant_id"], "101");
            assert_eq!(entries[0]["score_set"], "0");
            assert_eq!(entries[0]["advancing"], true);
            assert_eq!(entries[1]["participant_id"], "102");
            assert_eq!(entries[1]["score_set"], "-1");
            assert_eq!(entries[1]["advancing"], false);
        }

        service
            .report_match(
                "cup",
                "501",
                "102",
                "-1-0",
                Some("101"),
                Some("102"),
                "my_v1_api_key",
            )
            .await
            .unwrap();

        {
            let v1_calls = state.v1_bodies.lock();
            assert_eq!(v1_calls.len(), 1);
            assert_eq!(v1_calls[0]["match"]["winner_id"], "102");
            assert_eq!(v1_calls[0]["match"]["scores_csv"], "-1-0");
        }

        *state.fail_v1_with_422.lock() = true;
        service
            .report_match(
                "cup",
                "501",
                "101",
                "0--1",
                Some("101"),
                Some("102"),
                "my_v1_api_key",
            )
            .await
            .unwrap();

        {
            let v2_calls = state.v2_bodies.lock();
            assert_eq!(v2_calls.len(), 2);
            assert_eq!(v2_calls[1].0, "v1");
            let entries = v2_calls[1].1["data"]["attributes"]["match"]
                .as_array()
                .unwrap();
            assert_eq!(entries[0]["score_set"], "0");
            assert_eq!(entries[1]["score_set"], "-1");
        }

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[tokio::test]
    async fn fetch_recent_tournaments_sorts_iso_dates_newest_first_and_keeps_top_20() {
        let mut raw_tournaments = Vec::new();
        for idx in 1..=25 {
            let day = format!("{:02}", idx);
            let mut attrs = json!({
                "name": format!("Cup {}", idx),
                "url": format!("cup_{}", idx),
                "timestamps": {
                    "created_at": format!("2026-01-{}T12:00:00Z", day)
                }
            });
            if idx % 2 == 0 {
                attrs["timestamps"]["started_at"] = json!(format!("2026-01-{}T18:00:00Z", day));
            }
            raw_tournaments.push(json!({
                "id": idx.to_string(),
                "type": "tournament",
                "attributes": attrs
            }));
        }

        let payload = json!({ "data": raw_tournaments });
        let app = Router::new().route(
            "/v2.1/tournaments.json",
            get(move || {
                let body = payload.clone();
                async move { Json(body) }
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let api_client = ChallongeApiClient::new().with_endpoints(
            format!("http://{}/v2.1", addr),
            format!("http://{}/v1", addr),
        );
        let temp_dir =
            std::env::temp_dir().join(format!("scoreko_challonge_recent_{}", std::process::id()));
        let bundle_config = Arc::new(BundleConfig::default());
        let replicants = Arc::new(ReplicantStore::new(temp_dir.clone(), &bundle_config).unwrap());
        let token_store = Arc::new(TokenStore::new(
            replicants.clone(),
            temp_dir.join("key.txt"),
        ));
        let oauth_server = Arc::new(OAuthServer::default_challonge(9090));
        let service = ChallongeService::new(replicants, bundle_config, token_store, oauth_server)
            .with_api_client(api_client);

        let recent = service
            .fetch_recent_tournaments("header.payload.sig")
            .await
            .unwrap();
        assert_eq!(recent.len(), RECENT_TOURNAMENTS_LIMIT);
        assert_eq!(recent[0].slug, "cup_25");
        assert_eq!(recent[1].slug, "cup_24");
        assert_eq!(recent[19].slug, "cup_6");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[tokio::test]
    async fn fetch_matches_reuses_cached_participants_and_stations_across_polls() {
        let matches_hits = Arc::new(AtomicUsize::new(0));
        let participants_hits = Arc::new(AtomicUsize::new(0));
        let stations_hits = Arc::new(AtomicUsize::new(0));

        let m_hits = matches_hits.clone();
        let p_hits = participants_hits.clone();
        let s_hits = stations_hits.clone();

        let app = Router::new()
            .route(
                "/v2.1/tournaments/cup/matches.json",
                get(move || {
                    let hits = m_hits.clone();
                    async move {
                        hits.fetch_add(1, Ordering::SeqCst);
                        Json(json!({
                            "data": [
                                {
                                    "id": "9001",
                                    "type": "match",
                                    "attributes": {
                                        "state": "open",
                                        "round": 1,
                                        "points_by_participant": [
                                            { "participant_id": 501, "scores": [] },
                                            { "participant_id": 502, "scores": [] }
                                        ]
                                    }
                                }
                            ]
                        }))
                    }
                }),
            )
            .route(
                "/v2.1/tournaments/cup/participants.json",
                get(move || {
                    let hits = p_hits.clone();
                    async move {
                        hits.fetch_add(1, Ordering::SeqCst);
                        Json(json!({
                            "data": [
                                { "id": "501", "attributes": { "name": "Daigo" } },
                                { "id": "502", "attributes": { "name": "Tokido" } }
                            ]
                        }))
                    }
                }),
            )
            .route(
                "/v2.1/tournaments/cup/stations.json",
                get(move || {
                    let hits = s_hits.clone();
                    async move {
                        hits.fetch_add(1, Ordering::SeqCst);
                        Json(json!({
                            "data": [
                                {
                                    "id": "10",
                                    "type": "station",
                                    "attributes": { "name": "Stream 1", "match_id": 9001 }
                                }
                            ]
                        }))
                    }
                }),
            );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let api_client = ChallongeApiClient::new().with_endpoints(
            format!("http://{}/v2.1", addr),
            format!("http://{}/v1", addr),
        );
        let temp_dir =
            std::env::temp_dir().join(format!("scoreko_challonge_poll_{}", std::process::id()));
        let bundle_config = Arc::new(BundleConfig::default());
        let replicants = Arc::new(ReplicantStore::new(temp_dir.clone(), &bundle_config).unwrap());
        let token_store = Arc::new(TokenStore::new(
            replicants.clone(),
            temp_dir.join("key.txt"),
        ));
        let oauth_server = Arc::new(OAuthServer::default_challonge(9090));
        let service = ChallongeService::new(replicants, bundle_config, token_store, oauth_server)
            .with_api_client(api_client);

        let first = service
            .fetch_matches("cup", "header.payload.sig")
            .await
            .unwrap();
        assert_eq!(first[0].player1.as_ref().unwrap().gamertag, "Daigo");
        assert_eq!(first[0].station_name.as_deref(), Some("Stream 1"));

        let stations = service
            .fetch_stations("cup", "header.payload.sig")
            .await
            .unwrap();
        assert_eq!(stations.len(), 1);
        assert_eq!(stations_hits.load(Ordering::SeqCst), 1);

        service
            .request_cache
            .invalidate_exact("challonge:matches:cup");
        let second = service
            .fetch_matches("cup", "header.payload.sig")
            .await
            .unwrap();
        assert_eq!(second[0].player1.as_ref().unwrap().gamertag, "Daigo");
        assert_eq!(second[0].station_name.as_deref(), Some("Stream 1"));
        assert_eq!(matches_hits.load(Ordering::SeqCst), 2);
        assert_eq!(participants_hits.load(Ordering::SeqCst), 1);
        assert_eq!(stations_hits.load(Ordering::SeqCst), 1);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[tokio::test]
    async fn fetch_tournament_players_caps_persisted_participants_map() {
        let app = Router::new().route(
            "/v2.1/tournaments/cup/participants.json",
            get(|| async {
                Json(json!({
                    "data": [
                        { "id": "900001", "attributes": { "name": "NewestOne" } },
                        { "id": "900002", "attributes": { "name": "NewestTwo" } }
                    ]
                }))
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let api_client = ChallongeApiClient::new().with_endpoints(
            format!("http://{}/v2.1", addr),
            format!("http://{}/v1", addr),
        );
        let temp_dir =
            std::env::temp_dir().join(format!("scoreko_challonge_cap_{}", std::process::id()));
        let bundle_config = Arc::new(BundleConfig::default());
        let replicants = Arc::new(ReplicantStore::new(temp_dir.clone(), &bundle_config).unwrap());
        replicants
            .mutate("challongeParticipantsMap", |val| {
                let obj = val.as_object_mut().unwrap();
                for id in 1..=(MAX_PARTICIPANTS_MAP_ENTRIES + 25) {
                    obj.insert(
                        id.to_string(),
                        json!({ "id": id.to_string(), "gamertag": format!("Old{}", id) }),
                    );
                }
            })
            .unwrap();

        let token_store = Arc::new(TokenStore::new(
            replicants.clone(),
            temp_dir.join("key.txt"),
        ));
        let oauth_server = Arc::new(OAuthServer::default_challonge(9090));
        let service =
            ChallongeService::new(replicants.clone(), bundle_config, token_store, oauth_server)
                .with_api_client(api_client);

        let players = service
            .fetch_tournament_players("cup", "header.payload.sig")
            .await
            .unwrap();
        assert_eq!(players.len(), 2);

        let map = replicants
            .get("challongeParticipantsMap")
            .unwrap()
            .as_object()
            .unwrap()
            .clone();
        assert_eq!(map.len(), MAX_PARTICIPANTS_MAP_ENTRIES);
        assert!(map.contains_key("900001"));
        assert!(map.contains_key("900002"));
        assert!(!map.contains_key("1"));
        assert!(!map.contains_key("27"));
        assert!(map.contains_key("28"));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
