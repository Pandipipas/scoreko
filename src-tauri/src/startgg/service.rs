use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use anyhow::anyhow;
use futures_util::stream::{self, StreamExt, TryStreamExt};
use ring::digest::{digest, SHA256};
use serde_json::{json, Value};
use tracing::warn;

use crate::config::BundleConfig;
use crate::player_history::{
    build_history_key, HistoryParticipant, HistorySet, TournamentHistoryRecord,
};
use crate::replicants::ReplicantStore;
use crate::startgg::api::{StartggApiClient, PARTICIPANTS_PAGE_SIZE, RECENT_TOURNAMENTS_LIMIT};
use crate::startgg::mapping::{
    format_station_name, map_participant, map_participant_profile, map_player_profile, map_set,
    map_standing, map_stream_queue_set, map_user_profile,
};
use crate::startgg::oauth::{
    exchange_oauth_code_for_token, get_oauth_mode_with_proxy, OAUTH_PROXY_BASE_URL,
    STARTGG_OAUTH_TOKEN_ENDPOINTS,
};
use crate::startgg::queries::{
    ADMIN_TOURNAMENTS_HISTORY_QUERY, ASSIGN_STATION_MUTATION, ASSIGN_STREAM_MUTATION,
    DELETE_STATION_MUTATION, EVENT_PHASES_QUERY, EVENT_STANDINGS_QUERY, GET_SET_FOR_REPORT_QUERY,
    GROUP_SETS_QUERY, HISTORY_EVENT_SETS_QUERY, HISTORY_EVENT_STANDINGS_QUERY,
    MARK_SET_CALLED_MUTATION, MARK_SET_IN_PROGRESS_MUTATION, PHASE_GROUPS_QUERY, PHASE_SEEDS_QUERY,
    PLAYER_BY_ID_QUERY, RECENT_TOURNAMENTS_QUERY, REPORT_SET_MUTATION, RESET_SET_MUTATION,
    SEARCH_TOURNAMENT_PARTICIPANTS_QUERY, STREAM_QUEUE_QUERY, TOURNAMENT_DETAILS_QUERY,
    TOURNAMENT_EVENTS_QUERY, TOURNAMENT_PARTICIPANTS_QUERY, TOURNAMENT_STATIONS_QUERY,
    UPDATE_PHASE_SEEDING_MUTATION, UPSERT_STATION_MUTATION, USER_BY_SLUG_QUERY,
};
use crate::startgg::{
    BracketEvent, BracketPhase, BracketPhaseGroup, BracketSet, BracketStanding, ImportedPlayer,
    OAuthMode, PhaseSeedEntry, RecentTournament, StartGGAdminTournamentsHistoryResponse,
    StartGGAssignStationResponse, StartGGAssignStreamResponse, StartGGEventPhasesResponse,
    StartGGEventStandingsResponse, StartGGHistoryEvent, StartGGHistoryEventSetsResponse,
    StartGGHistoryEventStandingsResponse, StartGGHistorySetNode, StartGGHistoryStandingNode,
    StartGGHistoryTournament, StartGGParticipantNode, StartGGPhaseGroupSetsResponse,
    StartGGPhaseGroupsResponse, StartGGPhaseSeedsResponse, StartGGPlayerByIdResponse,
    StartGGProfileLookup, StartGGRecentTournamentsResponse, StartGGReportSetResponse,
    StartGGSeedNode, StartGGStationNode, StartGGStreamQueueResponse, StartGGTournamentDetails,
    StartGGTournamentDetailsResponse, StartGGTournamentEventsResponse,
    StartGGTournamentParticipantsResponse, StartGGTournamentStationsResponse,
    StartGGUpsertStationResponse, StartGGUserBySlugResponse, StreamQueueItem, StreamQueueStream,
    TournamentStation, UpdateSeedMappingInput,
};
use crate::util::cache::RequestCache;
use crate::util::oauth_server::OAuthServer;
use crate::util::token_store::{hex_encode, TokenStore};

const PAGE_FETCH_CONCURRENCY: usize = 4;
const ENRICH_TOURNAMENTS_LIMIT: usize = RECENT_TOURNAMENTS_LIMIT;
const MAX_ENRICH_PAGES_PER_TOURNAMENT: i64 = 3;
const MAX_ENRICH_EXTRA_PAGE_REQUESTS: usize = 18;
const ENRICH_INDEX_TTL_MS: u64 = 10 * 60 * 1000;
const ENRICH_TIMEOUT_SECS: u64 = 8;

pub struct StartggService {
    pub replicants: Arc<ReplicantStore>,
    pub bundle_config: Arc<BundleConfig>,
    pub token_store: Arc<TokenStore>,
    pub oauth_server: Arc<OAuthServer>,
    pub api_client: StartggApiClient,
    pub request_cache: Arc<RequestCache>,
    pub proxy_base_url: String,
    pub token_endpoints: Vec<String>,
}

impl StartggService {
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
            api_client: StartggApiClient::new(),
            request_cache: Arc::new(RequestCache::new(5 * 60 * 1000, 100)),
            proxy_base_url: crate::config::resolve_oauth_proxy_base_url(OAUTH_PROXY_BASE_URL),
            token_endpoints: STARTGG_OAUTH_TOKEN_ENDPOINTS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
        };
        service.configure_oauth_exchange();
        service
    }

    pub fn with_api_client(mut self, api_client: StartggApiClient) -> Self {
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
        let token_endpoints = self.token_endpoints.clone();

        self.oauth_server
            .set_exchange_token_fn(Arc::new(move |code, redirect_uri, _cfg| {
                let http_client = http_client.clone();
                let mode = get_oauth_mode_with_proxy(&bundle_config, &proxy_base_url);
                let token_endpoints = token_endpoints.clone();
                Box::pin(async move {
                    exchange_oauth_code_for_token(
                        &http_client,
                        &mode,
                        &token_endpoints,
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
            "start.gg",
            "startgg",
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
            .wrap("startgg:tournaments", 5 * 60 * 1000, move || async move {
                let data: StartGGRecentTournamentsResponse = api_client
                    .request_startgg(
                        RECENT_TOURNAMENTS_QUERY,
                        json!({ "perPage": RECENT_TOURNAMENTS_LIMIT }),
                        &token_owned,
                        3,
                    )
                    .await
                    .map_err(|e| anyhow!(e))?;

                let mut tournaments: Vec<RecentTournament> = data
                    .current_user
                    .and_then(|u| u.tournaments)
                    .map(|t| t.nodes)
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|item| {
                        let slug = item.slug.unwrap_or_default();
                        (!slug.is_empty()).then(|| RecentTournament {
                            id: item.id,
                            name: item.name.unwrap_or_default(),
                            slug,
                            start_at: item.start_at,
                            end_at: item.end_at,
                        })
                    })
                    .collect();

                tournaments.sort_by_key(|a| std::cmp::Reverse(a.start_at.unwrap_or(0)));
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
        let first_page_data: StartGGTournamentParticipantsResponse = self
            .api_client
            .request_startgg(
                TOURNAMENT_PARTICIPANTS_QUERY,
                json!({
                    "slug": slug,
                    "page": 1,
                    "perPage": PARTICIPANTS_PAGE_SIZE,
                }),
                token,
                3,
            )
            .await?;

        let Some(tournament) = first_page_data.tournament else {
            return Err("Tournament not found".to_string());
        };

        const MAX_PARTICIPANT_PAGES: i64 = 50;
        let api_total_pages = tournament.participants.page_info.total_pages.unwrap_or(1);
        let total_pages = api_total_pages.clamp(1, MAX_PARTICIPANT_PAGES);

        let mut order: Vec<String> = Vec::new();
        let mut players_map: HashMap<String, ImportedPlayer> = HashMap::new();

        let mut process_nodes = |nodes: &[StartGGParticipantNode]| {
            for participant in nodes {
                if let Some(p) = map_participant(participant) {
                    if !players_map.contains_key(&p.id) {
                        order.push(p.id.clone());
                    }
                    players_map.insert(p.id.clone(), p);
                }
            }
        };

        process_nodes(&tournament.participants.nodes);

        if total_pages > 1 {
            let pages_results: Vec<StartGGTournamentParticipantsResponse> =
                stream::iter(2..=total_pages)
                    .map(|p| {
                        let api_client = self.api_client.clone();
                        let slug_owned = slug.to_string();
                        let token_owned = token.to_string();
                        async move {
                            api_client
                                .request_startgg::<StartGGTournamentParticipantsResponse>(
                                    TOURNAMENT_PARTICIPANTS_QUERY,
                                    json!({
                                        "slug": slug_owned,
                                        "page": p,
                                        "perPage": PARTICIPANTS_PAGE_SIZE,
                                    }),
                                    &token_owned,
                                    3,
                                )
                                .await
                        }
                    })
                    .buffered(PAGE_FETCH_CONCURRENCY)
                    .try_collect()
                    .await?;
            for page_data in pages_results {
                if let Some(t) = page_data.tournament {
                    process_nodes(&t.participants.nodes);
                }
            }
        }

        let players = order
            .into_iter()
            .filter_map(|id| players_map.remove(&id))
            .collect();

        Ok(players)
    }

    pub async fn fetch_events(&self, slug: &str, token: &str) -> Result<Vec<BracketEvent>, String> {
        let cache_key = format!("startgg:events:{}", slug);
        let api_client = self.api_client.clone();
        let slug_owned = slug.to_string();
        let token_owned = token.to_string();

        self.request_cache
            .wrap(&cache_key, 30 * 60 * 1000, move || async move {
                let data: StartGGTournamentEventsResponse = api_client
                    .request_startgg(
                        TOURNAMENT_EVENTS_QUERY,
                        json!({ "slug": slug_owned }),
                        &token_owned,
                        3,
                    )
                    .await
                    .map_err(|e| anyhow!(e))?;

                let events = data
                    .tournament
                    .and_then(|t| t.events)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|e| BracketEvent {
                        id: e.id.to_string(),
                        name: e.name,
                    })
                    .collect();

                Ok(events)
            })
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn fetch_phases(
        &self,
        event_id: &str,
        token: &str,
    ) -> Result<Vec<BracketPhase>, String> {
        let cache_key = format!("startgg:phases:{}", event_id);
        let api_client = self.api_client.clone();
        let event_id_owned = event_id.to_string();
        let token_owned = token.to_string();

        self.request_cache
            .wrap(&cache_key, 30 * 60 * 1000, move || async move {
                let data: StartGGEventPhasesResponse = api_client
                    .request_startgg(
                        EVENT_PHASES_QUERY,
                        json!({ "eventId": event_id_owned }),
                        &token_owned,
                        3,
                    )
                    .await
                    .map_err(|e| anyhow!(e))?;

                let phases = data
                    .event
                    .and_then(|e| e.phases)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|p| BracketPhase {
                        id: p.id.to_string(),
                        name: p.name,
                    })
                    .collect();

                Ok(phases)
            })
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn fetch_groups(
        &self,
        phase_id: &str,
        token: &str,
    ) -> Result<Vec<BracketPhaseGroup>, String> {
        let cache_key = format!("startgg:groups:{}", phase_id);
        let api_client = self.api_client.clone();
        let phase_id_owned = phase_id.to_string();
        let token_owned = token.to_string();

        self.request_cache
            .wrap(&cache_key, 30 * 60 * 1000, move || async move {
                let data: StartGGPhaseGroupsResponse = api_client
                    .request_startgg(
                        PHASE_GROUPS_QUERY,
                        json!({ "phaseId": phase_id_owned }),
                        &token_owned,
                        3,
                    )
                    .await
                    .map_err(|e| anyhow!(e))?;

                let groups = data
                    .phase
                    .and_then(|p| p.phase_groups)
                    .map(|pg| pg.nodes)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|g| BracketPhaseGroup {
                        id: g.id.to_string(),
                        name: format!("Pool {}", g.display_identifier),
                    })
                    .collect();

                Ok(groups)
            })
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn fetch_sets(
        &self,
        phase_group_id: &str,
        token: &str,
    ) -> Result<Vec<BracketSet>, String> {
        let cache_key = format!("startgg:sets:{}", phase_group_id);
        let api_client = self.api_client.clone();
        let phase_group_id_owned = phase_group_id.to_string();
        let token_owned = token.to_string();

        self.request_cache
            .wrap(&cache_key, 30 * 1000, move || async move {
                let first_page_data: StartGGPhaseGroupSetsResponse = api_client
                    .request_startgg(
                        GROUP_SETS_QUERY,
                        json!({
                            "phaseGroupId": phase_group_id_owned,
                            "page": 1,
                        }),
                        &token_owned,
                        3,
                    )
                    .await
                    .map_err(|e| anyhow!(e))?;

                let Some(phase_group) = first_page_data.phase_group else {
                    return Ok(Vec::new());
                };

                const MAX_SET_PAGES: i64 = 20;
                let total_pages = phase_group
                    .sets
                    .page_info
                    .total_pages
                    .unwrap_or(1)
                    .clamp(1, MAX_SET_PAGES);
                let mut sets_acc: Vec<BracketSet> =
                    phase_group.sets.nodes.iter().map(map_set).collect();

                if total_pages > 1 {
                    let pages_results: Vec<StartGGPhaseGroupSetsResponse> =
                        stream::iter(2..=total_pages)
                            .map(|p| {
                                let api = api_client.clone();
                                let pg_id = phase_group_id_owned.clone();
                                let tok = token_owned.clone();
                                async move {
                                    api.request_startgg::<StartGGPhaseGroupSetsResponse>(
                                        GROUP_SETS_QUERY,
                                        json!({
                                            "phaseGroupId": pg_id,
                                            "page": p,
                                        }),
                                        &tok,
                                        3,
                                    )
                                    .await
                                }
                            })
                            .buffered(PAGE_FETCH_CONCURRENCY)
                            .try_collect()
                            .await
                            .map_err(|e| anyhow!(e))?;
                    for page_data in pages_results {
                        if let Some(pg) = page_data.phase_group {
                            sets_acc.extend(pg.sets.nodes.iter().map(map_set));
                        }
                    }
                }

                Ok(sets_acc)
            })
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn report_set(
        &self,
        set_id: &str,
        winner_participant_id: &str,
        scores_csv: &str,
        is_dq: bool,
        token: &str,
    ) -> Result<Value, String> {
        // Always resolve entrant IDs from the target set because a participant's entrant ID
        // differs across events in multi-event tournaments.
        let set_data: StartGGReportSetResponse = self
            .api_client
            .request_startgg(
                GET_SET_FOR_REPORT_QUERY,
                json!({ "setId": set_id }),
                token,
                3,
            )
            .await?;

        let slots = set_data.set.map(|s| s.slots).unwrap_or_default();
        let mut winner_entrant_id: Option<String> = None;
        let mut p1_entrant_id: Option<String> = None;
        let mut p2_entrant_id: Option<String> = None;

        if let Some(entrant0) = slots.first().and_then(|s| s.entrant.as_ref()) {
            let e1_id = entrant0.id.to_string();
            if e1_id == winner_participant_id
                || entrant0
                    .participants
                    .iter()
                    .any(|p| p.id.to_string() == winner_participant_id)
            {
                winner_entrant_id = Some(e1_id.clone());
            }
            p1_entrant_id = Some(e1_id);
        }

        if let Some(entrant1) = slots.get(1).and_then(|s| s.entrant.as_ref()) {
            let e2_id = entrant1.id.to_string();
            if e2_id == winner_participant_id
                || entrant1
                    .participants
                    .iter()
                    .any(|p| p.id.to_string() == winner_participant_id)
            {
                winner_entrant_id = Some(e2_id.clone());
            }
            p2_entrant_id = Some(e2_id);
        }

        let Some(winner_entrant_id) = winner_entrant_id else {
            return Err("Could not resolve winner entrant ID".to_string());
        };

        let mut game_data: Vec<Value> = Vec::new();
        if !is_dq && !scores_csv.is_empty() && scores_csv != "0-0" {
            let scores: Vec<&str> = scores_csv.split('-').collect();
            if scores.len() == 2 {
                if let (Some(ref p1_ent), Some(ref p2_ent)) = (&p1_entrant_id, &p2_entrant_id) {
                    let p1_score = scores[0].trim().parse::<i32>();
                    let p2_score = scores[1].trim().parse::<i32>();

                    let mut game_num = 1;
                    if let Ok(s1) = p1_score {
                        for _ in 0..s1.max(0) {
                            game_data.push(json!({
                                "winnerId": p1_ent,
                                "gameNum": game_num,
                            }));
                            game_num += 1;
                        }
                    }
                    if let Ok(s2) = p2_score {
                        for _ in 0..s2.max(0) {
                            game_data.push(json!({
                                "winnerId": p2_ent,
                                "gameNum": game_num,
                            }));
                            game_num += 1;
                        }
                    }
                }
            }
        }

        let mut variables = json!({
            "setId": set_id,
            "winnerId": winner_entrant_id,
        });
        if is_dq {
            if let Some(obj) = variables.as_object_mut() {
                obj.insert("isDQ".to_string(), json!(true));
            }
        } else if !game_data.is_empty() {
            if let Some(obj) = variables.as_object_mut() {
                obj.insert("gameData".to_string(), Value::Array(game_data));
            }
        }

        let _: Value = self
            .api_client
            .request_startgg(REPORT_SET_MUTATION, variables, token, 3)
            .await?;

        self.request_cache.invalidate("startgg:sets:");
        self.request_cache.invalidate("startgg:streamqueue:");
        self.request_cache.invalidate("startgg:standings:");
        Ok(json!({ "success": true }))
    }

    pub async fn fetch_stream_queue(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<Vec<StreamQueueItem>, String> {
        let cache_key = format!("startgg:streamqueue:{}", slug);
        let api_client = self.api_client.clone();
        let slug_owned = slug.to_string();
        let token_owned = token.to_string();

        self.request_cache
            .wrap(&cache_key, 30 * 1000, move || async move {
                let data: StartGGStreamQueueResponse = api_client
                    .request_startgg(
                        STREAM_QUEUE_QUERY,
                        json!({ "slug": slug_owned }),
                        &token_owned,
                        3,
                    )
                    .await
                    .map_err(|e| anyhow!(e))?;

                let queue = data
                    .tournament
                    .and_then(|t| t.stream_queue)
                    .unwrap_or_default();

                let items = queue
                    .into_iter()
                    .filter_map(|item| {
                        let stream = item.stream?;
                        let sets = item
                            .sets
                            .unwrap_or_default()
                            .iter()
                            .map(map_stream_queue_set)
                            .collect();

                        Some(StreamQueueItem {
                            stream: StreamQueueStream {
                                id: stream.id.to_string(),
                                stream_name: stream.stream_name.unwrap_or_default(),
                                stream_source: stream.stream_source.unwrap_or_default(),
                            },
                            sets,
                        })
                    })
                    .collect();

                Ok(items)
            })
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn fetch_event_standings(
        &self,
        event_id: &str,
        token: &str,
    ) -> Result<Vec<BracketStanding>, String> {
        let cache_key = format!("startgg:standings:{}", event_id);
        let api_client = self.api_client.clone();
        let event_id_owned = event_id.to_string();
        let token_owned = token.to_string();

        self.request_cache
            .wrap(&cache_key, 30 * 1000, move || async move {
                const PER_PAGE: i64 = 64;
                const MAX_PAGES: i64 = 4;

                let data: StartGGEventStandingsResponse = api_client
                    .request_startgg(
                        EVENT_STANDINGS_QUERY,
                        json!({
                            "eventId": event_id_owned,
                            "page": 1,
                            "perPage": PER_PAGE,
                        }),
                        &token_owned,
                        3,
                    )
                    .await
                    .map_err(|e| anyhow!(e))?;

                let conn = data.event.and_then(|e| e.standings);
                let total_pages = conn
                    .as_ref()
                    .and_then(|c| c.page_info.as_ref())
                    .and_then(|p| p.total_pages)
                    .unwrap_or(1)
                    .clamp(1, MAX_PAGES);

                let mut standings: Vec<BracketStanding> = conn
                    .map(|s| s.nodes)
                    .unwrap_or_default()
                    .iter()
                    .filter_map(map_standing)
                    .collect();

                if total_pages > 1 {
                    let pages: Vec<StartGGEventStandingsResponse> = stream::iter(2..=total_pages)
                        .map(|p| {
                            let api = api_client.clone();
                            let e_id = event_id_owned.clone();
                            let tok = token_owned.clone();
                            async move {
                                api.request_startgg::<StartGGEventStandingsResponse>(
                                    EVENT_STANDINGS_QUERY,
                                    json!({
                                        "eventId": e_id,
                                        "page": p,
                                        "perPage": PER_PAGE,
                                    }),
                                    &tok,
                                    3,
                                )
                                .await
                            }
                        })
                        .buffered(PAGE_FETCH_CONCURRENCY)
                        .try_collect()
                        .await
                        .map_err(|e| anyhow!(e))?;
                    for page in pages {
                        if let Some(s) = page.event.and_then(|e| e.standings) {
                            standings.extend(s.nodes.iter().filter_map(map_standing));
                        }
                    }
                }

                standings.sort_by_key(|a| a.placement);
                Ok(standings)
            })
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn reset_set(&self, set_id: &str, token: &str) -> Result<Value, String> {
        let _: Value = self
            .api_client
            .request_startgg(RESET_SET_MUTATION, json!({ "setId": set_id }), token, 3)
            .await?;

        self.request_cache.invalidate("startgg:sets:");
        Ok(json!({ "success": true }))
    }

    pub async fn mark_set_in_progress(&self, set_id: &str, token: &str) -> Result<Value, String> {
        let _: Value = self
            .api_client
            .request_startgg(
                MARK_SET_IN_PROGRESS_MUTATION,
                json!({ "setId": set_id }),
                token,
                3,
            )
            .await?;

        self.request_cache.invalidate("startgg:sets:");
        Ok(json!({ "success": true }))
    }

    pub async fn fetch_stations(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<Vec<TournamentStation>, String> {
        let cache_key = format!("startgg:stations:{}", slug);
        let api_client = self.api_client.clone();
        let slug_owned = slug.to_string();
        let token_owned = token.to_string();

        self.request_cache
            .wrap(&cache_key, 60 * 1000, move || async move {
                const PER_PAGE: i64 = 50;
                let first_page: StartGGTournamentStationsResponse = api_client
                    .request_startgg(
                        TOURNAMENT_STATIONS_QUERY,
                        json!({
                            "slug": slug_owned,
                            "page": 1,
                            "perPage": PER_PAGE,
                        }),
                        &token_owned,
                        3,
                    )
                    .await
                    .map_err(|e| anyhow!(e))?;

                let Some(conn) = first_page.tournament.and_then(|t| t.stations) else {
                    return Ok(Vec::new());
                };

                const MAX_STATION_PAGES: i64 = 20;
                let api_total_pages = conn
                    .page_info
                    .as_ref()
                    .and_then(|p| p.total_pages)
                    .unwrap_or(1)
                    .max(1);
                if api_total_pages > MAX_STATION_PAGES {
                    warn!(
                        "start.gg stations for {} reported {} pages; capping at {}",
                        slug_owned, api_total_pages, MAX_STATION_PAGES
                    );
                }
                let total_pages = api_total_pages.min(MAX_STATION_PAGES);

                let map_node = |node: &StartGGStationNode| -> Option<TournamentStation> {
                    let id = node.id.as_ref()?.to_string();
                    if id.is_empty() {
                        return None;
                    }
                    let name = format_station_name(Some(node))?;
                    let number = node.number.as_ref().and_then(|v| {
                        v.as_i64()
                            .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
                    });
                    Some(TournamentStation { id, name, number })
                };

                let mut stations: Vec<TournamentStation> =
                    conn.nodes.iter().filter_map(map_node).collect();

                if total_pages > 1 {
                    let pages: Vec<StartGGTournamentStationsResponse> =
                        stream::iter(2..=total_pages)
                            .map(|p| {
                                let api = api_client.clone();
                                let s_owned = slug_owned.clone();
                                let tok = token_owned.clone();
                                async move {
                                    api.request_startgg::<StartGGTournamentStationsResponse>(
                                        TOURNAMENT_STATIONS_QUERY,
                                        json!({
                                            "slug": s_owned,
                                            "page": p,
                                            "perPage": PER_PAGE,
                                        }),
                                        &tok,
                                        3,
                                    )
                                    .await
                                }
                            })
                            .buffered(PAGE_FETCH_CONCURRENCY)
                            .try_collect()
                            .await
                            .map_err(|e| anyhow!(e))?;
                    for page in pages {
                        if let Some(c) = page.tournament.and_then(|t| t.stations) {
                            stations.extend(c.nodes.iter().filter_map(map_node));
                        }
                    }
                }

                stations.sort_by_key(|s| (s.number.unwrap_or(i64::MAX), s.name.clone()));
                Ok(stations)
            })
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn assign_station(
        &self,
        set_id: &str,
        station_id: &str,
        token: &str,
    ) -> Result<Value, String> {
        let data: StartGGAssignStationResponse = self
            .api_client
            .request_startgg(
                ASSIGN_STATION_MUTATION,
                json!({
                    "setId": set_id,
                    "stationId": station_id,
                }),
                token,
                3,
            )
            .await?;

        let station_name = data
            .assign_station
            .as_ref()
            .and_then(|s| format_station_name(s.station.as_ref()));

        self.request_cache.invalidate("startgg:sets:");
        self.request_cache.invalidate("startgg:streamqueue:");
        Ok(json!({
            "success": true,
            "stationName": station_name,
        }))
    }

    pub async fn mark_set_called(&self, set_id: &str, token: &str) -> Result<Value, String> {
        let _: Value = self
            .api_client
            .request_startgg(
                MARK_SET_CALLED_MUTATION,
                json!({ "setId": set_id }),
                token,
                3,
            )
            .await?;

        self.request_cache.invalidate("startgg:sets:");
        self.request_cache.invalidate("startgg:streamqueue:");
        Ok(json!({ "success": true }))
    }

    pub async fn fetch_tournament_details(
        &self,
        slug: &str,
        token: &str,
    ) -> Result<StartGGTournamentDetails, String> {
        let cache_key = format!("startgg:details:{}", slug);
        let api_client = self.api_client.clone();
        let slug_owned = slug.to_string();
        let token_owned = token.to_string();

        self.request_cache
            .wrap(&cache_key, 2 * 60 * 1000, move || async move {
                let data: StartGGTournamentDetailsResponse = api_client
                    .request_startgg(
                        TOURNAMENT_DETAILS_QUERY,
                        json!({ "slug": slug_owned }),
                        &token_owned,
                        3,
                    )
                    .await
                    .map_err(|e| anyhow!(e))?;

                let Some(t) = data.tournament else {
                    return Err(anyhow!("Tournament not found"));
                };

                let streams = t
                    .streams
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|s| {
                        let name = s.stream_name.unwrap_or_default().trim().to_string();
                        (!name.is_empty()).then(|| StreamQueueStream {
                            id: s.id.to_string(),
                            stream_name: name,
                            stream_source: s.stream_source.unwrap_or_default(),
                        })
                    })
                    .collect();

                Ok(StartGGTournamentDetails {
                    id: t.id.to_string(),
                    name: t.name.unwrap_or_else(|| slug_owned.clone()),
                    slug: t.slug.unwrap_or(slug_owned),
                    url: t.url.map(|u| {
                        if u.starts_with("http") {
                            u
                        } else {
                            format!("https://www.start.gg{}", u)
                        }
                    }),
                    num_attendees: t.num_attendees,
                    state: t.state,
                    start_at: t.start_at,
                    end_at: t.end_at,
                    streams,
                })
            })
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn assign_stream(
        &self,
        set_id: &str,
        stream_id: &str,
        token: &str,
    ) -> Result<Value, String> {
        let data: StartGGAssignStreamResponse = self
            .api_client
            .request_startgg(
                ASSIGN_STREAM_MUTATION,
                json!({
                    "setId": set_id,
                    "streamId": stream_id,
                }),
                token,
                3,
            )
            .await?;

        let stream_name = data
            .assign_stream
            .as_ref()
            .and_then(|s| s.stream.as_ref())
            .and_then(|st| st.stream_name.clone());

        self.request_cache.invalidate("startgg:sets:");
        self.request_cache.invalidate("startgg:streamqueue:");
        Ok(json!({
            "success": true,
            "streamName": stream_name,
        }))
    }

    pub async fn fetch_phase_seeds(
        &self,
        phase_id: &str,
        token: &str,
    ) -> Result<Vec<PhaseSeedEntry>, String> {
        let cache_key = format!("startgg:seeds:{}", phase_id);
        let api_client = self.api_client.clone();
        let phase_id_owned = phase_id.to_string();
        let token_owned = token.to_string();

        self.request_cache
            .wrap(&cache_key, 30 * 1000, move || async move {
                const PER_PAGE: i64 = 64;
                const MAX_PAGES: i64 = 8;

                let first: StartGGPhaseSeedsResponse = api_client
                    .request_startgg(
                        PHASE_SEEDS_QUERY,
                        json!({
                            "phaseId": phase_id_owned,
                            "page": 1,
                            "perPage": PER_PAGE,
                        }),
                        &token_owned,
                        3,
                    )
                    .await
                    .map_err(|e| anyhow!(e))?;

                let Some(conn) = first.phase.and_then(|p| p.seeds) else {
                    return Ok(Vec::new());
                };

                let total_pages = conn
                    .page_info
                    .as_ref()
                    .and_then(|p| p.total_pages)
                    .unwrap_or(1)
                    .clamp(1, MAX_PAGES);

                let map_seed = |node: &StartGGSeedNode| -> Option<PhaseSeedEntry> {
                    let seed_num = node.seed_num?;
                    let entrant = node.entrant.as_ref()?;
                    let first_part = entrant.participants.first();
                    let gamertag = first_part
                        .map(|p| p.gamer_tag.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .or_else(|| entrant.name.as_deref().map(|s| s.trim().to_string()))
                        .unwrap_or_default();
                    if gamertag.is_empty() {
                        return None;
                    }
                    let team = first_part
                        .and_then(|p| p.prefix.as_deref())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string);
                    let entrant_name = entrant
                        .name
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| gamertag.clone());

                    Some(PhaseSeedEntry {
                        seed_id: node.id.to_string(),
                        seed_num,
                        entrant_id: entrant.id.to_string(),
                        entrant_name,
                        gamertag,
                        team,
                    })
                };

                let mut entries: Vec<PhaseSeedEntry> =
                    conn.nodes.iter().filter_map(map_seed).collect();

                if total_pages > 1 {
                    let pages: Vec<StartGGPhaseSeedsResponse> = stream::iter(2..=total_pages)
                        .map(|p| {
                            let api = api_client.clone();
                            let pid = phase_id_owned.clone();
                            let tok = token_owned.clone();
                            async move {
                                api.request_startgg::<StartGGPhaseSeedsResponse>(
                                    PHASE_SEEDS_QUERY,
                                    json!({
                                        "phaseId": pid,
                                        "page": p,
                                        "perPage": PER_PAGE,
                                    }),
                                    &tok,
                                    3,
                                )
                                .await
                            }
                        })
                        .buffered(PAGE_FETCH_CONCURRENCY)
                        .try_collect()
                        .await
                        .map_err(|e| anyhow!(e))?;
                    for page in pages {
                        if let Some(c) = page.phase.and_then(|p| p.seeds) {
                            entries.extend(c.nodes.iter().filter_map(map_seed));
                        }
                    }
                }

                entries.sort_by_key(|e| e.seed_num);
                Ok(entries)
            })
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn update_phase_seeding(
        &self,
        phase_id: &str,
        seed_mapping: &[UpdateSeedMappingInput],
        token: &str,
    ) -> Result<Value, String> {
        let mapped: Vec<Value> = seed_mapping
            .iter()
            .map(|item| {
                let sid = item
                    .seed_id
                    .trim()
                    .parse::<i64>()
                    .map(|n| json!(n))
                    .unwrap_or_else(|_| json!(item.seed_id.trim()));
                json!({
                    "seedId": sid,
                    "seedNum": item.seed_num,
                })
            })
            .collect();

        let _: Value = self
            .api_client
            .request_startgg(
                UPDATE_PHASE_SEEDING_MUTATION,
                json!({
                    "phaseId": phase_id,
                    "seedMapping": mapped,
                }),
                token,
                3,
            )
            .await?;

        self.request_cache
            .invalidate_exact(&format!("startgg:seeds:{}", phase_id));
        self.request_cache.invalidate("startgg:sets:");
        Ok(json!({ "success": true }))
    }

    pub async fn create_station(
        &self,
        slug: &str,
        tournament_id: Option<&str>,
        number: i64,
        token: &str,
    ) -> Result<Vec<TournamentStation>, String> {
        let resolved_tid = match tournament_id.map(str::trim).filter(|s| !s.is_empty()) {
            Some(tid) => tid.to_string(),
            None => self.fetch_tournament_details(slug, token).await?.id,
        };

        let _: StartGGUpsertStationResponse = self
            .api_client
            .request_startgg(
                UPSERT_STATION_MUTATION,
                json!({
                    "tournamentId": resolved_tid,
                    "fields": {
                        "number": number,
                    },
                }),
                token,
                3,
            )
            .await?;

        self.request_cache
            .invalidate_exact(&format!("startgg:stations:{}", slug));
        self.fetch_stations(slug, token).await
    }

    pub async fn delete_station(
        &self,
        slug: &str,
        station_id: &str,
        token: &str,
    ) -> Result<Vec<TournamentStation>, String> {
        let _: Value = self
            .api_client
            .request_startgg(
                DELETE_STATION_MUTATION,
                json!({ "stationId": station_id }),
                token,
                3,
            )
            .await?;

        self.request_cache
            .invalidate_exact(&format!("startgg:stations:{}", slug));
        self.request_cache.invalidate("startgg:sets:");
        self.fetch_stations(slug, token).await
    }

    pub async fn lookup_profile(
        &self,
        raw_query: &str,
        token: &str,
    ) -> Result<StartGGProfileLookup, String> {
        let Some(target) = parse_startgg_lookup_input(raw_query) else {
            return Err("Enter a start.gg profile URL, user slug, or player ID".to_string());
        };

        match target {
            StartGGLookupTarget::UserSlug(slug) => {
                let res: StartGGUserBySlugResponse = self
                    .api_client
                    .request_startgg(USER_BY_SLUG_QUERY, json!({ "slug": slug }), token, 2)
                    .await?;
                res.user
                    .as_ref()
                    .and_then(map_user_profile)
                    .ok_or_else(|| "Profile not found on start.gg".to_string())
            }
            StartGGLookupTarget::PlayerId(id) => {
                let player_res: Result<StartGGPlayerByIdResponse, String> = self
                    .api_client
                    .request_startgg(PLAYER_BY_ID_QUERY, json!({ "id": id }), token, 2)
                    .await;
                if let Ok(res) = player_res {
                    if let Some(profile) = res.player.as_ref().and_then(map_player_profile) {
                        return Ok(profile);
                    }
                }

                // numeric input might still be a user slug, so try that too
                let user_res: StartGGUserBySlugResponse = self
                    .api_client
                    .request_startgg(
                        USER_BY_SLUG_QUERY,
                        json!({ "slug": format!("user/{}", id) }),
                        token,
                        2,
                    )
                    .await?;
                user_res
                    .user
                    .as_ref()
                    .and_then(map_user_profile)
                    .ok_or_else(|| "Profile not found on start.gg".to_string())
            }
        }
    }

    pub async fn search_participants(
        &self,
        query: &str,
        token: &str,
    ) -> Result<Vec<StartGGProfileLookup>, String> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }

        let tournaments = self.fetch_recent_tournaments(token).await?;
        let recent_subset: Vec<RecentTournament> = tournaments.into_iter().take(5).collect();
        if recent_subset.is_empty() {
            return Ok(Vec::new());
        }

        let api_client = self.api_client.clone();
        let search_str = trimmed.to_string();
        let token_owned = token.to_string();

        let batch: Vec<(String, Vec<StartGGParticipantNode>)> = stream::iter(recent_subset)
            .map(|t| {
                let client = api_client.clone();
                let search = search_str.clone();
                let tok = token_owned.clone();
                async move {
                    let res: Result<StartGGTournamentParticipantsResponse, String> = client
                        .request_startgg(
                            SEARCH_TOURNAMENT_PARTICIPANTS_QUERY,
                            json!({ "slug": t.slug, "search": search }),
                            &tok,
                            2,
                        )
                        .await;
                    Ok::<(String, Vec<StartGGParticipantNode>), String>((
                        t.name,
                        res.ok()
                            .and_then(|r| r.tournament)
                            .map(|h| h.participants.nodes)
                            .unwrap_or_default(),
                    ))
                }
            })
            .buffered(PAGE_FETCH_CONCURRENCY)
            .try_collect()
            .await?;
        let mut results: Vec<StartGGProfileLookup> = Vec::new();
        let mut seen: HashMap<String, usize> = HashMap::new();

        for (tournament_name, nodes) in batch {
            for node in &nodes {
                let Some(profile) = map_participant_profile(node, Some(tournament_name.clone()))
                else {
                    continue;
                };
                let key = profile
                    .slug
                    .as_deref()
                    .unwrap_or(&profile.gamertag)
                    .to_ascii_lowercase();

                if let Some(&existing_idx) = seen.get(&key) {
                    if results[existing_idx].avatar_url.is_empty() && !profile.avatar_url.is_empty()
                    {
                        results[existing_idx] = profile;
                    }
                } else {
                    seen.insert(key, results.len());
                    results.push(profile);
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

    pub async fn build_recent_participants_index(
        &self,
        token: &str,
    ) -> Result<HashMap<String, StartGGProfileLookup>, String> {
        let token_tag = token_cache_tag(token);
        let cache_key = format!("startgg:recent_participants_index:{}", token_tag);
        let token_owned = token.to_string();

        self.request_cache
            .wrap(&cache_key, ENRICH_INDEX_TTL_MS, move || async move {
                let tournaments = self
                    .fetch_recent_tournaments(&token_owned)
                    .await
                    .map_err(|e| anyhow!(e))?;
                let recent_subset: Vec<RecentTournament> = tournaments
                    .into_iter()
                    .take(ENRICH_TOURNAMENTS_LIMIT)
                    .collect();
                if recent_subset.is_empty() {
                    return Ok(HashMap::new());
                }

                let page1_results = stream::iter(recent_subset)
                    .map(|t| {
                        let client = self.api_client.clone();
                        let slug = t.slug;
                        let name = t.name;
                        let tok = token_owned.clone();
                        async move {
                            let res: Result<StartGGTournamentParticipantsResponse, String> = client
                                .request_startgg(
                                    TOURNAMENT_PARTICIPANTS_QUERY,
                                    json!({
                                        "slug": slug,
                                        "page": 1,
                                        "perPage": PARTICIPANTS_PAGE_SIZE,
                                    }),
                                    &tok,
                                    2,
                                )
                                .await;
                            (slug, name, res)
                        }
                    })
                    .buffered(PAGE_FETCH_CONCURRENCY)
                    .collect::<Vec<_>>()
                    .await;
                let mut index: HashMap<String, StartGGProfileLookup> = HashMap::new();
                let mut any_success = false;
                let mut extra_pages: Vec<(String, String, i64)> = Vec::new();

                for (slug, name, res) in page1_results {
                    let Ok(data) = res else {
                        continue;
                    };
                    any_success = true;
                    let Some(tournament) = data.tournament else {
                        continue;
                    };
                    for node in &tournament.participants.nodes {
                        if let Some(profile) = map_participant_profile(node, Some(name.clone())) {
                            merge_profile_into_index(&mut index, profile);
                        }
                    }

                    let total_pages = tournament
                        .participants
                        .page_info
                        .total_pages
                        .unwrap_or(1)
                        .min(MAX_ENRICH_PAGES_PER_TOURNAMENT);
                    for page in 2..=total_pages {
                        if extra_pages.len() >= MAX_ENRICH_EXTRA_PAGE_REQUESTS {
                            break;
                        }
                        extra_pages.push((slug.clone(), name.clone(), page));
                    }
                }

                if !any_success {
                    return Err(anyhow!(
                        "Failed to fetch participants from recent start.gg tournaments"
                    ));
                }

                if !extra_pages.is_empty() {
                    let extra_results = stream::iter(extra_pages)
                        .map(|(slug, name, page)| {
                            let client = self.api_client.clone();
                            let tok = token_owned.clone();
                            async move {
                                let res: Result<StartGGTournamentParticipantsResponse, String> =
                                    client
                                        .request_startgg(
                                            TOURNAMENT_PARTICIPANTS_QUERY,
                                            json!({
                                                "slug": slug,
                                                "page": page,
                                                "perPage": PARTICIPANTS_PAGE_SIZE,
                                            }),
                                            &tok,
                                            2,
                                        )
                                        .await;
                                (name, res)
                            }
                        })
                        .buffered(PAGE_FETCH_CONCURRENCY)
                        .collect::<Vec<_>>()
                        .await;

                    for (name, res) in extra_results {
                        let Ok(data) = res else {
                            continue;
                        };
                        let Some(tournament) = data.tournament else {
                            continue;
                        };
                        for node in &tournament.participants.nodes {
                            if let Some(profile) = map_participant_profile(node, Some(name.clone()))
                            {
                                merge_profile_into_index(&mut index, profile);
                            }
                        }
                    }
                }

                Ok(index)
            })
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn enrich_players_from_my_tournaments(
        &self,
        players: &mut [ImportedPlayer],
    ) -> usize {
        if players.is_empty() {
            return 0;
        }
        let Some(token) = self
            .token_store
            .get_token("startgg")
            .filter(|t| !t.trim().is_empty())
        else {
            return 0;
        };

        // Never let a slow or failing start.gg request block a Challonge import.
        let index = match tokio::time::timeout(
            Duration::from_secs(ENRICH_TIMEOUT_SECS),
            self.build_recent_participants_index(&token),
        )
        .await
        {
            Ok(Ok(idx)) => idx,
            Ok(Err(err)) => {
                warn!("Skipping Challonge auto-enrichment: {}", err);
                return 0;
            }
            Err(_) => {
                warn!("Skipping Challonge auto-enrichment: timed out");
                return 0;
            }
        };

        let mut enriched_count = 0;
        for player in players.iter_mut() {
            let key = normalize_gamertag(&player.gamertag);
            if key.is_empty() {
                continue;
            }
            if let Some(profile) = index.get(&key) {
                if merge_startgg_profile(player, profile) {
                    enriched_count += 1;
                }
            }
        }
        enriched_count
    }

    pub async fn fetch_admin_tournaments_for_history(
        &self,
        token: &str,
        max_tournaments: usize,
    ) -> Result<Vec<StartGGHistoryTournament>, String> {
        let cap = max_tournaments.clamp(1, 100);
        let per_page = cap.min(25) as i64;
        let max_pages = (cap as i64 + per_page - 1) / per_page;

        let mut results: Vec<StartGGHistoryTournament> = Vec::new();
        for page in 1..=max_pages {
            let data: StartGGAdminTournamentsHistoryResponse = self
                .api_client
                .request_startgg(
                    ADMIN_TOURNAMENTS_HISTORY_QUERY,
                    json!({ "page": page, "perPage": per_page }),
                    token,
                    3,
                )
                .await?;

            let Some(conn) = data.current_user.and_then(|u| u.tournaments) else {
                break;
            };
            let total_pages = conn
                .page_info
                .as_ref()
                .and_then(|p| p.total_pages)
                .unwrap_or(1)
                .max(1);

            for t in conn.nodes {
                let slug = t.slug.unwrap_or_default().trim().to_string();
                if slug.is_empty() {
                    continue;
                }
                let url = t.url.map(|u| {
                    if u.starts_with("http") {
                        u
                    } else {
                        format!("https://www.start.gg{}", u)
                    }
                });
                let tournament_completed = is_startgg_completed_state(t.state.as_ref());
                let events = t
                    .events
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|ev| {
                        let id = ev.id.to_string();
                        if id.is_empty() {
                            return None;
                        }
                        let name = ev.name.unwrap_or_default().trim().to_string();
                        let game_name = ev
                            .videogame
                            .and_then(|v| v.name)
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty());
                        Some(StartGGHistoryEvent {
                            id,
                            name,
                            num_entrants: ev.num_entrants,
                            completed: tournament_completed
                                || is_startgg_completed_state(ev.state.as_ref()),
                            game_name,
                        })
                    })
                    .collect();

                results.push(StartGGHistoryTournament {
                    id: t.id.to_string(),
                    name: t.name.unwrap_or_else(|| slug.clone()),
                    slug,
                    url,
                    start_at: t.start_at,
                    end_at: t.end_at,
                    completed: tournament_completed,
                    num_attendees: t.num_attendees,
                    events,
                });

                if results.len() >= cap {
                    break;
                }
            }

            if results.len() >= cap || page >= total_pages {
                break;
            }
        }

        results.sort_by_key(|t| std::cmp::Reverse(t.start_at.unwrap_or(0)));
        Ok(results)
    }

    pub async fn fetch_event_history_snapshot(
        &self,
        tournament: &StartGGHistoryTournament,
        event: &StartGGHistoryEvent,
        token: &str,
    ) -> Result<TournamentHistoryRecord, String> {
        const STANDINGS_PER_PAGE: i64 = 64;
        const STANDINGS_MAX_PAGES: i64 = 50;
        const SETS_PER_PAGE: i64 = 35;
        const SETS_MAX_PAGES: i64 = 200;

        let (first_standings, first_sets): (
            StartGGHistoryEventStandingsResponse,
            StartGGHistoryEventSetsResponse,
        ) = tokio::try_join!(
            self.api_client.request_startgg(
                HISTORY_EVENT_STANDINGS_QUERY,
                json!({
                    "eventId": event.id,
                    "page": 1,
                    "perPage": STANDINGS_PER_PAGE,
                }),
                token,
                3,
            ),
            self.api_client.request_startgg(
                HISTORY_EVENT_SETS_QUERY,
                json!({
                    "eventId": event.id,
                    "page": 1,
                    "perPage": SETS_PER_PAGE,
                }),
                token,
                3,
            ),
        )?;

        let mut standing_nodes: Vec<StartGGHistoryStandingNode> = Vec::new();
        let standings_api_total_pages = first_standings
            .event
            .as_ref()
            .and_then(|e| e.standings.as_ref())
            .and_then(|s| s.page_info.as_ref())
            .and_then(|p| p.total_pages)
            .unwrap_or(1)
            .max(1);
        if standings_api_total_pages > STANDINGS_MAX_PAGES {
            warn!(
                "start.gg history standings for event {} ({}) reported {} pages; capping at {}",
                event.id, event.name, standings_api_total_pages, STANDINGS_MAX_PAGES
            );
        }
        let standings_total_pages = standings_api_total_pages.min(STANDINGS_MAX_PAGES);

        if let Some(conn) = first_standings.event.and_then(|e| e.standings) {
            standing_nodes.extend(conn.nodes);
        }

        if standings_total_pages > 1 {
            let api = self.api_client.clone();
            let event_id = event.id.clone();
            let tok = token.to_string();
            let pages: Vec<StartGGHistoryEventStandingsResponse> =
                stream::iter(2..=standings_total_pages)
                    .map(|page| {
                        let api = api.clone();
                        let event_id = event_id.clone();
                        let tok = tok.clone();
                        async move {
                            api.request_startgg::<StartGGHistoryEventStandingsResponse>(
                                HISTORY_EVENT_STANDINGS_QUERY,
                                json!({
                                    "eventId": event_id,
                                    "page": page,
                                    "perPage": STANDINGS_PER_PAGE,
                                }),
                                &tok,
                                3,
                            )
                            .await
                        }
                    })
                    .buffered(PAGE_FETCH_CONCURRENCY)
                    .try_collect()
                    .await?;
            for page_res in pages {
                if let Some(conn) = page_res.event.and_then(|e| e.standings) {
                    standing_nodes.extend(conn.nodes);
                }
            }
        }

        let mut participants_by_entrant: HashMap<String, HistoryParticipant> = HashMap::new();
        let mut participant_order: Vec<String> = Vec::new();

        for node in standing_nodes {
            let Some(entrant) = node.entrant else {
                continue;
            };
            let entrant_id = entrant.id.to_string();
            if entrant_id.is_empty() {
                continue;
            }
            let first_part = entrant.participants.first();
            let (gamertag, team) = match first_part {
                Some(p) => (
                    p.gamer_tag
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| entrant.name.clone().unwrap_or_default()),
                    p.prefix.as_deref().map(str::trim).unwrap_or("").to_string(),
                ),
                None => split_entrant_name(entrant.name.as_deref().unwrap_or("")),
            };
            if gamertag.trim().is_empty() {
                continue;
            }

            let participant_id = first_part
                .map(|p| p.id.to_string())
                .filter(|s| !s.is_empty());
            let startgg_player_id = first_part
                .and_then(|p| p.player.as_ref())
                .map(|pl| pl.id.to_string())
                .filter(|s| !s.is_empty());
            let startgg_user_slug = first_part
                .and_then(|p| p.user.as_ref())
                .and_then(|u| u.slug.as_deref())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);

            if !participants_by_entrant.contains_key(&entrant_id) {
                participant_order.push(entrant_id.clone());
            }
            participants_by_entrant.insert(
                entrant_id.clone(),
                HistoryParticipant {
                    entrant_id,
                    participant_id,
                    startgg_user_slug,
                    startgg_player_id,
                    challonge_username: None,
                    gamertag,
                    team,
                    seed: entrant.initial_seed_num,
                    placement: node.placement.filter(|&p| p > 0),
                },
            );
        }

        let mut set_nodes: Vec<StartGGHistorySetNode> = Vec::new();
        let sets_api_total_pages = first_sets
            .event
            .as_ref()
            .and_then(|e| e.sets.as_ref())
            .and_then(|s| s.page_info.as_ref())
            .and_then(|p| p.total_pages)
            .unwrap_or(1)
            .max(1);
        if sets_api_total_pages > SETS_MAX_PAGES {
            warn!(
                "start.gg history sets for event {} ({}) reported {} pages; capping at {}",
                event.id, event.name, sets_api_total_pages, SETS_MAX_PAGES
            );
        }
        let sets_total_pages = sets_api_total_pages.min(SETS_MAX_PAGES);

        if let Some(conn) = first_sets.event.and_then(|e| e.sets) {
            set_nodes.extend(conn.nodes);
        }

        if sets_total_pages > 1 {
            let api = self.api_client.clone();
            let event_id = event.id.clone();
            let tok = token.to_string();
            let pages: Vec<StartGGHistoryEventSetsResponse> = stream::iter(2..=sets_total_pages)
                .map(|page| {
                    let api = api.clone();
                    let event_id = event_id.clone();
                    let tok = tok.clone();
                    async move {
                        api.request_startgg::<StartGGHistoryEventSetsResponse>(
                            HISTORY_EVENT_SETS_QUERY,
                            json!({
                                "eventId": event_id,
                                "page": page,
                                "perPage": SETS_PER_PAGE,
                            }),
                            &tok,
                            3,
                        )
                        .await
                    }
                })
                .buffered(PAGE_FETCH_CONCURRENCY)
                .try_collect()
                .await?;
            for page_res in pages {
                if let Some(conn) = page_res.event.and_then(|e| e.sets) {
                    set_nodes.extend(conn.nodes);
                }
            }
        }

        let mut sets: Vec<HistorySet> = Vec::new();
        for node in set_nodes {
            let Some(slot0) = node.slots.first() else {
                continue;
            };
            let Some(slot1) = node.slots.get(1) else {
                continue;
            };
            let Some(entrant0) = slot0.entrant.as_ref() else {
                continue;
            };
            let Some(entrant1) = slot1.entrant.as_ref() else {
                continue;
            };
            let p1_eid = entrant0.id.to_string();
            let p2_eid = entrant1.id.to_string();
            let Some(winner_id) = node.winner_id.as_ref().map(ToString::to_string) else {
                continue;
            };
            let winner_side = if winner_id == p1_eid {
                1
            } else if winner_id == p2_eid {
                2
            } else {
                continue;
            };

            let extract_slot_info = |entrant: &crate::startgg::StartGGHistorySetEntrantNode,
                                     map: &mut HashMap<String, HistoryParticipant>,
                                     order: &mut Vec<String>|
             -> (String, String) {
                let eid = entrant.id.to_string();
                if let Some(existing) = map.get(&eid) {
                    return (existing.gamertag.clone(), existing.team.clone());
                }
                let first_p = entrant.participants.first();
                let (tag, team) = match first_p {
                    Some(p) if !p.gamer_tag.trim().is_empty() => (
                        p.gamer_tag.trim().to_string(),
                        p.prefix.as_deref().unwrap_or("").trim().to_string(),
                    ),
                    _ => split_entrant_name(entrant.name.as_deref().unwrap_or("")),
                };
                if !tag.is_empty() {
                    order.push(eid.clone());
                    map.insert(
                        eid.clone(),
                        HistoryParticipant {
                            entrant_id: eid,
                            participant_id: first_p.map(|p| p.id.to_string()),
                            startgg_user_slug: None,
                            startgg_player_id: None,
                            challonge_username: None,
                            gamertag: tag.clone(),
                            team: team.clone(),
                            seed: None,
                            placement: None,
                        },
                    );
                }
                (tag, team)
            };

            let (p1_tag, p1_team) = extract_slot_info(
                entrant0,
                &mut participants_by_entrant,
                &mut participant_order,
            );
            let (p2_tag, p2_team) = extract_slot_info(
                entrant1,
                &mut participants_by_entrant,
                &mut participant_order,
            );

            let p1_score = extract_score_i64(slot0.standing.as_ref());
            let p2_score = extract_score_i64(slot1.standing.as_ref());
            let is_dq = p1_score == Some(-1) || p2_score == Some(-1);

            sets.push(HistorySet {
                id: node.id.to_string(),
                round_text: node.full_round_text.unwrap_or_default(),
                round: node.round.unwrap_or(0),
                p1_entrant_id: p1_eid,
                p1_gamertag: p1_tag,
                p1_team,
                p1_score,
                p2_entrant_id: p2_eid,
                p2_gamertag: p2_tag,
                p2_team,
                p2_score,
                winner_side,
                is_dq,
                completed_at: node.completed_at,
            });
        }

        let participants: Vec<HistoryParticipant> = participant_order
            .into_iter()
            .filter_map(|id| participants_by_entrant.remove(&id))
            .collect();

        let num_entrants = event
            .num_entrants
            .or_else(|| (!participants.is_empty()).then_some(participants.len() as i64));

        Ok(TournamentHistoryRecord {
            key: build_history_key("startgg", &tournament.slug, Some(&event.id)),
            provider: "startgg".to_string(),
            tournament_id: Some(tournament.id.clone()),
            tournament_slug: tournament.slug.clone(),
            tournament_name: tournament.name.clone(),
            tournament_url: tournament.url.clone().or_else(|| {
                let normalized = if tournament.slug.starts_with("tournament/") {
                    tournament.slug.clone()
                } else {
                    format!("tournament/{}", tournament.slug)
                };
                Some(format!("https://www.start.gg/{}", normalized))
            }),
            event_id: Some(event.id.clone()),
            event_name: (!event.name.is_empty()).then(|| event.name.clone()),
            game_name: event.game_name.clone(),
            start_at: tournament.start_at,
            end_at: tournament.end_at,
            completed: event.completed || tournament.completed,
            num_entrants,
            synced_at: chrono::Utc::now().timestamp(),
            participants,
            sets,
        })
    }
}

fn is_startgg_completed_state(state: Option<&Value>) -> bool {
    match state {
        Some(Value::Number(n)) => n.as_i64() == Some(3),
        Some(Value::String(s)) => s.eq_ignore_ascii_case("completed") || s.trim() == "3",
        _ => false,
    }
}

fn extract_score_i64(standing: Option<&crate::startgg::StartGGSetStandingNode>) -> Option<i64> {
    let val = standing?.stats.as_ref()?.score.as_ref()?.value.as_ref()?;
    val.as_i64()
        .or_else(|| val.as_f64().filter(|f| f.is_finite()).map(|f| f as i64))
        .or_else(|| val.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
}

fn split_entrant_name(raw: &str) -> (String, String) {
    let trimmed = raw.trim();
    if let Some(idx) = trimmed.find('|') {
        let left = trimmed[..idx].trim();
        let right = trimmed[idx + 1..].trim();
        if !left.is_empty() && !right.is_empty() {
            return (right.to_string(), left.to_string());
        }
    }
    (trimmed.to_string(), String::new())
}

pub fn normalize_gamertag(tag: &str) -> String {
    tag.trim().to_lowercase()
}

fn token_cache_tag(token: &str) -> String {
    let hash = digest(&SHA256, token.as_bytes());
    hex_encode(&hash.as_ref()[..8])
}

fn merge_profile_into_index(
    index: &mut HashMap<String, StartGGProfileLookup>,
    profile: StartGGProfileLookup,
) {
    let key = normalize_gamertag(&profile.gamertag);
    if key.is_empty() {
        return;
    }

    match index.get_mut(&key) {
        None => {
            index.insert(key, profile);
        }
        Some(existing) => {
            let same_user = match (&existing.slug, &profile.slug) {
                (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
                _ => true,
            };
            if !same_user {
                return;
            }
            if existing.slug.is_none() && profile.slug.is_some() {
                existing.slug = profile.slug.clone();
                if let Some(ref slug) = existing.slug {
                    existing.startgg_id = slug.clone();
                }
            }
            if existing.avatar_url.is_empty() && !profile.avatar_url.is_empty() {
                existing.avatar_url = profile.avatar_url;
            }
            if existing.country.is_empty() && !profile.country.is_empty() {
                existing.country = profile.country;
            }
            if existing.team.is_empty() && !profile.team.is_empty() {
                existing.team = profile.team;
            }
            if existing.twitter.is_empty() && !profile.twitter.is_empty() {
                existing.twitter = profile.twitter;
            }
            if existing.twitch.is_empty() && !profile.twitch.is_empty() {
                existing.twitch = profile.twitch;
            }
            if existing.name.is_empty() && !profile.name.is_empty() {
                existing.name = profile.name;
            }
        }
    }
}

pub fn merge_startgg_profile(player: &mut ImportedPlayer, profile: &StartGGProfileLookup) -> bool {
    let mut changed = false;

    let avatar_missing = player
        .avatar_url
        .as_deref()
        .map(|s| s.trim().is_empty())
        .unwrap_or(true);
    if avatar_missing && !profile.avatar_url.is_empty() {
        player.avatar_url = Some(profile.avatar_url.clone());
        changed = true;
    }

    if player.country.trim().is_empty() && !profile.country.is_empty() {
        player.country = profile.country.clone();
        changed = true;
    }

    if player.team.trim().is_empty() && !profile.team.is_empty() {
        player.team = profile.team.clone();
        changed = true;
    }

    if player.twitter.trim().is_empty() && !profile.twitter.is_empty() {
        player.twitter = profile.twitter.clone();
        changed = true;
    }

    let twitch_missing = player
        .twitch
        .as_deref()
        .map(|s| s.trim().is_empty())
        .unwrap_or(true);
    if twitch_missing && !profile.twitch.is_empty() {
        player.twitch = Some(profile.twitch.clone());
        changed = true;
    }

    if player.name.trim().is_empty() && !profile.name.is_empty() {
        player.name = profile.name.clone();
        changed = true;
    }

    let startgg_id_missing = player
        .startgg_id
        .as_deref()
        .map(|s| s.trim().is_empty())
        .unwrap_or(true);
    let candidate_id = profile
        .slug
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(profile.startgg_id.as_str())
        .trim();
    if startgg_id_missing && !candidate_id.is_empty() {
        player.startgg_id = Some(candidate_id.to_string());
        changed = true;
    }

    changed
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartGGLookupTarget {
    UserSlug(String),
    PlayerId(String),
}

pub fn parse_startgg_lookup_input(raw: &str) -> Option<StartGGLookupTarget> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let lower = trimmed.to_ascii_lowercase();
    if let Some(pos) = lower.find("/user/") {
        let rest = &trimmed[pos + "/user/".len()..];
        let seg = rest.split(['/', '?', '#']).next().unwrap_or("").trim();
        if !seg.is_empty() {
            return Some(StartGGLookupTarget::UserSlug(format!("user/{}", seg)));
        }
    }

    if let Some(rest) = trimmed
        .strip_prefix("user/")
        .or_else(|| trimmed.strip_prefix("USER/"))
    {
        let seg = rest.split(['/', '?', '#']).next().unwrap_or("").trim();
        if !seg.is_empty() {
            return Some(StartGGLookupTarget::UserSlug(format!("user/{}", seg)));
        }
    }

    if trimmed.chars().all(|c| c.is_ascii_digit()) {
        return Some(StartGGLookupTarget::PlayerId(trimmed.to_string()));
    }

    let seg = trimmed
        .trim_matches('/')
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .trim();
    if seg.is_empty() {
        None
    } else {
        Some(StartGGLookupTarget::UserSlug(format!("user/{}", seg)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::{header, StatusCode};
    use axum::response::IntoResponse;
    use axum::routing::post;
    use axum::{Json, Router};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::net::TcpListener;

    use crate::startgg::{
        GraphqlId, StartGGAuthorizationNode, StartGGImageNode, StartGGLocationNode,
        StartGGScoreValue, StartGGSetEntrantNode, StartGGSetNode, StartGGSetParticipantNode,
        StartGGSetSlotNode, StartGGSetStandingNode, StartGGStandingEntrantNode,
        StartGGStandingNode, StartGGStandingStats, StartGGStationNode, StartGGStreamNode,
        StartGGUserNode,
    };

    #[test]
    fn oauth_mode_resolves_dev_and_proxy_correctly() {
        let default_cfg = BundleConfig::default();
        assert_eq!(
            get_oauth_mode_with_proxy(&default_cfg, OAUTH_PROXY_BASE_URL),
            OAuthMode::Proxy {
                proxy_base_url: OAUTH_PROXY_BASE_URL.to_string()
            }
        );

        let dev_cfg = BundleConfig {
            startgg_client_id: Some("  my-client-id  ".to_string()),
            startgg_client_secret: Some("  my-secret  ".to_string()),
            ..Default::default()
        };
        assert_eq!(
            get_oauth_mode_with_proxy(&dev_cfg, OAUTH_PROXY_BASE_URL),
            OAuthMode::Dev {
                client_id: "my-client-id".to_string(),
                client_secret: "my-secret".to_string()
            }
        );
    }

    #[test]
    fn transformers_convert_participant_set_and_standing_nodes() {
        let participant = StartGGParticipantNode {
            id: GraphqlId::Int(1001),
            gamer_tag: Some("  MenaRD ".to_string()),
            prefix: Some(" Bandits ".to_string()),
            user: Some(StartGGUserNode {
                id: None,
                slug: None,
                name: None,
                location: Some(StartGGLocationNode {
                    country: Some("Dominican Republic".to_string()),
                }),
                authorizations: Some(vec![
                    StartGGAuthorizationNode {
                        auth_type: Some("twitter".to_string()),
                        external_username: Some("_MenaRD__".to_string()),
                    },
                    StartGGAuthorizationNode {
                        auth_type: Some("TWITCH".to_string()),
                        external_username: Some("menard".to_string()),
                    },
                ]),
                images: Some(vec![
                    StartGGImageNode {
                        image_type: Some("banner".to_string()),
                        url: Some("https://img.example/banner.png".to_string()),
                    },
                    StartGGImageNode {
                        image_type: Some("profile".to_string()),
                        url: Some("https://img.example/profile.png".to_string()),
                    },
                ]),
                player: None,
            }),
        };

        let player = map_participant(&participant).unwrap();
        assert_eq!(player.id, "1001");
        assert_eq!(player.gamertag, "MenaRD");
        assert_eq!(player.name, "MenaRD");
        assert_eq!(player.team, "Bandits");
        assert_eq!(player.country, "DO");
        assert_eq!(player.twitter, "_MenaRD__");
        assert_eq!(player.twitch.as_deref(), Some("menard"));
        assert_eq!(
            player.avatar_url.as_deref(),
            Some("https://img.example/profile.png")
        );
        assert_eq!(player.startgg_id.as_deref(), Some("1001"));

        let set_node = StartGGSetNode {
            id: GraphqlId::Int(555),
            identifier: Some("GF".to_string()),
            winner_id: Some(GraphqlId::Int(9001)),
            full_round_text: Some("Grand Final".to_string()),
            round: Some(4),
            state: Some(3),
            station: Some(StartGGStationNode {
                id: Some(GraphqlId::Int(77)),
                number: Some(json!(1)),
            }),
            stream: Some(StartGGStreamNode {
                id: GraphqlId::Int(88),
                stream_name: Some("MainStream".to_string()),
                stream_source: Some("TWITCH".to_string()),
            }),
            slots: vec![
                StartGGSetSlotNode {
                    entrant: Some(StartGGSetEntrantNode {
                        id: GraphqlId::Int(9001),
                        participants: vec![StartGGSetParticipantNode {
                            id: GraphqlId::Int(1001),
                            gamer_tag: "MenaRD".to_string(),
                            prefix: Some("Bandits".to_string()),
                        }],
                    }),
                    standing: Some(StartGGSetStandingNode {
                        stats: Some(StartGGStandingStats {
                            score: Some(StartGGScoreValue {
                                value: Some(json!(3)),
                            }),
                        }),
                    }),
                },
                StartGGSetSlotNode {
                    entrant: Some(StartGGSetEntrantNode {
                        id: GraphqlId::Int(9002),
                        participants: vec![StartGGSetParticipantNode {
                            id: GraphqlId::Int(1002),
                            gamer_tag: "Punk".to_string(),
                            prefix: Some("FlyQuest".to_string()),
                        }],
                    }),
                    standing: Some(StartGGSetStandingNode {
                        stats: Some(StartGGStandingStats {
                            score: Some(StartGGScoreValue {
                                value: Some(json!(1)),
                            }),
                        }),
                    }),
                },
            ],
        };

        let bracket_set = map_set(&set_node);
        assert_eq!(bracket_set.id, "555");
        assert_eq!(bracket_set.state, "completed");
        assert_eq!(bracket_set.winner_id.as_deref(), Some("1001"));
        assert_eq!(bracket_set.identifier.as_deref(), Some("GF"));
        assert_eq!(bracket_set.station_name.as_deref(), Some("Station 1"));
        assert_eq!(bracket_set.stream_name.as_deref(), Some("MainStream"));

        let standing = map_standing(&StartGGStandingNode {
            id: Some(GraphqlId::Int(1)),
            placement: Some(1),
            entrant: Some(StartGGStandingEntrantNode {
                id: GraphqlId::Int(9001),
                name: Some("Bandits | MenaRD".to_string()),
            }),
        })
        .unwrap();
        assert_eq!(standing.placement, 1);
        assert_eq!(standing.entrant_id, "9001");
        assert_eq!(standing.entrant_name, "Bandits | MenaRD");
    }

    #[tokio::test]
    async fn api_client_retries_on_http_429_retry_after_and_handles_401() {
        let attempts = Arc::new(AtomicUsize::new(0));
        let attempts_ref = attempts.clone();

        let mock_app = Router::new().route(
            "/gql/alpha",
            post(move |headers: axum::http::HeaderMap| {
                let count = attempts_ref.fetch_add(1, Ordering::SeqCst) + 1;
                let auth = headers
                    .get(header::AUTHORIZATION)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_string();

                async move {
                    if auth == "Bearer bad_token" {
                        return (StatusCode::UNAUTHORIZED, "Unauthorized").into_response();
                    }

                    if count == 1 {
                        return (
                            StatusCode::TOO_MANY_REQUESTS,
                            [(header::RETRY_AFTER, "1")],
                            "Rate limited",
                        )
                            .into_response();
                    }

                    Json(json!({
                        "data": {
                            "ok": true
                        }
                    }))
                    .into_response()
                }
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, mock_app).await;
        });

        let client = StartggApiClient::new()
            .with_endpoint(format!("http://{}/gql/alpha", addr))
            .with_backoff_scale(0.01);

        let data: Value = client
            .request_startgg("query Test { ok }", json!({}), "valid_token", 3)
            .await
            .unwrap();
        assert_eq!(data, json!({ "ok": true }));
        assert_eq!(attempts.load(Ordering::SeqCst), 2);

        let unauthorized = client
            .request_startgg::<Value>("query Test { ok }", json!({}), "bad_token", 3)
            .await
            .unwrap_err();
        assert_eq!(unauthorized, "Invalid or expired start.gg API token");
    }

    #[tokio::test]
    async fn startgg_service_fetches_stations_and_assigns_station_mutation() {
        let captured_mutations = Arc::new(parking_lot::Mutex::new(Vec::<Value>::new()));
        let mut_store = captured_mutations.clone();

        let mock_app = Router::new().route(
            "/gql/alpha",
            post(move |Json(body): Json<Value>| {
                let mut_store = mut_store.clone();
                async move {
                    let query = body["query"].as_str().unwrap_or("");
                    if query.contains("TournamentStations") {
                        return Json(json!({
                            "data": {
                                "tournament": {
                                    "stations": {
                                        "pageInfo": { "totalPages": 1 },
                                        "nodes": [
                                            { "id": "st-2", "number": 2 },
                                            { "id": "st-1", "number": 1 }
                                        ]
                                    }
                                }
                            }
                        }));
                    }
                    if query.contains("AssignStation") {
                        mut_store.lock().push(body["variables"].clone());
                        return Json(json!({
                            "data": {
                                "assignStation": {
                                    "id": body["variables"]["setId"],
                                    "station": {
                                        "id": body["variables"]["stationId"],
                                        "number": 2
                                    }
                                }
                            }
                        }));
                    }
                    Json(json!({ "data": {} }))
                }
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, mock_app).await;
        });

        let api_client =
            StartggApiClient::new().with_endpoint(format!("http://{}/gql/alpha", addr));
        let temp_dir =
            std::env::temp_dir().join(format!("scoreko_startgg_st_{}", std::process::id()));
        let bundle_config = Arc::new(BundleConfig::default());
        let replicants = Arc::new(ReplicantStore::new(temp_dir.clone(), &bundle_config).unwrap());
        let token_store = Arc::new(TokenStore::new(
            replicants.clone(),
            temp_dir.join("key.txt"),
        ));
        let oauth_server = Arc::new(OAuthServer::default_startgg(9090));
        let service = StartggService::new(replicants, bundle_config, token_store, oauth_server)
            .with_api_client(api_client);

        let stations = service
            .fetch_stations("tournament/test", "valid_token")
            .await
            .unwrap();
        assert_eq!(stations.len(), 2);
        assert_eq!(stations[0].id, "st-1");
        assert_eq!(stations[0].name, "Station 1");
        assert_eq!(stations[0].number, Some(1));
        assert_eq!(stations[1].id, "st-2");
        assert_eq!(stations[1].name, "Station 2");

        let assigned = service
            .assign_station("set-99", "st-2", "valid_token")
            .await
            .unwrap();
        assert_eq!(assigned["success"], json!(true));
        assert_eq!(assigned["stationName"], json!("Station 2"));
        assert_eq!(
            *captured_mutations.lock(),
            vec![json!({ "setId": "set-99", "stationId": "st-2" })]
        );

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[tokio::test]
    async fn startgg_service_supports_called_stream_assign_dq_and_phase_seeding() {
        let captured = Arc::new(parking_lot::Mutex::new(Vec::<(String, Value)>::new()));
        let cap_ref = captured.clone();

        let mock_app = Router::new().route(
            "/gql/alpha",
            post(move |Json(body): Json<Value>| {
                let cap = cap_ref.clone();
                async move {
                    let query = body["query"].as_str().unwrap_or("");
                    let vars = body["variables"].clone();
                    if query.contains("TournamentDetails") {
                        return Json(json!({
                            "data": {
                                "tournament": {
                                    "id": "t-100",
                                    "name": "Evo Test",
                                    "slug": "tournament/evo-test",
                                    "url": "/tournament/evo-test",
                                    "numAttendees": 128,
                                    "state": 2,
                                    "streams": [
                                        { "id": "str-1", "streamName": "Evo1", "streamSource": "TWITCH" }
                                    ]
                                }
                            }
                        }));
                    }
                    if query.contains("MarkSetCalled") {
                        cap.lock().push(("MarkSetCalled".to_string(), vars));
                        return Json(json!({ "data": { "markSetCalled": { "id": "set-1", "state": 6 } } }));
                    }
                    if query.contains("AssignStream") {
                        cap.lock().push(("AssignStream".to_string(), vars));
                        return Json(json!({
                            "data": {
                                "assignStream": {
                                    "id": "set-1",
                                    "stream": { "id": "str-1", "streamName": "Evo1", "streamSource": "TWITCH" }
                                }
                            }
                        }));
                    }
                    if query.contains("GetSetForReport") {
                        return Json(json!({
                            "data": {
                                "set": {
                                    "slots": [
                                        { "entrant": { "id": "e1", "participants": [{ "id": "p1" }] } },
                                        { "entrant": { "id": "e2", "participants": [{ "id": "p2" }] } }
                                    ]
                                }
                            }
                        }));
                    }
                    if query.contains("ReportSet") {
                        cap.lock().push(("ReportSet".to_string(), vars));
                        return Json(json!({ "data": { "reportBracketSet": { "id": "set-1", "state": 3 } } }));
                    }
                    if query.contains("PhaseSeeds") {
                        return Json(json!({
                            "data": {
                                "phase": {
                                    "id": "ph-1",
                                    "name": "Top 8",
                                    "numSeeds": 2,
                                    "seeds": {
                                        "pageInfo": { "totalPages": 1 },
                                        "nodes": [
                                            { "id": "10", "seedNum": 1, "entrant": { "id": "e1", "name": "Daigo", "participants": [{ "id": "p1", "gamerTag": "Daigo", "prefix": "BST" }] } },
                                            { "id": "11", "seedNum": 2, "entrant": { "id": "e2", "name": "Tokido", "participants": [{ "id": "p2", "gamerTag": "Tokido", "prefix": null }] } }
                                        ]
                                    }
                                }
                            }
                        }));
                    }
                    if query.contains("UpdatePhaseSeeding") {
                        cap.lock().push(("UpdatePhaseSeeding".to_string(), vars));
                        return Json(json!({ "data": { "updatePhaseSeeding": { "id": "ph-1" } } }));
                    }
                    Json(json!({ "data": {} }))
                }
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, mock_app).await;
        });

        let api_client =
            StartggApiClient::new().with_endpoint(format!("http://{}/gql/alpha", addr));
        let temp_dir =
            std::env::temp_dir().join(format!("scoreko_startgg_ext_{}", std::process::id()));
        let bundle_config = Arc::new(BundleConfig::default());
        let replicants = Arc::new(ReplicantStore::new(temp_dir.clone(), &bundle_config).unwrap());
        let token_store = Arc::new(TokenStore::new(
            replicants.clone(),
            temp_dir.join("key.txt"),
        ));
        let oauth_server = Arc::new(OAuthServer::default_startgg(9091));
        let service = StartggService::new(replicants, bundle_config, token_store, oauth_server)
            .with_api_client(api_client);

        let details = service
            .fetch_tournament_details("tournament/evo-test", "tok")
            .await
            .unwrap();
        assert_eq!(details.id, "t-100");
        assert_eq!(
            details.url.as_deref(),
            Some("https://www.start.gg/tournament/evo-test")
        );
        assert_eq!(details.streams.len(), 1);
        assert_eq!(details.streams[0].stream_name, "Evo1");

        service.mark_set_called("set-1", "tok").await.unwrap();
        let assigned = service
            .assign_stream("set-1", "str-1", "tok")
            .await
            .unwrap();
        assert_eq!(assigned["streamName"], json!("Evo1"));

        service
            .report_set("set-1", "p1", "0-0", true, "tok")
            .await
            .unwrap();

        let seeds = service.fetch_phase_seeds("ph-1", "tok").await.unwrap();
        assert_eq!(seeds.len(), 2);
        assert_eq!(seeds[0].gamertag, "Daigo");

        service
            .update_phase_seeding(
                "ph-1",
                &[
                    UpdateSeedMappingInput {
                        seed_id: "11".to_string(),
                        seed_num: 1,
                    },
                    UpdateSeedMappingInput {
                        seed_id: "10".to_string(),
                        seed_num: 2,
                    },
                ],
                "tok",
            )
            .await
            .unwrap();

        let log = captured.lock();
        assert!(log
            .iter()
            .any(|(k, v)| k == "MarkSetCalled" && v["setId"] == "set-1"));
        assert!(log
            .iter()
            .any(|(k, v)| k == "AssignStream" && v["streamId"] == "str-1"));
        assert!(log
            .iter()
            .any(|(k, v)| k == "ReportSet" && v["isDQ"] == true));
        assert!(log
            .iter()
            .any(|(k, v)| k == "UpdatePhaseSeeding" && v["phaseId"] == "ph-1"));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[tokio::test]
    async fn lookup_profile_parses_urls_slugs_and_fetches_avatar_and_metadata() {
        assert_eq!(
            parse_startgg_lookup_input("https://www.start.gg/user/abc12345/details"),
            Some(StartGGLookupTarget::UserSlug("user/abc12345".to_string()))
        );
        assert_eq!(
            parse_startgg_lookup_input("user/eipols99"),
            Some(StartGGLookupTarget::UserSlug("user/eipols99".to_string()))
        );
        assert_eq!(
            parse_startgg_lookup_input("98765"),
            Some(StartGGLookupTarget::PlayerId("98765".to_string()))
        );

        let app = Router::new().route(
            "/gql",
            post(|Json(body): Json<Value>| async move {
                let query = body.get("query").and_then(Value::as_str).unwrap_or("");
                if query.contains("UserBySlug") {
                    return (
                        StatusCode::OK,
                        Json(json!({
                            "data": {
                                "user": {
                                    "id": 42,
                                    "slug": "user/abc12345",
                                    "name": "Eipols Real",
                                    "location": { "country": "Spain" },
                                    "authorizations": [
                                        { "type": "TWITTER", "externalUsername": "eipols_fgc" },
                                        { "type": "TWITCH", "externalUsername": "eipols_tv" }
                                    ],
                                    "images": [
                                        { "type": "banner", "url": "https://images.start.gg/banner.png" },
                                        { "type": "profile", "url": "https://images.start.gg/eipols.png" }
                                    ],
                                    "player": {
                                        "id": 9900,
                                        "gamerTag": "Eipols",
                                        "prefix": "MAD"
                                    }
                                }
                            }
                        })),
                    )
                        .into_response();
                }

                (StatusCode::OK, Json(json!({ "data": {} }))).into_response()
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let temp_dir =
            std::env::temp_dir().join(format!("scoreko_startgg_lookup_{}", std::process::id()));
        let bundle_config = Arc::new(BundleConfig::default());
        let replicants = Arc::new(ReplicantStore::new(temp_dir.clone(), &bundle_config).unwrap());
        let token_store = Arc::new(TokenStore::new(
            replicants.clone(),
            temp_dir.join("key.txt"),
        ));
        let oauth_server = Arc::new(OAuthServer::default_startgg(9092));
        let api_client = StartggApiClient::new().with_endpoint(format!("http://{}/gql", addr));
        let service = StartggService::new(replicants, bundle_config, token_store, oauth_server)
            .with_api_client(api_client);

        let profile = service
            .lookup_profile("https://www.start.gg/user/abc12345", "tok")
            .await
            .unwrap();
        assert_eq!(profile.startgg_id, "user/abc12345");
        assert_eq!(profile.gamertag, "Eipols");
        assert_eq!(profile.team, "MAD");
        assert_eq!(profile.country, "ES");
        assert_eq!(profile.twitter, "eipols_fgc");
        assert_eq!(profile.twitch, "eipols_tv");
        assert_eq!(profile.avatar_url, "https://images.start.gg/eipols.png");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn enrichment_fills_missing_fields_without_overwriting_existing_data() {
        let profile = StartGGProfileLookup {
            startgg_id: "user/eipols99".to_string(),
            slug: Some("user/eipols99".to_string()),
            gamertag: "Eipols".to_string(),
            name: "Eipols Real".to_string(),
            team: "MAD".to_string(),
            country: "ES".to_string(),
            twitter: "eipols_fgc".to_string(),
            twitch: "eipols_tv".to_string(),
            avatar_url: "https://images.start.gg/eipols.png".to_string(),
            tournament_name: Some("Madrid Weekly".to_string()),
        };

        let mut blank = ImportedPlayer {
            id: "c-1".to_string(),
            gamertag: "Eipols".to_string(),
            name: String::new(),
            team: String::new(),
            country: String::new(),
            twitter: String::new(),
            twitch: None,
            avatar_url: Some(String::new()),
            startgg_id: None,
            challonge_id: Some("c-1".to_string()),
            seed: Some(1),
            final_rank: None,
            checked_in: None,
            checked_in_at: None,
            misc: None,
            active: None,
        };

        assert!(merge_startgg_profile(&mut blank, &profile));
        assert_eq!(
            blank.avatar_url.as_deref(),
            Some("https://images.start.gg/eipols.png")
        );
        assert_eq!(blank.country, "ES");
        assert_eq!(blank.team, "MAD");
        assert_eq!(blank.twitter, "eipols_fgc");
        assert_eq!(blank.twitch.as_deref(), Some("eipols_tv"));
        assert_eq!(blank.name, "Eipols Real");
        assert_eq!(blank.startgg_id.as_deref(), Some("user/eipols99"));
        assert_eq!(blank.challonge_id.as_deref(), Some("c-1"));

        let mut partially_filled = ImportedPlayer {
            id: "c-2".to_string(),
            gamertag: "Eipols".to_string(),
            name: String::new(),
            team: "CUSTOM".to_string(),
            country: "FR".to_string(),
            twitter: "custom_tw".to_string(),
            twitch: None,
            avatar_url: Some(String::new()),
            startgg_id: None,
            challonge_id: Some("c-2".to_string()),
            seed: None,
            final_rank: None,
            checked_in: None,
            checked_in_at: None,
            misc: None,
            active: None,
        };

        assert!(merge_startgg_profile(&mut partially_filled, &profile));
        assert_eq!(partially_filled.team, "CUSTOM");
        assert_eq!(partially_filled.country, "FR");
        assert_eq!(partially_filled.twitter, "custom_tw");
        assert_eq!(
            partially_filled.avatar_url.as_deref(),
            Some("https://images.start.gg/eipols.png")
        );
        assert_eq!(partially_filled.twitch.as_deref(), Some("eipols_tv"));
        assert_eq!(
            partially_filled.startgg_id.as_deref(),
            Some("user/eipols99")
        );
    }

    #[tokio::test]
    async fn enrich_players_from_my_tournaments_matches_exact_gamertags_and_caches_index() {
        let req_count = Arc::new(AtomicUsize::new(0));
        let req_count_clone = req_count.clone();

        let app = Router::new().route(
            "/gql",
            post(move |Json(body): Json<Value>| {
                let counter = req_count_clone.clone();
                async move {
                    counter.fetch_add(1, Ordering::SeqCst);
                    let query = body.get("query").and_then(Value::as_str).unwrap_or("");
                    let vars = body.get("variables").cloned().unwrap_or(Value::Null);

                    if query.contains("RecentTournaments") {
                        return (
                            StatusCode::OK,
                            Json(json!({
                                "data": {
                                    "currentUser": {
                                        "tournaments": {
                                            "nodes": [
                                                {
                                                    "id": 10,
                                                    "name": "Newest Weekly",
                                                    "slug": "tournament/newest-weekly",
                                                    "startAt": 2000,
                                                    "endAt": 2100
                                                },
                                                {
                                                    "id": 9,
                                                    "name": "Older Weekly",
                                                    "slug": "tournament/older-weekly",
                                                    "startAt": 1000,
                                                    "endAt": 1100
                                                }
                                            ]
                                        }
                                    }
                                }
                            })),
                        )
                            .into_response();
                    }

                    if query.contains("TournamentParticipants") {
                        let slug = vars.get("slug").and_then(Value::as_str).unwrap_or("");
                        if slug == "tournament/newest-weekly" {
                            return (
                                StatusCode::OK,
                                Json(json!({
                                    "data": {
                                        "tournament": {
                                            "participants": {
                                                "pageInfo": { "totalPages": 1 },
                                                "nodes": [
                                                    {
                                                        "id": 101,
                                                        "gamerTag": "Eipols",
                                                        "prefix": "MAD",
                                                        "user": {
                                                            "id": 42,
                                                            "slug": "user/eipols99",
                                                            "name": "Eipols Real",
                                                            "location": { "country": "Spain" },
                                                            "authorizations": [
                                                                { "type": "TWITTER", "externalUsername": "eipols_fgc" }
                                                            ],
                                                            "images": []
                                                        }
                                                    },
                                                    {
                                                        "id": 102,
                                                        "gamerTag": "Alex",
                                                        "prefix": "NEW",
                                                        "user": {
                                                            "id": 50,
                                                            "slug": "user/alex-new",
                                                            "location": { "country": "Japan" },
                                                            "authorizations": [],
                                                            "images": []
                                                        }
                                                    }
                                                ]
                                            }
                                        }
                                    }
                                })),
                            )
                                .into_response();
                        }

                        if slug == "tournament/older-weekly" {
                            return (
                                StatusCode::OK,
                                Json(json!({
                                    "data": {
                                        "tournament": {
                                            "participants": {
                                                "pageInfo": { "totalPages": 1 },
                                                "nodes": [
                                                    {
                                                        "id": 201,
                                                        "gamerTag": "Eipols",
                                                        "prefix": "OLD",
                                                        "user": {
                                                            "id": 42,
                                                            "slug": "user/eipols99",
                                                            "location": { "country": "Spain" },
                                                            "authorizations": [
                                                                { "type": "TWITCH", "externalUsername": "eipols_tv" }
                                                            ],
                                                            "images": [
                                                                { "type": "profile", "url": "https://images.start.gg/eipols.png" }
                                                            ]
                                                        }
                                                    },
                                                    {
                                                        "id": 202,
                                                        "gamerTag": "Alex",
                                                        "prefix": "OLD",
                                                        "user": {
                                                            "id": 51,
                                                            "slug": "user/alex-other",
                                                            "location": { "country": "Germany" },
                                                            "authorizations": [],
                                                            "images": []
                                                        }
                                                    }
                                                ]
                                            }
                                        }
                                    }
                                })),
                            )
                                .into_response();
                        }
                    }

                    (StatusCode::OK, Json(json!({ "data": {} }))).into_response()
                }
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let temp_dir = std::env::temp_dir().join(format!(
            "scoreko_startgg_enrich_unit_{}",
            std::process::id()
        ));
        let bundle_config = Arc::new(BundleConfig::default());
        let replicants = Arc::new(ReplicantStore::new(temp_dir.clone(), &bundle_config).unwrap());
        let token_store = Arc::new(TokenStore::new(
            replicants.clone(),
            temp_dir.join("key.txt"),
        ));
        let oauth_server = Arc::new(OAuthServer::default_startgg(9093));
        let api_client = StartggApiClient::new().with_endpoint(format!("http://{}/gql", addr));
        let service =
            StartggService::new(replicants, bundle_config, token_store.clone(), oauth_server)
                .with_api_client(api_client);

        let make_player = |id: &str, gamertag: &str| ImportedPlayer {
            id: id.to_string(),
            gamertag: gamertag.to_string(),
            name: String::new(),
            team: String::new(),
            country: String::new(),
            twitter: String::new(),
            twitch: None,
            avatar_url: Some(String::new()),
            startgg_id: None,
            challonge_id: Some(id.to_string()),
            seed: None,
            final_rank: None,
            checked_in: None,
            checked_in_at: None,
            misc: None,
            active: None,
        };

        let mut no_tok_players = vec![make_player("1", "Eipols")];
        assert_eq!(
            service
                .enrich_players_from_my_tournaments(&mut no_tok_players)
                .await,
            0
        );
        assert_eq!(req_count.load(Ordering::SeqCst), 0);

        token_store.set_token("startgg", "tok_enrich").unwrap();

        let mut players = vec![
            make_player("1", "  eipols "),
            make_player("2", "Eipols2"),
            make_player("3", "Alex"),
        ];

        let enriched = service
            .enrich_players_from_my_tournaments(&mut players)
            .await;
        assert_eq!(enriched, 2);

        assert_eq!(players[0].team, "MAD");
        assert_eq!(players[0].country, "ES");
        assert_eq!(players[0].twitter, "eipols_fgc");
        assert_eq!(players[0].twitch.as_deref(), Some("eipols_tv"));
        assert_eq!(
            players[0].avatar_url.as_deref(),
            Some("https://images.start.gg/eipols.png")
        );
        assert_eq!(players[0].startgg_id.as_deref(), Some("user/eipols99"));

        assert_eq!(players[1].country, "");
        assert_eq!(players[1].avatar_url.as_deref(), Some(""));
        assert_eq!(players[1].startgg_id, None);

        assert_eq!(players[2].team, "NEW");
        assert_eq!(players[2].country, "JP");
        assert_eq!(players[2].startgg_id.as_deref(), Some("user/alex-new"));

        let calls_after_first = req_count.load(Ordering::SeqCst);
        let mut second_batch = vec![make_player("4", "Eipols")];
        assert_eq!(
            service
                .enrich_players_from_my_tournaments(&mut second_batch)
                .await,
            1
        );
        assert_eq!(req_count.load(Ordering::SeqCst), calls_after_first);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[tokio::test]
    async fn report_set_resolves_target_event_entrant_for_dq_and_scoreless_wins() {
        let reported_vars = Arc::new(parking_lot::Mutex::new(Vec::<Value>::new()));
        let reported_vars_clone = reported_vars.clone();

        let mock_app = Router::new().route(
            "/gql",
            post(move |Json(body): Json<Value>| {
                let reported = reported_vars_clone.clone();
                async move {
                    let query = body.get("query").and_then(Value::as_str).unwrap_or("");
                    let vars = body.get("variables").cloned().unwrap_or(Value::Null);

                    if query.contains("GroupSets") {
                        return Json(json!({
                            "data": {
                                "phaseGroup": {
                                    "sets": {
                                        "pageInfo": { "totalPages": 1 },
                                        "nodes": [{
                                            "id": "set-event-a",
                                            "identifier": "A",
                                            "fullRoundText": "Winners Round 1",
                                            "round": 1,
                                            "state": 1,
                                            "slots": [
                                                { "entrant": { "id": "eA-1", "participants": [{ "id": "p1", "gamerTag": "Daigo", "prefix": "BST" }] }, "standing": null },
                                                { "entrant": { "id": "eA-2", "participants": [{ "id": "p2", "gamerTag": "Tokido", "prefix": null }] }, "standing": null }
                                            ]
                                        }]
                                    }
                                }
                            }
                        }));
                    }

                    if query.contains("GetSetForReport") {
                        let set_id = vars.get("setId").and_then(Value::as_str).unwrap_or("");
                        assert_eq!(set_id, "set-event-b");
                        return Json(json!({
                            "data": {
                                "set": {
                                    "slots": [
                                        { "entrant": { "id": "eB-1", "participants": [{ "id": "p1" }] } },
                                        { "entrant": { "id": "eB-2", "participants": [{ "id": "p2" }] } }
                                    ]
                                }
                            }
                        }));
                    }

                    if query.contains("ReportSet") {
                        reported.lock().push(vars);
                        return Json(json!({ "data": { "reportBracketSet": { "id": "set-event-b", "state": 3 } } }));
                    }

                    Json(json!({ "data": {} }))
                }
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, mock_app).await;
        });

        let temp_dir =
            std::env::temp_dir().join(format!("scoreko_startgg_multievent_{}", std::process::id()));
        let bundle_config = Arc::new(BundleConfig::default());
        let replicants = Arc::new(ReplicantStore::new(temp_dir.clone(), &bundle_config).unwrap());
        let token_store = Arc::new(TokenStore::new(
            replicants.clone(),
            temp_dir.join("key.txt"),
        ));
        let oauth_server = Arc::new(OAuthServer::default_startgg(9094));
        let api_client = StartggApiClient::new().with_endpoint(format!("http://{}/gql", addr));
        let service = StartggService::new(replicants, bundle_config, token_store, oauth_server)
            .with_api_client(api_client);

        let sets_a = service.fetch_sets("pg-event-a", "tok").await.unwrap();
        assert_eq!(sets_a.len(), 1);

        service
            .report_set("set-event-b", "p1", "0-0", true, "tok")
            .await
            .unwrap();
        service
            .report_set("set-event-b", "p1", "0-0", false, "tok")
            .await
            .unwrap();

        let calls = reported_vars.lock();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0]["setId"], json!("set-event-b"));
        assert_eq!(calls[0]["winnerId"], json!("eB-1"));
        assert_eq!(calls[0]["isDQ"], json!(true));
        assert_eq!(calls[1]["setId"], json!("set-event-b"));
        assert_eq!(calls[1]["winnerId"], json!("eB-1"));
        assert!(calls[1].get("isDQ").is_none());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[tokio::test]
    async fn fetch_and_report_2v2_set_resolves_team_entrant_for_both_participants() {
        use axum::{routing::post, Json, Router};
        use parking_lot::Mutex;
        use tokio::net::TcpListener;

        let reported_vars = Arc::new(Mutex::new(Vec::<Value>::new()));
        let reported_clone = reported_vars.clone();

        let mock_app = Router::new().route(
            "/gql",
            post(move |Json(payload): Json<Value>| {
                let reported = reported_clone.clone();
                async move {
                    let query = payload.get("query").and_then(Value::as_str).unwrap_or("");
                    let vars = payload.get("variables").cloned().unwrap_or(Value::Null);

                    if query.contains("GroupSets") {
                        return Json(json!({
                            "data": {
                                "phaseGroup": {
                                    "sets": {
                                        "pageInfo": { "totalPages": 1 },
                                        "nodes": [{
                                            "id": "set-2xko-duo",
                                            "fullRoundText": "Winners Final",
                                            "round": 3,
                                            "state": 2,
                                            "slots": [
                                                {
                                                    "entrant": {
                                                        "id": "ent-duo",
                                                        "participants": [
                                                            { "id": "p1", "gamerTag": "Eipols", "prefix": "MEIGA" },
                                                            { "id": "p2", "gamerTag": "Pandipipas", "prefix": "MEIGA" }
                                                        ]
                                                    },
                                                    "standing": { "stats": { "score": { "value": 2 } } }
                                                },
                                                {
                                                    "entrant": {
                                                        "id": "ent-solo",
                                                        "participants": [
                                                            { "id": "p3", "gamerTag": "Skarr", "prefix": "MEIGA" }
                                                        ]
                                                    },
                                                    "standing": { "stats": { "score": { "value": 1 } } }
                                                }
                                            ]
                                        }]
                                    }
                                }
                            }
                        }));
                    }

                    if query.contains("GetSetForReport") {
                        return Json(json!({
                            "data": {
                                "set": {
                                    "slots": [
                                        { "entrant": { "id": "ent-duo", "participants": [{ "id": "p1" }, { "id": "p2" }] } },
                                        { "entrant": { "id": "ent-solo", "participants": [{ "id": "p3" }] } }
                                    ]
                                }
                            }
                        }));
                    }

                    if query.contains("ReportSet") {
                        reported.lock().push(vars);
                        return Json(json!({ "data": { "reportBracketSet": { "id": "set-2xko-duo", "state": 3 } } }));
                    }

                    Json(json!({ "data": {} }))
                }
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, mock_app).await;
        });

        let temp_dir =
            std::env::temp_dir().join(format!("scoreko_startgg_duo_{}", std::process::id()));
        let bundle_config = Arc::new(BundleConfig::default());
        let replicants = Arc::new(ReplicantStore::new(temp_dir.clone(), &bundle_config).unwrap());
        let token_store = Arc::new(TokenStore::new(
            replicants.clone(),
            temp_dir.join("key.txt"),
        ));
        let oauth_server = Arc::new(OAuthServer::default_startgg(9095));
        let api_client = StartggApiClient::new().with_endpoint(format!("http://{}/gql", addr));
        let service = StartggService::new(replicants, bundle_config, token_store, oauth_server)
            .with_api_client(api_client);

        let sets = service.fetch_sets("pg-2xko", "tok").await.unwrap();
        assert_eq!(sets.len(), 1);
        let p1 = sets[0].player1.as_ref().unwrap();
        assert_eq!(p1.gamertag, "Eipols");
        assert_eq!(p1.partner.as_ref().unwrap().gamertag, "Pandipipas");
        assert!(sets[0].player2.as_ref().unwrap().partner.is_none());

        service
            .report_set("set-2xko-duo", "p1", "2-1", false, "tok")
            .await
            .unwrap();
        service
            .report_set("set-2xko-duo", "p2", "2-1", false, "tok")
            .await
            .unwrap();
        service
            .report_set("set-2xko-duo", "p3", "0-0", true, "tok")
            .await
            .unwrap();

        let calls = reported_vars.lock();
        assert_eq!(calls.len(), 3);
        assert_eq!(calls[0]["winnerId"], json!("ent-duo"));
        assert_eq!(
            calls[0]["gameData"],
            json!([
                { "winnerId": "ent-duo", "gameNum": 1 },
                { "winnerId": "ent-duo", "gameNum": 2 },
                { "winnerId": "ent-solo", "gameNum": 3 },
            ])
        );
        assert_eq!(calls[1]["winnerId"], json!("ent-duo"));
        assert_eq!(calls[2]["winnerId"], json!("ent-solo"));
        assert_eq!(calls[2]["isDQ"], json!(true));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[tokio::test]
    async fn fetch_event_history_snapshot_fetches_past_350_sets_with_bounded_concurrency() {
        let in_flight = Arc::new(AtomicUsize::new(0));
        let max_in_flight = Arc::new(AtomicUsize::new(0));
        let in_flight_clone = in_flight.clone();
        let max_in_flight_clone = max_in_flight.clone();

        let mock_app = Router::new().route(
            "/gql",
            post(move |Json(body): Json<Value>| {
                let in_flight = in_flight_clone.clone();
                let max_in_flight = max_in_flight_clone.clone();
                async move {
                    let query = body.get("query").and_then(Value::as_str).unwrap_or("");
                    let vars = body.get("variables").cloned().unwrap_or(Value::Null);

                    if query.contains("HistoryEventStandings") {
                        return Json(json!({
                            "data": {
                                "event": {
                                    "standings": {
                                        "pageInfo": { "totalPages": 1 },
                                        "nodes": [
                                            { "placement": 1, "entrant": { "id": 1, "name": "P1", "initialSeedNum": 1, "participants": [{ "id": 101, "gamerTag": "P1", "prefix": null, "player": { "id": 1001 }, "user": null }] } },
                                            { "placement": 2, "entrant": { "id": 2, "name": "P2", "initialSeedNum": 2, "participants": [{ "id": 102, "gamerTag": "P2", "prefix": null, "player": { "id": 1002 }, "user": null }] } }
                                        ]
                                    }
                                }
                            }
                        }));
                    }

                    if query.contains("HistoryEventSets") {
                        let page = vars.get("page").and_then(Value::as_i64).unwrap_or(1);
                        let current = in_flight.fetch_add(1, Ordering::SeqCst) + 1;
                        max_in_flight.fetch_max(current, Ordering::SeqCst);
                        tokio::time::sleep(Duration::from_millis(10)).await;
                        in_flight.fetch_sub(1, Ordering::SeqCst);

                        let nodes: Vec<Value> = (0..35)
                            .map(|idx| {
                                let set_id = (page - 1) * 35 + idx + 1;
                                json!({
                                    "id": set_id,
                                    "fullRoundText": "Winners Round 1",
                                    "round": 1,
                                    "winnerId": 1,
                                    "completedAt": 1700000000 + set_id,
                                    "slots": [
                                        { "entrant": { "id": 1, "name": "P1", "participants": [{ "id": 101, "gamerTag": "P1", "prefix": null }] }, "standing": { "stats": { "score": { "value": 2 } } } },
                                        { "entrant": { "id": 2, "name": "P2", "participants": [{ "id": 102, "gamerTag": "P2", "prefix": null }] }, "standing": { "stats": { "score": { "value": 0 } } } }
                                    ]
                                })
                            })
                            .collect();

                        return Json(json!({
                            "data": {
                                "event": {
                                    "sets": {
                                        "pageInfo": { "totalPages": 12 },
                                        "nodes": nodes
                                    }
                                }
                            }
                        }));
                    }

                    Json(json!({ "data": {} }))
                }
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, mock_app).await;
        });

        let temp_dir = std::env::temp_dir().join(format!(
            "scoreko_startgg_history_pages_{}",
            std::process::id()
        ));
        let bundle_config = Arc::new(BundleConfig::default());
        let replicants = Arc::new(ReplicantStore::new(temp_dir.clone(), &bundle_config).unwrap());
        let token_store = Arc::new(TokenStore::new(
            replicants.clone(),
            temp_dir.join("key.txt"),
        ));
        let oauth_server = Arc::new(OAuthServer::default_startgg(9095));
        let api_client = StartggApiClient::new().with_endpoint(format!("http://{}/gql", addr));
        let service = StartggService::new(replicants, bundle_config, token_store, oauth_server)
            .with_api_client(api_client);

        let tournament = StartGGHistoryTournament {
            id: "t-1".to_string(),
            name: "Big Major".to_string(),
            slug: "tournament/big-major".to_string(),
            url: None,
            start_at: Some(1700000000),
            end_at: Some(1700010000),
            completed: true,
            num_attendees: Some(256),
            events: Vec::new(),
        };
        let event = StartGGHistoryEvent {
            id: "ev-1".to_string(),
            name: "SF6 Singles".to_string(),
            num_entrants: Some(256),
            completed: true,
            game_name: Some("Street Fighter 6".to_string()),
        };

        let snapshot = service
            .fetch_event_history_snapshot(&tournament, &event, "tok")
            .await
            .unwrap();

        assert_eq!(snapshot.sets.len(), 12 * 35);
        assert!(
            max_in_flight.load(Ordering::SeqCst) <= PAGE_FETCH_CONCURRENCY,
            "peak in-flight set page requests {} exceeded {}",
            max_in_flight.load(Ordering::SeqCst),
            PAGE_FETCH_CONCURRENCY
        );

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[tokio::test]
    async fn build_recent_participants_index_bounds_concurrent_requests() {
        let in_flight = Arc::new(AtomicUsize::new(0));
        let max_in_flight = Arc::new(AtomicUsize::new(0));
        let in_flight_clone = in_flight.clone();
        let max_in_flight_clone = max_in_flight.clone();

        let mock_app = Router::new().route(
            "/gql",
            post(move |Json(body): Json<Value>| {
                let in_flight = in_flight_clone.clone();
                let max_in_flight = max_in_flight_clone.clone();
                async move {
                    let query = body.get("query").and_then(Value::as_str).unwrap_or("");
                    let vars = body.get("variables").cloned().unwrap_or(Value::Null);

                    if query.contains("RecentTournaments") {
                        let nodes: Vec<Value> = (1..=8)
                            .map(|i| {
                                json!({
                                    "id": i,
                                    "name": format!("Weekly {}", i),
                                    "slug": format!("tournament/weekly-{}", i),
                                    "startAt": 1000 + i,
                                    "endAt": 1100 + i
                                })
                            })
                            .collect();
                        return Json(json!({
                            "data": { "currentUser": { "tournaments": { "nodes": nodes } } }
                        }));
                    }

                    if query.contains("TournamentParticipants") {
                        let slug = vars.get("slug").and_then(Value::as_str).unwrap_or("");
                        let page = vars.get("page").and_then(Value::as_i64).unwrap_or(1);
                        let current = in_flight.fetch_add(1, Ordering::SeqCst) + 1;
                        max_in_flight.fetch_max(current, Ordering::SeqCst);
                        tokio::time::sleep(Duration::from_millis(10)).await;
                        in_flight.fetch_sub(1, Ordering::SeqCst);

                        return Json(json!({
                            "data": {
                                "tournament": {
                                    "participants": {
                                        "pageInfo": { "totalPages": 3 },
                                        "nodes": [{
                                            "id": page,
                                            "gamerTag": format!("Player-{}-p{}", slug, page),
                                            "prefix": null,
                                            "user": null
                                        }]
                                    }
                                }
                            }
                        }));
                    }

                    Json(json!({ "data": {} }))
                }
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, mock_app).await;
        });

        let temp_dir = std::env::temp_dir().join(format!(
            "scoreko_startgg_enrich_concurrency_{}",
            std::process::id()
        ));
        let bundle_config = Arc::new(BundleConfig::default());
        let replicants = Arc::new(ReplicantStore::new(temp_dir.clone(), &bundle_config).unwrap());
        let token_store = Arc::new(TokenStore::new(
            replicants.clone(),
            temp_dir.join("key.txt"),
        ));
        let oauth_server = Arc::new(OAuthServer::default_startgg(9096));
        let api_client = StartggApiClient::new().with_endpoint(format!("http://{}/gql", addr));
        let service = StartggService::new(replicants, bundle_config, token_store, oauth_server)
            .with_api_client(api_client);

        let index = service
            .build_recent_participants_index("tok")
            .await
            .unwrap();
        assert_eq!(index.len(), 24);
        assert!(
            max_in_flight.load(Ordering::SeqCst) <= PAGE_FETCH_CONCURRENCY,
            "peak in-flight enrich requests {} exceeded {}",
            max_in_flight.load(Ordering::SeqCst),
            PAGE_FETCH_CONCURRENCY
        );

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
