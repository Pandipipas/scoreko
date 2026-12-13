pub mod handlers;
pub mod service;

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

pub const PLAYER_HISTORY_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerHistoryStoreFile {
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_synced_at: Option<i64>,
    #[serde(default)]
    pub last_sync_by_provider: HashMap<String, i64>,
    #[serde(default)]
    pub tournaments: BTreeMap<String, TournamentHistoryRecord>,
}

impl PlayerHistoryStoreFile {
    pub fn empty() -> Self {
        Self {
            version: PLAYER_HISTORY_SCHEMA_VERSION,
            last_synced_at: None,
            last_sync_by_provider: HashMap::new(),
            tournaments: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TournamentHistoryRecord {
    pub key: String,
    pub provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tournament_id: Option<String>,
    pub tournament_slug: String,
    pub tournament_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tournament_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_at: Option<i64>,
    #[serde(default)]
    pub completed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub num_entrants: Option<i64>,
    pub synced_at: i64,
    #[serde(default)]
    pub participants: Vec<HistoryParticipant>,
    #[serde(default)]
    pub sets: Vec<HistorySet>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryParticipant {
    pub entrant_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub participant_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub startgg_user_slug: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub startgg_player_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub challonge_username: Option<String>,
    pub gamertag: String,
    #[serde(default)]
    pub team: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistorySet {
    pub id: String,
    #[serde(default)]
    pub round_text: String,
    #[serde(default)]
    pub round: i64,
    #[serde(default)]
    pub p1_entrant_id: String,
    #[serde(default)]
    pub p1_gamertag: String,
    #[serde(default)]
    pub p1_team: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p1_score: Option<i64>,
    #[serde(default)]
    pub p2_entrant_id: String,
    #[serde(default)]
    pub p2_gamertag: String,
    #[serde(default)]
    pub p2_team: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p2_score: Option<i64>,
    pub winner_side: u8,
    #[serde(default)]
    pub is_dq: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerProfileQuery {
    #[serde(default)]
    pub player_id: String,
    #[serde(default)]
    pub gamertag: String,
    #[serde(default)]
    pub startgg_id: String,
    #[serde(default)]
    pub challonge_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerStreak {
    pub kind: String,
    pub count: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerStatsSummary {
    pub tournaments_count: u32,
    pub events_count: u32,
    pub sets_played: u32,
    pub sets_won: u32,
    pub sets_lost: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub win_rate: Option<f64>,
    pub games_won: u32,
    pub games_lost: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub best_placement: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avg_placement: Option<f64>,
    pub first_places: u32,
    pub podiums: u32,
    pub top8s: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_streak: Option<PlayerStreak>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerTournamentHistoryItem {
    pub key: String,
    pub provider: String,
    pub tournament_slug: String,
    pub tournament_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tournament_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_at: Option<i64>,
    pub completed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub num_entrants: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<i64>,
    pub sets_won: u32,
    pub sets_lost: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSetHistoryItem {
    pub set_id: String,
    pub provider: String,
    pub tournament_name: String,
    pub tournament_slug: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_name: Option<String>,
    pub round_text: String,
    pub opponent_gamertag: String,
    #[serde(default)]
    pub opponent_team: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent_player_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_score: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent_score: Option<i64>,
    pub won: bool,
    pub is_dq: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerHeadToHeadItem {
    pub opponent_key: String,
    pub opponent_gamertag: String,
    #[serde(default)]
    pub opponent_team: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent_player_id: Option<String>,
    pub sets_played: u32,
    pub wins: u32,
    pub losses: u32,
    pub win_rate: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_played_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerProfileResponse {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_synced_at: Option<i64>,
    pub synced_tournaments_count: u32,
    pub summary: PlayerStatsSummary,
    pub tournaments: Vec<PlayerTournamentHistoryItem>,
    pub recent_sets: Vec<PlayerSetHistoryItem>,
    pub rivals: Vec<PlayerHeadToHeadItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerHistorySummary {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_synced_at: Option<i64>,
    pub last_sync_by_provider: HashMap<String, i64>,
    pub synced_tournaments_count: u32,
    pub synced_events_count: u32,
    pub total_sets_count: u32,
    pub is_syncing: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerHistorySyncResult {
    pub tournaments_scanned: u32,
    pub events_added: u32,
    pub events_updated: u32,
    pub events_skipped: u32,
    pub sets_indexed: u32,
    #[serde(default)]
    pub errors: Vec<String>,
    pub synced_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalSetPlayerInput {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub gamertag: String,
    #[serde(default)]
    pub team: String,
    #[serde(default)]
    pub score: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalSetRecordInput {
    pub provider: String,
    pub tournament_slug: String,
    pub tournament_name: String,
    #[serde(default)]
    pub tournament_url: Option<String>,
    #[serde(default)]
    pub event_id: Option<String>,
    #[serde(default)]
    pub event_name: Option<String>,
    #[serde(default)]
    pub game_name: Option<String>,
    pub set_id: String,
    #[serde(default)]
    pub round_text: String,
    #[serde(default)]
    pub round: i64,
    pub player1: LocalSetPlayerInput,
    pub player2: LocalSetPlayerInput,
    pub winner_side: u8,
    #[serde(default)]
    pub is_dq: bool,
    #[serde(default)]
    pub completed_at: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StandingSnapshotEntry {
    pub entrant_id: String,
    pub entrant_name: String,
    pub placement: i64,
    #[serde(default)]
    pub seed: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StandingsSnapshotInput {
    pub provider: String,
    pub tournament_slug: String,
    pub tournament_name: String,
    #[serde(default)]
    pub tournament_url: Option<String>,
    #[serde(default)]
    pub event_id: Option<String>,
    #[serde(default)]
    pub event_name: Option<String>,
    #[serde(default)]
    pub game_name: Option<String>,
    #[serde(default)]
    pub standings: Vec<StandingSnapshotEntry>,
}

pub fn build_history_key(provider: &str, slug: &str, event_id: Option<&str>) -> String {
    let prov = provider.trim().to_ascii_lowercase();
    let clean_slug = slug.trim().to_ascii_lowercase();
    match event_id.map(str::trim).filter(|s| !s.is_empty()) {
        Some(eid) => format!("{}:{}:event:{}", prov, clean_slug, eid),
        None => format!("{}:{}", prov, clean_slug),
    }
}
