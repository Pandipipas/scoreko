pub mod api;
pub mod handlers;
pub mod oauth;
pub mod service;

use serde::{Deserialize, Serialize};

pub use crate::startgg::{
    BracketPlayer, BracketSet, BracketStanding, GraphqlId, ImportedPlayer, OAuthMode,
    OAuthTokenResponse, RecentTournament,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTournamentParams {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tournament_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_signup: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_in_duration: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold_third_place_match: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grand_finals_modifier: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTournamentParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tournament_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_signup: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_in_duration: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold_third_place_match: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grand_finals_modifier: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateParticipantParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub misc: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChallongeTournamentDetails {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub state: String,
    pub tournament_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub full_challonge_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub participants_count: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress_meter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_in_duration: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_signup: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold_third_place_match: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grand_finals_modifier: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkParticipantInput {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub misc: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChallongeStation {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub match_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_url: Option<String>,
}
