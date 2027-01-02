pub mod api;
pub mod handlers;
pub mod mapping;
pub mod oauth;
pub mod queries;
pub mod service;

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum GraphqlId {
    Int(i64),
    Uint(u64),
    String(String),
}

impl Default for GraphqlId {
    fn default() -> Self {
        Self::String(String::new())
    }
}

impl fmt::Display for GraphqlId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GraphqlId::Int(v) => write!(f, "{}", v),
            GraphqlId::Uint(v) => write!(f, "{}", v),
            GraphqlId::String(s) => write!(f, "{}", s),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGGraphQLError {
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGGraphQLResponse<T> {
    pub data: Option<T>,
    #[serde(default)]
    pub errors: Option<Vec<StartGGGraphQLError>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentTournament {
    pub id: GraphqlId,
    pub name: String,
    pub slug: String,
    pub start_at: Option<i64>,
    pub end_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedPlayer {
    pub id: String,
    pub gamertag: String,
    pub name: String,
    pub team: String,
    pub country: String,
    pub twitter: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub twitch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub startgg_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub challonge_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_rank: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_in: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_in_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub misc: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OAuthTokenResponse {
    #[serde(default)]
    pub access_token: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub error_description: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum OAuthMode {
    #[serde(rename_all = "camelCase")]
    Dev {
        client_id: String,
        client_secret: String,
    },
    #[serde(rename_all = "camelCase")]
    Proxy { proxy_base_url: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BracketEvent {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BracketPhase {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BracketPhaseGroup {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BracketPartner {
    pub id: String,
    pub gamertag: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BracketPlayer {
    pub id: String,
    pub gamertag: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partner: Option<BracketPartner>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BracketSet {
    pub id: String,
    pub full_round_text: String,
    pub round: i64,
    pub state: String,
    pub player1: Option<BracketPlayer>,
    pub player2: Option<BracketPlayer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub winner_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identifier: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub station_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamQueueEvent {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamQueueSet {
    pub id: String,
    pub full_round_text: String,
    pub identifier: String,
    pub event: StreamQueueEvent,
    pub player1: Option<BracketPlayer>,
    pub player2: Option<BracketPlayer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub station_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamQueueStream {
    pub id: String,
    pub stream_name: String,
    pub stream_source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamQueueItem {
    pub stream: StreamQueueStream,
    pub sets: Vec<StreamQueueSet>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BracketStanding {
    pub placement: i64,
    pub entrant_id: String,
    pub entrant_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_placement_resolved: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wins: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub losses: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGTournamentDetails {
    pub id: String,
    pub name: String,
    pub slug: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub num_attendees: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_at: Option<i64>,
    #[serde(default)]
    pub streams: Vec<StreamQueueStream>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhaseSeedEntry {
    pub seed_id: String,
    pub seed_num: i64,
    pub entrant_id: String,
    pub entrant_name: String,
    pub gamertag: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSeedMappingInput {
    pub seed_id: String,
    pub seed_num: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGTournamentNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub start_at: Option<i64>,
    #[serde(default)]
    pub end_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGRecentTournamentsConnection {
    #[serde(default)]
    pub nodes: Vec<StartGGTournamentNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGCurrentUser {
    #[serde(default)]
    pub tournaments: Option<StartGGRecentTournamentsConnection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGRecentTournamentsResponse {
    #[serde(default)]
    pub current_user: Option<StartGGCurrentUser>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGLocationNode {
    #[serde(default)]
    pub country: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGAuthorizationNode {
    #[serde(rename = "type", default)]
    pub auth_type: Option<String>,
    #[serde(default)]
    pub external_username: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGImageNode {
    #[serde(rename = "type", default)]
    pub image_type: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGPlayerSummaryNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub gamer_tag: Option<String>,
    #[serde(default)]
    pub prefix: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGUserNode {
    #[serde(default)]
    pub id: Option<GraphqlId>,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub location: Option<StartGGLocationNode>,
    #[serde(default)]
    pub authorizations: Option<Vec<StartGGAuthorizationNode>>,
    #[serde(default)]
    pub images: Option<Vec<StartGGImageNode>>,
    #[serde(default)]
    pub player: Option<StartGGPlayerSummaryNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGPlayerProfileNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub gamer_tag: Option<String>,
    #[serde(default)]
    pub prefix: Option<String>,
    #[serde(default)]
    pub user: Option<StartGGUserNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGUserBySlugResponse {
    #[serde(default)]
    pub user: Option<StartGGUserNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGPlayerByIdResponse {
    #[serde(default)]
    pub player: Option<StartGGPlayerProfileNode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGProfileLookup {
    pub startgg_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slug: Option<String>,
    pub gamertag: String,
    pub name: String,
    pub team: String,
    pub country: String,
    pub twitter: String,
    pub twitch: String,
    pub avatar_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tournament_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGParticipantNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub gamer_tag: Option<String>,
    #[serde(default)]
    pub prefix: Option<String>,
    #[serde(default)]
    pub user: Option<StartGGUserNode>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGPageInfo {
    #[serde(default)]
    pub total_pages: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGParticipantsConnection {
    #[serde(default)]
    pub page_info: StartGGPageInfo,
    #[serde(default)]
    pub nodes: Vec<StartGGParticipantNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGTournamentParticipantsData {
    pub participants: StartGGParticipantsConnection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGTournamentParticipantsResponse {
    #[serde(default)]
    pub tournament: Option<StartGGTournamentParticipantsData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGEventNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGTournamentEventsData {
    #[serde(default)]
    pub events: Option<Vec<StartGGEventNode>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGTournamentEventsResponse {
    #[serde(default)]
    pub tournament: Option<StartGGTournamentEventsData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGPhaseNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGEventPhasesData {
    #[serde(default)]
    pub phases: Option<Vec<StartGGPhaseNode>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGEventPhasesResponse {
    #[serde(default)]
    pub event: Option<StartGGEventPhasesData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGPhaseGroupNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub display_identifier: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGPhaseGroupsConnection {
    #[serde(default)]
    pub nodes: Vec<StartGGPhaseGroupNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGPhaseGroupsData {
    #[serde(default)]
    pub phase_groups: Option<StartGGPhaseGroupsConnection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGPhaseGroupsResponse {
    #[serde(default)]
    pub phase: Option<StartGGPhaseGroupsData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGSetParticipantNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub gamer_tag: String,
    #[serde(default)]
    pub prefix: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGSetEntrantNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub participants: Vec<StartGGSetParticipantNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGScoreValue {
    #[serde(default)]
    pub value: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGStandingStats {
    #[serde(default)]
    pub score: Option<StartGGScoreValue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGSetStandingNode {
    #[serde(default)]
    pub stats: Option<StartGGStandingStats>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGSetSlotNode {
    #[serde(default)]
    pub entrant: Option<StartGGSetEntrantNode>,
    #[serde(default)]
    pub standing: Option<StartGGSetStandingNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGStationNode {
    #[serde(default)]
    pub id: Option<GraphqlId>,
    #[serde(default)]
    pub number: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGSetNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub identifier: Option<String>,
    #[serde(default)]
    pub winner_id: Option<GraphqlId>,
    #[serde(default)]
    pub full_round_text: Option<String>,
    #[serde(default)]
    pub round: Option<i64>,
    #[serde(default)]
    pub state: Option<i64>,
    #[serde(default)]
    pub station: Option<StartGGStationNode>,
    #[serde(default)]
    pub stream: Option<StartGGStreamNode>,
    #[serde(default)]
    pub slots: Vec<StartGGSetSlotNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGSetsConnection {
    #[serde(default)]
    pub page_info: StartGGPageInfo,
    #[serde(default)]
    pub nodes: Vec<StartGGSetNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGPhaseGroupSetsData {
    pub sets: StartGGSetsConnection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGPhaseGroupSetsResponse {
    #[serde(default)]
    pub phase_group: Option<StartGGPhaseGroupSetsData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGReportSetParticipantId {
    pub id: GraphqlId,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGReportSetEntrantNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub participants: Vec<StartGGReportSetParticipantId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGReportSetSlotNode {
    #[serde(default)]
    pub entrant: Option<StartGGReportSetEntrantNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGReportSetData {
    #[serde(default)]
    pub slots: Vec<StartGGReportSetSlotNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGReportSetResponse {
    #[serde(default)]
    pub set: Option<StartGGReportSetData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGStreamNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub stream_name: Option<String>,
    #[serde(default)]
    pub stream_source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGStreamQueueEventNode {
    #[serde(default)]
    pub id: Option<GraphqlId>,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGStreamQueueSetNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub full_round_text: Option<String>,
    #[serde(default)]
    pub identifier: Option<String>,
    #[serde(default)]
    pub round: Option<i64>,
    #[serde(default)]
    pub state: Option<i64>,
    #[serde(default)]
    pub station: Option<StartGGStationNode>,
    #[serde(default)]
    pub event: Option<StartGGStreamQueueEventNode>,
    #[serde(default)]
    pub slots: Vec<StartGGSetSlotNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGStreamQueueNode {
    #[serde(default)]
    pub stream: Option<StartGGStreamNode>,
    #[serde(default)]
    pub sets: Option<Vec<StartGGStreamQueueSetNode>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGTournamentStreamQueueData {
    #[serde(default)]
    pub stream_queue: Option<Vec<StartGGStreamQueueNode>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGStreamQueueResponse {
    #[serde(default)]
    pub tournament: Option<StartGGTournamentStreamQueueData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGStandingEntrantNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGStandingNode {
    #[serde(default)]
    pub id: Option<GraphqlId>,
    #[serde(default)]
    pub placement: Option<i64>,
    #[serde(default)]
    pub entrant: Option<StartGGStandingEntrantNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGStandingsConnection {
    #[serde(default)]
    pub page_info: Option<StartGGPageInfo>,
    #[serde(default)]
    pub nodes: Vec<StartGGStandingNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGEventStandingsData {
    #[serde(default)]
    pub standings: Option<StartGGStandingsConnection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGEventStandingsResponse {
    #[serde(default)]
    pub event: Option<StartGGEventStandingsData>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TournamentStation {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGStationsConnection {
    #[serde(default)]
    pub page_info: Option<StartGGPageInfo>,
    #[serde(default)]
    pub nodes: Vec<StartGGStationNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGTournamentStationsData {
    #[serde(default)]
    pub stations: Option<StartGGStationsConnection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGTournamentStationsResponse {
    #[serde(default)]
    pub tournament: Option<StartGGTournamentStationsData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGAssignStationSet {
    pub id: GraphqlId,
    #[serde(default)]
    pub station: Option<StartGGStationNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGAssignStationResponse {
    #[serde(default)]
    pub assign_station: Option<StartGGAssignStationSet>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGTournamentDetailsNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub num_attendees: Option<i64>,
    #[serde(default)]
    pub state: Option<i64>,
    #[serde(default)]
    pub start_at: Option<i64>,
    #[serde(default)]
    pub end_at: Option<i64>,
    #[serde(default)]
    pub streams: Option<Vec<StartGGStreamNode>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGTournamentDetailsResponse {
    #[serde(default)]
    pub tournament: Option<StartGGTournamentDetailsNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGAssignStreamSet {
    pub id: GraphqlId,
    #[serde(default)]
    pub stream: Option<StartGGStreamNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGAssignStreamResponse {
    #[serde(default)]
    pub assign_stream: Option<StartGGAssignStreamSet>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGSeedEntrantNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub participants: Vec<StartGGSetParticipantNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGSeedNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub seed_num: Option<i64>,
    #[serde(default)]
    pub entrant: Option<StartGGSeedEntrantNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGPhaseSeedsConnection {
    #[serde(default)]
    pub page_info: Option<StartGGPageInfo>,
    #[serde(default)]
    pub nodes: Vec<StartGGSeedNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGPhaseSeedsData {
    #[serde(default)]
    pub seeds: Option<StartGGPhaseSeedsConnection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGPhaseSeedsResponse {
    #[serde(default)]
    pub phase: Option<StartGGPhaseSeedsData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGUpsertStationResponse {
    #[serde(default)]
    pub upsert_station: Option<StartGGStationNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGVideogameNode {
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGHistoryEventNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub num_entrants: Option<i64>,
    #[serde(default)]
    pub state: Option<Value>,
    #[serde(default)]
    pub videogame: Option<StartGGVideogameNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGHistoryTournamentNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub start_at: Option<i64>,
    #[serde(default)]
    pub end_at: Option<i64>,
    #[serde(default)]
    pub state: Option<Value>,
    #[serde(default)]
    pub num_attendees: Option<i64>,
    #[serde(default)]
    pub events: Option<Vec<StartGGHistoryEventNode>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGHistoryTournamentsConnection {
    #[serde(default)]
    pub page_info: Option<StartGGPageInfo>,
    #[serde(default)]
    pub nodes: Vec<StartGGHistoryTournamentNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGHistoryCurrentUser {
    #[serde(default)]
    pub tournaments: Option<StartGGHistoryTournamentsConnection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGAdminTournamentsHistoryResponse {
    #[serde(default)]
    pub current_user: Option<StartGGHistoryCurrentUser>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGHistoryPlayerRef {
    pub id: GraphqlId,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGHistoryUserRef {
    #[serde(default)]
    pub id: Option<GraphqlId>,
    #[serde(default)]
    pub slug: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGHistoryParticipantNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub gamer_tag: Option<String>,
    #[serde(default)]
    pub prefix: Option<String>,
    #[serde(default)]
    pub player: Option<StartGGHistoryPlayerRef>,
    #[serde(default)]
    pub user: Option<StartGGHistoryUserRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGHistoryStandingEntrantNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub initial_seed_num: Option<i64>,
    #[serde(default)]
    pub participants: Vec<StartGGHistoryParticipantNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGHistoryStandingNode {
    #[serde(default)]
    pub placement: Option<i64>,
    #[serde(default)]
    pub entrant: Option<StartGGHistoryStandingEntrantNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGHistoryStandingsConnection {
    #[serde(default)]
    pub page_info: Option<StartGGPageInfo>,
    #[serde(default)]
    pub nodes: Vec<StartGGHistoryStandingNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGHistoryEventStandingsData {
    #[serde(default)]
    pub standings: Option<StartGGHistoryStandingsConnection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGHistoryEventStandingsResponse {
    #[serde(default)]
    pub event: Option<StartGGHistoryEventStandingsData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGHistorySetEntrantNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub participants: Vec<StartGGSetParticipantNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGHistorySetSlotNode {
    #[serde(default)]
    pub entrant: Option<StartGGHistorySetEntrantNode>,
    #[serde(default)]
    pub standing: Option<StartGGSetStandingNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGHistorySetNode {
    pub id: GraphqlId,
    #[serde(default)]
    pub full_round_text: Option<String>,
    #[serde(default)]
    pub round: Option<i64>,
    #[serde(default)]
    pub winner_id: Option<GraphqlId>,
    #[serde(default)]
    pub completed_at: Option<i64>,
    #[serde(default)]
    pub slots: Vec<StartGGHistorySetSlotNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartGGHistorySetsConnection {
    #[serde(default)]
    pub page_info: Option<StartGGPageInfo>,
    #[serde(default)]
    pub nodes: Vec<StartGGHistorySetNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGHistoryEventSetsData {
    #[serde(default)]
    pub sets: Option<StartGGHistorySetsConnection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartGGHistoryEventSetsResponse {
    #[serde(default)]
    pub event: Option<StartGGHistoryEventSetsData>,
}

#[derive(Debug, Clone)]
pub struct StartGGHistoryEvent {
    pub id: String,
    pub name: String,
    pub num_entrants: Option<i64>,
    pub completed: bool,
    pub game_name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct StartGGHistoryTournament {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub url: Option<String>,
    pub start_at: Option<i64>,
    pub end_at: Option<i64>,
    pub completed: bool,
    pub num_attendees: Option<i64>,
    pub events: Vec<StartGGHistoryEvent>,
}
