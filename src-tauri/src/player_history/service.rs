use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, bail, Result};
use parking_lot::RwLock;
use tokio::sync::Mutex as AsyncMutex;
use tracing::{error, warn};

use crate::challonge::service::ChallongeService;
use crate::player_history::{
    build_history_key, HistoryParticipant, HistorySet, LocalSetRecordInput, PlayerHeadToHeadItem,
    PlayerHistoryStoreFile, PlayerHistorySummary, PlayerHistorySyncResult, PlayerProfileQuery,
    PlayerProfileResponse, PlayerSetHistoryItem, PlayerStatsSummary, PlayerStreak,
    PlayerTournamentHistoryItem, StandingsSnapshotInput, TournamentHistoryRecord,
    PLAYER_HISTORY_SCHEMA_VERSION,
};
use crate::replicants::ReplicantStore;
use crate::startgg::service::StartggService;
use crate::util::fs::{backup_corrupt_file, read_to_string_with_retry, write_atomic};

const DEFAULT_MAX_TOURNAMENTS_PER_PROVIDER: usize = 25;
const MAX_RECENT_SETS: usize = 25;
const MAX_RIVALS: usize = 10;

pub struct PlayerHistoryService {
    file_path: PathBuf,
    replicants: Arc<ReplicantStore>,
    startgg_service: Arc<StartggService>,
    challonge_service: Arc<ChallongeService>,
    data: Arc<RwLock<PlayerHistoryStoreFile>>,
    file_mutex: Arc<AsyncMutex<()>>,
    sync_mutex: Arc<AsyncMutex<()>>,
    is_syncing: Arc<AtomicBool>,
    blocked_by_load_error: Arc<AtomicBool>,
}

impl PlayerHistoryService {
    pub fn new(
        file_path: PathBuf,
        replicants: Arc<ReplicantStore>,
        startgg_service: Arc<StartggService>,
        challonge_service: Arc<ChallongeService>,
    ) -> Self {
        let (loaded, load_failed_without_backup) = load_store_file(&file_path);
        Self {
            file_path,
            replicants,
            startgg_service,
            challonge_service,
            data: Arc::new(RwLock::new(loaded)),
            file_mutex: Arc::new(AsyncMutex::new(())),
            sync_mutex: Arc::new(AsyncMutex::new(())),
            is_syncing: Arc::new(AtomicBool::new(false)),
            blocked_by_load_error: Arc::new(AtomicBool::new(load_failed_without_backup)),
        }
    }

    async fn persist_async(&self) -> Result<()> {
        let _guard = self.file_mutex.lock().await;
        if self.blocked_by_load_error.load(Ordering::Relaxed) && self.file_path.is_file() {
            bail!(
                "Refusing to overwrite {} after a startup read error without backup",
                self.file_path.display()
            );
        }
        let snapshot = self.data.read().clone();
        let path = self.file_path.clone();
        tokio::task::spawn_blocking(move || write_store_file_sync(&path, &snapshot))
            .await
            .map_err(|e| anyhow!("Failed to join player history write task: {}", e))?
    }

    pub fn get_summary(&self) -> PlayerHistorySummary {
        let guard = self.data.read();
        let mut unique_tournaments: HashSet<String> = HashSet::new();
        let mut total_sets: u32 = 0;

        for record in guard.tournaments.values() {
            unique_tournaments.insert(format!(
                "{}:{}",
                record.provider.to_ascii_lowercase(),
                record.tournament_slug.to_ascii_lowercase()
            ));
            total_sets = total_sets.saturating_add(record.sets.len() as u32);
        }

        PlayerHistorySummary {
            last_synced_at: guard.last_synced_at,
            last_sync_by_provider: guard.last_sync_by_provider.clone(),
            synced_tournaments_count: unique_tournaments.len() as u32,
            synced_events_count: guard.tournaments.len() as u32,
            total_sets_count: total_sets,
            is_syncing: self.is_syncing.load(Ordering::Relaxed),
        }
    }

    pub fn get_player_profile(&self, query: &PlayerProfileQuery) -> PlayerProfileResponse {
        let guard = self.data.read();
        let local_players = build_local_players_index(&self.replicants);

        let mut unique_synced_tournaments: HashSet<String> = HashSet::new();
        for rec in guard.tournaments.values() {
            unique_synced_tournaments.insert(format!(
                "{}:{}",
                rec.provider.to_ascii_lowercase(),
                rec.tournament_slug.to_ascii_lowercase()
            ));
        }

        let norm_query = NormalizedPlayerQuery::from_query(query);
        let has_identity = !norm_query.startgg_keys.is_empty()
            || !norm_query.challonge_keys.is_empty()
            || !norm_query.core_tag.is_empty();

        let mut player_tournaments: Vec<PlayerTournamentHistoryItem> = Vec::new();
        let mut player_sets: Vec<(i64, usize, PlayerSetHistoryItem)> = Vec::new();
        let mut h2h_map: HashMap<String, H2HAccumulator> = HashMap::new();
        let mut unique_player_tournaments: HashSet<String> = HashSet::new();

        let mut sets_won: u32 = 0;
        let mut sets_lost: u32 = 0;
        let mut games_won: u32 = 0;
        let mut games_lost: u32 = 0;
        let mut placements: Vec<i64> = Vec::new();
        let mut first_places: u32 = 0;
        let mut podiums: u32 = 0;
        let mut top8s: u32 = 0;

        if has_identity {
            let mut records: Vec<&TournamentHistoryRecord> = guard.tournaments.values().collect();
            records.sort_by_key(|r| {
                (
                    r.start_at.or(r.end_at).unwrap_or(0),
                    r.tournament_slug.clone(),
                )
            });

            for record in records {
                let mut participant_by_entrant: HashMap<&str, &HistoryParticipant> = HashMap::new();
                let mut matched_entrants: HashSet<String> = HashSet::new();
                let mut primary_participant: Option<&HistoryParticipant> = None;

                for p in &record.participants {
                    let eid = p.entrant_id.trim();
                    if !eid.is_empty() {
                        participant_by_entrant.insert(eid, p);
                    }
                    if norm_query.matches_participant(p, &record.provider) {
                        if !eid.is_empty() {
                            matched_entrants.insert(eid.to_string());
                        }
                        if primary_participant.is_none()
                            || (primary_participant.and_then(|cur| cur.placement).is_none()
                                && p.placement.is_some())
                        {
                            primary_participant = Some(p);
                        }
                    }
                }

                let mut tourney_wins: u32 = 0;
                let mut tourney_losses: u32 = 0;
                let mut participated_via_sets = false;

                for (set_idx, set) in record.sets.iter().enumerate() {
                    let matches_slot = |entrant_id: &str, gamertag: &str| -> bool {
                        let eid = entrant_id.trim();
                        if !eid.is_empty() {
                            if matched_entrants.contains(eid) {
                                return true;
                            }
                            if participant_by_entrant.contains_key(eid) {
                                return false;
                            }
                        }
                        matched_entrants.is_empty() && norm_query.matches_gamertag(gamertag)
                    };
                    let matches_p1 = matches_slot(&set.p1_entrant_id, &set.p1_gamertag);
                    let matches_p2 =
                        !matches_p1 && matches_slot(&set.p2_entrant_id, &set.p2_gamertag);

                    if !matches_p1 && !matches_p2 {
                        continue;
                    }
                    participated_via_sets = true;

                    let (won, player_score, opp_score, opp_entrant_id, opp_tag, opp_team) =
                        if matches_p1 {
                            (
                                set.winner_side == 1,
                                set.p1_score,
                                set.p2_score,
                                set.p2_entrant_id.as_str(),
                                set.p2_gamertag.as_str(),
                                set.p2_team.as_str(),
                            )
                        } else {
                            (
                                set.winner_side == 2,
                                set.p2_score,
                                set.p1_score,
                                set.p1_entrant_id.as_str(),
                                set.p1_gamertag.as_str(),
                                set.p1_team.as_str(),
                            )
                        };

                    if won {
                        tourney_wins += 1;
                        sets_won += 1;
                    } else {
                        tourney_losses += 1;
                        sets_lost += 1;
                    }

                    if !set.is_dq {
                        if let Some(ps) = player_score.filter(|&v| v > 0) {
                            games_won = games_won.saturating_add(ps as u32);
                        }
                        if let Some(os) = opp_score.filter(|&v| v > 0) {
                            games_lost = games_lost.saturating_add(os as u32);
                        }
                    }

                    let opp_participant =
                        participant_by_entrant.get(opp_entrant_id.trim()).copied();
                    let opp_display_tag = if !opp_tag.trim().is_empty() {
                        opp_tag.trim().to_string()
                    } else if let Some(op) = opp_participant {
                        op.gamertag.clone()
                    } else {
                        "Unknown".to_string()
                    };
                    let opp_display_team = if !opp_team.trim().is_empty() {
                        opp_team.trim().to_string()
                    } else {
                        opp_participant
                            .map(|op| op.team.clone())
                            .unwrap_or_default()
                    };
                    let opp_local_id =
                        local_players.resolve(opp_participant, &opp_display_tag, &record.provider);

                    let opp_key = build_opponent_key(
                        opp_local_id.as_deref(),
                        opp_participant,
                        &opp_display_tag,
                    );
                    let set_ts = set
                        .completed_at
                        .or(record.end_at)
                        .or(record.start_at)
                        .unwrap_or(0);

                    let h2h = h2h_map
                        .entry(opp_key.clone())
                        .or_insert_with(|| H2HAccumulator {
                            opponent_key: opp_key,
                            opponent_gamertag: opp_display_tag.clone(),
                            opponent_team: opp_display_team.clone(),
                            opponent_player_id: opp_local_id.clone(),
                            wins: 0,
                            losses: 0,
                            last_played_at: None,
                        });
                    if won {
                        h2h.wins += 1;
                    } else {
                        h2h.losses += 1;
                    }
                    if h2h.opponent_team.is_empty() && !opp_display_team.is_empty() {
                        h2h.opponent_team = opp_display_team.clone();
                    }
                    if h2h.opponent_player_id.is_none() && opp_local_id.is_some() {
                        h2h.opponent_player_id = opp_local_id.clone();
                    }
                    if set_ts > 0 && h2h.last_played_at.map(|prev| set_ts > prev).unwrap_or(true) {
                        h2h.last_played_at = Some(set_ts);
                        h2h.opponent_gamertag = opp_display_tag.clone();
                    }

                    player_sets.push((
                        set_ts,
                        set_idx,
                        PlayerSetHistoryItem {
                            set_id: set.id.clone(),
                            provider: record.provider.clone(),
                            tournament_name: record.tournament_name.clone(),
                            tournament_slug: record.tournament_slug.clone(),
                            event_name: record.event_name.clone(),
                            game_name: record.game_name.clone(),
                            round_text: set.round_text.clone(),
                            opponent_gamertag: opp_display_tag,
                            opponent_team: opp_display_team,
                            opponent_player_id: opp_local_id,
                            player_score,
                            opponent_score: opp_score,
                            won,
                            is_dq: set.is_dq,
                            completed_at: set.completed_at.or(record.start_at),
                        },
                    ));
                }

                if primary_participant.is_none() && !participated_via_sets {
                    continue;
                }

                unique_player_tournaments.insert(format!(
                    "{}:{}",
                    record.provider.to_ascii_lowercase(),
                    record.tournament_slug.to_ascii_lowercase()
                ));

                let placement = primary_participant.and_then(|p| p.placement);
                let seed = primary_participant.and_then(|p| p.seed);
                if let Some(pl) = placement.filter(|&v| v > 0) {
                    placements.push(pl);
                    if pl == 1 {
                        first_places += 1;
                    }
                    if pl <= 3 {
                        podiums += 1;
                    }
                    if pl <= 8 {
                        top8s += 1;
                    }
                }

                player_tournaments.push(PlayerTournamentHistoryItem {
                    key: record.key.clone(),
                    provider: record.provider.clone(),
                    tournament_slug: record.tournament_slug.clone(),
                    tournament_name: record.tournament_name.clone(),
                    tournament_url: record.tournament_url.clone(),
                    event_name: record.event_name.clone(),
                    game_name: record.game_name.clone(),
                    start_at: record.start_at.or(record.end_at),
                    completed: record.completed,
                    num_entrants: record.num_entrants,
                    placement,
                    seed,
                    sets_won: tourney_wins,
                    sets_lost: tourney_losses,
                });
            }
        }

        player_tournaments.sort_by(|a, b| {
            b.start_at
                .unwrap_or(0)
                .cmp(&a.start_at.unwrap_or(0))
                .then_with(|| a.tournament_name.cmp(&b.tournament_name))
        });

        // chronological order for streak, then reverse for recent sets
        player_sets.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

        let current_streak = compute_current_streak(&player_sets);

        let recent_sets: Vec<PlayerSetHistoryItem> = player_sets
            .into_iter()
            .rev()
            .take(MAX_RECENT_SETS)
            .map(|(_, _, item)| item)
            .collect();

        let mut rivals: Vec<PlayerHeadToHeadItem> = h2h_map
            .into_values()
            .map(|acc| {
                let total = acc.wins + acc.losses;
                let win_rate = if total > 0 {
                    ((acc.wins as f64) * 1000.0 / (total as f64)).round() / 10.0
                } else {
                    0.0
                };
                PlayerHeadToHeadItem {
                    opponent_key: acc.opponent_key,
                    opponent_gamertag: acc.opponent_gamertag,
                    opponent_team: acc.opponent_team,
                    opponent_player_id: acc.opponent_player_id,
                    sets_played: total,
                    wins: acc.wins,
                    losses: acc.losses,
                    win_rate,
                    last_played_at: acc.last_played_at,
                }
            })
            .collect();
        rivals.sort_by(|a, b| {
            b.sets_played
                .cmp(&a.sets_played)
                .then_with(|| {
                    b.last_played_at
                        .unwrap_or(0)
                        .cmp(&a.last_played_at.unwrap_or(0))
                })
                .then_with(|| a.opponent_gamertag.cmp(&b.opponent_gamertag))
        });
        rivals.truncate(MAX_RIVALS);

        let sets_played = sets_won + sets_lost;
        let win_rate = (sets_played > 0)
            .then(|| ((sets_won as f64) * 1000.0 / (sets_played as f64)).round() / 10.0);
        let best_placement = placements.iter().copied().min();
        let avg_placement = (!placements.is_empty()).then(|| {
            let sum: i64 = placements.iter().sum();
            ((sum as f64) * 10.0 / (placements.len() as f64)).round() / 10.0
        });

        PlayerProfileResponse {
            last_synced_at: guard.last_synced_at,
            synced_tournaments_count: unique_synced_tournaments.len() as u32,
            summary: PlayerStatsSummary {
                tournaments_count: unique_player_tournaments.len() as u32,
                events_count: player_tournaments.len() as u32,
                sets_played,
                sets_won,
                sets_lost,
                win_rate,
                games_won,
                games_lost,
                best_placement,
                avg_placement,
                first_places,
                podiums,
                top8s,
                current_streak,
            },
            tournaments: player_tournaments,
            recent_sets,
            rivals,
        }
    }

    pub async fn sync_tournaments(
        &self,
        provider_filter: &str,
        force: bool,
        max_tournaments: Option<usize>,
    ) -> Result<PlayerHistorySyncResult, String> {
        let Ok(_sync_guard) = self.sync_mutex.try_lock() else {
            return Err("Tournament history sync is already in progress".to_string());
        };
        self.is_syncing.store(true, Ordering::SeqCst);
        let reset_flag = SyncFlagGuard(self.is_syncing.clone());

        let limit = max_tournaments
            .unwrap_or(DEFAULT_MAX_TOURNAMENTS_PER_PROVIDER)
            .clamp(1, 100);
        let sync_startgg = provider_filter == "all" || provider_filter == "startgg";
        let sync_challonge = provider_filter == "all" || provider_filter == "challonge";

        let mut result = PlayerHistorySyncResult {
            synced_at: chrono::Utc::now().timestamp(),
            ..Default::default()
        };
        let mut any_provider_attempted = false;

        if sync_startgg {
            if let Some(token) = self
                .startgg_service
                .token_store
                .get_token("startgg")
                .filter(|t| !t.trim().is_empty())
            {
                any_provider_attempted = true;
                match self
                    .sync_startgg_provider(&token, force, limit, &mut result)
                    .await
                {
                    Ok(()) => {
                        let now = chrono::Utc::now().timestamp();
                        {
                            let mut guard = self.data.write();
                            guard.last_synced_at = Some(now);
                            guard
                                .last_sync_by_provider
                                .insert("startgg".to_string(), now);
                        }
                        if let Err(err) = self.persist_async().await {
                            warn!(
                                "Failed to persist player history after start.gg sync: {}",
                                err
                            );
                            return Err(format!("Failed to save player history: {}", err));
                        }
                    }
                    Err(err) => {
                        result.errors.push(format!("start.gg: {}", err));
                    }
                }
            }
        }

        if sync_challonge {
            if let Some(token) = self
                .challonge_service
                .token_store
                .get_token("challonge")
                .filter(|t| !t.trim().is_empty())
            {
                any_provider_attempted = true;
                match self
                    .sync_challonge_provider(&token, force, limit, &mut result)
                    .await
                {
                    Ok(()) => {
                        let now = chrono::Utc::now().timestamp();
                        {
                            let mut guard = self.data.write();
                            guard.last_synced_at = Some(now);
                            guard
                                .last_sync_by_provider
                                .insert("challonge".to_string(), now);
                        }
                        if let Err(err) = self.persist_async().await {
                            warn!(
                                "Failed to persist player history after Challonge sync: {}",
                                err
                            );
                            return Err(format!("Failed to save player history: {}", err));
                        }
                    }
                    Err(err) => {
                        result.errors.push(format!("Challonge: {}", err));
                    }
                }
            }
        }

        drop(reset_flag);

        if !any_provider_attempted {
            return Err("No connected start.gg or Challonge account to sync".to_string());
        }

        result.synced_at = chrono::Utc::now().timestamp();
        Ok(result)
    }

    async fn sync_startgg_provider(
        &self,
        token: &str,
        force: bool,
        max_tournaments: usize,
        result: &mut PlayerHistorySyncResult,
    ) -> Result<(), String> {
        let tournaments = self
            .startgg_service
            .fetch_admin_tournaments_for_history(token, max_tournaments)
            .await?;

        for tournament in &tournaments {
            result.tournaments_scanned += 1;
            for event in &tournament.events {
                let key = build_history_key("startgg", &tournament.slug, Some(&event.id));
                let already_completed = {
                    let guard = self.data.read();
                    guard
                        .tournaments
                        .get(&key)
                        .map(|r| r.completed)
                        .unwrap_or(false)
                };

                if !force && already_completed {
                    result.events_skipped += 1;
                    continue;
                }

                match self
                    .startgg_service
                    .fetch_event_history_snapshot(tournament, event, token)
                    .await
                {
                    Ok(snapshot) => {
                        result.sets_indexed += snapshot.sets.len() as u32;
                        let mut guard = self.data.write();
                        let existed = guard.tournaments.contains_key(&key);
                        guard.tournaments.insert(key, snapshot);
                        if existed {
                            result.events_updated += 1;
                        } else {
                            result.events_added += 1;
                        }
                    }
                    Err(err) => {
                        warn!(
                            "Failed to fetch start.gg history for {}/{}: {}",
                            tournament.slug, event.name, err
                        );
                        result
                            .errors
                            .push(format!("{} ({}): {}", tournament.name, event.name, err));
                    }
                }
            }
        }

        Ok(())
    }

    async fn sync_challonge_provider(
        &self,
        token: &str,
        force: bool,
        max_tournaments: usize,
        result: &mut PlayerHistorySyncResult,
    ) -> Result<(), String> {
        let tournaments = self
            .challonge_service
            .fetch_tournaments_for_history(token, max_tournaments)
            .await?;

        for tournament in &tournaments {
            result.tournaments_scanned += 1;
            let key = build_history_key("challonge", &tournament.slug, None);
            let already_completed = {
                let guard = self.data.read();
                guard
                    .tournaments
                    .get(&key)
                    .map(|r| r.completed)
                    .unwrap_or(false)
            };

            if !force && already_completed {
                result.events_skipped += 1;
                continue;
            }

            match self
                .challonge_service
                .fetch_tournament_history_snapshot(tournament, token)
                .await
            {
                Ok(snapshot) => {
                    result.sets_indexed += snapshot.sets.len() as u32;
                    let mut guard = self.data.write();
                    let existed = guard.tournaments.contains_key(&key);
                    guard.tournaments.insert(key, snapshot);
                    if existed {
                        result.events_updated += 1;
                    } else {
                        result.events_added += 1;
                    }
                }
                Err(err) => {
                    warn!(
                        "Failed to fetch Challonge history for {}: {}",
                        tournament.slug, err
                    );
                    result.errors.push(format!("{}: {}", tournament.name, err));
                }
            }
        }

        Ok(())
    }

    pub async fn record_local_set(&self, input: LocalSetRecordInput) -> Result<(), String> {
        let slug = input.tournament_slug.trim();
        let set_id = input.set_id.trim();
        if slug.is_empty()
            || set_id.is_empty()
            || (input.winner_side != 1 && input.winner_side != 2)
        {
            return Err("Invalid local set record".to_string());
        }

        let now = chrono::Utc::now().timestamp();
        let key = build_history_key(&input.provider, slug, input.event_id.as_deref());

        {
            let mut guard = self.data.write();
            let record =
                guard
                    .tournaments
                    .entry(key.clone())
                    .or_insert_with(|| TournamentHistoryRecord {
                        key: key.clone(),
                        provider: input.provider.trim().to_ascii_lowercase(),
                        tournament_id: None,
                        tournament_slug: slug.to_string(),
                        tournament_name: if input.tournament_name.trim().is_empty() {
                            slug.to_string()
                        } else {
                            input.tournament_name.trim().to_string()
                        },
                        tournament_url: input.tournament_url.clone(),
                        event_id: input.event_id.clone(),
                        event_name: input.event_name.clone(),
                        game_name: input.game_name.clone(),
                        start_at: Some(now),
                        end_at: None,
                        completed: false,
                        num_entrants: None,
                        synced_at: now,
                        participants: Vec::new(),
                        sets: Vec::new(),
                    });

            if !input.tournament_name.trim().is_empty() {
                record.tournament_name = input.tournament_name.trim().to_string();
            }
            if record.game_name.is_none() && input.game_name.is_some() {
                record.game_name = input.game_name.clone();
            }
            record.synced_at = now;

            ensure_participant(&mut record.participants, &input.player1);
            ensure_participant(&mut record.participants, &input.player2);

            let new_set = HistorySet {
                id: set_id.to_string(),
                round_text: input.round_text.trim().to_string(),
                round: input.round,
                p1_entrant_id: input.player1.id.trim().to_string(),
                p1_gamertag: input.player1.gamertag.trim().to_string(),
                p1_team: input.player1.team.trim().to_string(),
                p1_score: input.player1.score,
                p2_entrant_id: input.player2.id.trim().to_string(),
                p2_gamertag: input.player2.gamertag.trim().to_string(),
                p2_team: input.player2.team.trim().to_string(),
                p2_score: input.player2.score,
                winner_side: input.winner_side,
                is_dq: input.is_dq,
                completed_at: input.completed_at.or(Some(now)),
            };

            if let Some(existing) = record.sets.iter_mut().find(|s| s.id == set_id) {
                *existing = new_set;
            } else {
                record.sets.push(new_set);
            }
        }

        self.persist_async().await.map_err(|e| e.to_string())
    }

    pub async fn remove_local_set(
        &self,
        provider: &str,
        tournament_slug: &str,
        event_id: Option<&str>,
        set_id: &str,
    ) -> Result<(), String> {
        let key = build_history_key(provider, tournament_slug, event_id);
        let changed = {
            let mut guard = self.data.write();
            if let Some(record) = guard.tournaments.get_mut(&key) {
                let before = record.sets.len();
                record.sets.retain(|s| s.id != set_id);
                record.sets.len() != before
            } else {
                false
            }
        };

        if changed {
            self.persist_async().await.map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub async fn record_standings_snapshot(
        &self,
        input: StandingsSnapshotInput,
    ) -> Result<(), String> {
        let slug = input.tournament_slug.trim();
        if slug.is_empty() || input.standings.is_empty() {
            return Ok(());
        }

        let now = chrono::Utc::now().timestamp();
        let key = build_history_key(&input.provider, slug, input.event_id.as_deref());

        {
            let mut guard = self.data.write();
            let record =
                guard
                    .tournaments
                    .entry(key.clone())
                    .or_insert_with(|| TournamentHistoryRecord {
                        key: key.clone(),
                        provider: input.provider.trim().to_ascii_lowercase(),
                        tournament_id: None,
                        tournament_slug: slug.to_string(),
                        tournament_name: if input.tournament_name.trim().is_empty() {
                            slug.to_string()
                        } else {
                            input.tournament_name.trim().to_string()
                        },
                        tournament_url: input.tournament_url.clone(),
                        event_id: input.event_id.clone(),
                        event_name: input.event_name.clone(),
                        game_name: input.game_name.clone(),
                        start_at: Some(now),
                        end_at: None,
                        completed: false,
                        num_entrants: Some(input.standings.len() as i64),
                        synced_at: now,
                        participants: Vec::new(),
                        sets: Vec::new(),
                    });

            record.num_entrants = Some(
                record
                    .num_entrants
                    .unwrap_or(0)
                    .max(input.standings.len() as i64),
            );
            record.synced_at = now;

            let mut matched_indices: HashSet<usize> = HashSet::new();
            for st in &input.standings {
                let (tag, team) = split_display_tag(&st.entrant_name);
                if tag.is_empty() {
                    continue;
                }
                let eid = st.entrant_id.trim();
                let core = core_tag(&tag);
                let team_lower = team.to_ascii_lowercase();

                let existing_idx = if !eid.is_empty() {
                    record
                        .participants
                        .iter()
                        .position(|p| p.entrant_id.trim() == eid)
                        .or_else(|| {
                            record.participants.iter().enumerate().find_map(|(idx, p)| {
                                if matched_indices.contains(&idx) {
                                    return None;
                                }
                                let has_real_id =
                                    !p.entrant_id.trim().is_empty() && p.participant_id.is_some();
                                (!has_real_id && core_tag(&p.gamertag) == core).then_some(idx)
                            })
                        })
                } else {
                    let find_unmatched = |require_same_team: bool| -> Option<usize> {
                        record.participants.iter().enumerate().find_map(|(idx, p)| {
                            if matched_indices.contains(&idx) {
                                return None;
                            }
                            let has_real_id =
                                !p.entrant_id.trim().is_empty() && p.participant_id.is_some();
                            if has_real_id || core_tag(&p.gamertag) != core {
                                return None;
                            }
                            if require_same_team && p.team.to_ascii_lowercase() != team_lower {
                                return None;
                            }
                            Some(idx)
                        })
                    };
                    find_unmatched(true).or_else(|| find_unmatched(false))
                };

                if let Some(idx) = existing_idx {
                    matched_indices.insert(idx);
                    let existing = &mut record.participants[idx];
                    if !eid.is_empty() && existing.participant_id.is_none() {
                        existing.entrant_id = eid.to_string();
                        existing.participant_id = Some(eid.to_string());
                    }
                    if st.placement > 0 {
                        existing.placement = Some(st.placement);
                    }
                    if existing.seed.is_none() {
                        existing.seed = st.seed;
                    }
                } else {
                    let new_idx = record.participants.len();
                    record.participants.push(HistoryParticipant {
                        entrant_id: eid.to_string(),
                        participant_id: (!eid.is_empty()).then(|| eid.to_string()),
                        startgg_user_slug: None,
                        startgg_player_id: None,
                        challonge_username: None,
                        gamertag: tag,
                        team,
                        seed: st.seed,
                        placement: (st.placement > 0).then_some(st.placement),
                    });
                    matched_indices.insert(new_idx);
                }
            }
        }

        self.persist_async().await.map_err(|e| e.to_string())
    }

    pub async fn clear_cache(&self) -> Result<(), String> {
        {
            let mut guard = self.data.write();
            guard.tournaments.clear();
            guard.last_synced_at = None;
            guard.last_sync_by_provider.clear();
        }

        self.persist_async().await.map_err(|e| e.to_string())
    }
}

struct SyncFlagGuard(Arc<AtomicBool>);
impl Drop for SyncFlagGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

struct H2HAccumulator {
    opponent_key: String,
    opponent_gamertag: String,
    opponent_team: String,
    opponent_player_id: Option<String>,
    wins: u32,
    losses: u32,
    last_played_at: Option<i64>,
}

struct LocalPlayersIndex {
    by_startgg: HashMap<String, String>,
    by_challonge: HashMap<String, String>,
    by_core_tag: HashMap<String, Vec<String>>,
    has_startgg_id: HashSet<String>,
    has_challonge_id: HashSet<String>,
}

impl LocalPlayersIndex {
    fn resolve(
        &self,
        participant: Option<&HistoryParticipant>,
        gamertag: &str,
        provider: &str,
    ) -> Option<String> {
        let mut conflict_startgg = false;
        let mut conflict_challonge = false;
        if let Some(p) = participant {
            if provider == "startgg" {
                for key in participant_startgg_keys(p) {
                    if let Some(id) = self.by_startgg.get(&key) {
                        return Some(id.clone());
                    }
                }
                conflict_startgg = has_startgg_account_id(p);
            } else if provider == "challonge" {
                for key in participant_challonge_keys(p) {
                    if let Some(id) = self.by_challonge.get(&key) {
                        return Some(id.clone());
                    }
                }
                conflict_challonge = has_challonge_account_id(p);
            }
        }
        let ct = core_tag(gamertag);
        if !ct.is_empty() {
            if let Some(ids) = self.by_core_tag.get(&ct) {
                let mut eligible = ids.iter().filter(|id| {
                    !(conflict_startgg && self.has_startgg_id.contains(*id))
                        && !(conflict_challonge && self.has_challonge_id.contains(*id))
                });
                if let Some(first) = eligible.next() {
                    if eligible.next().is_none() {
                        return Some(first.clone());
                    }
                }
            }
        }
        None
    }
}

struct NormalizedPlayerQuery {
    startgg_keys: HashSet<String>,
    challonge_keys: HashSet<String>,
    core_tag: String,
}

impl NormalizedPlayerQuery {
    fn from_query(q: &PlayerProfileQuery) -> Self {
        let mut startgg_keys = HashSet::new();
        for k in expand_startgg_key(&q.startgg_id) {
            startgg_keys.insert(k);
        }

        let mut challonge_keys = HashSet::new();
        let ch = normalize_challonge_key(&q.challonge_id);
        if !ch.is_empty() {
            challonge_keys.insert(ch);
        }

        Self {
            startgg_keys,
            challonge_keys,
            core_tag: core_tag(&q.gamertag),
        }
    }

    fn matches_participant(&self, p: &HistoryParticipant, provider: &str) -> bool {
        if provider == "startgg" && !self.startgg_keys.is_empty() {
            for k in participant_startgg_keys(p) {
                if self.startgg_keys.contains(&k) {
                    return true;
                }
            }
            if has_startgg_account_id(p) {
                return false;
            }
        }
        if provider == "challonge" && !self.challonge_keys.is_empty() {
            for k in participant_challonge_keys(p) {
                if self.challonge_keys.contains(&k) {
                    return true;
                }
            }
            if has_challonge_account_id(p) {
                return false;
            }
        }
        self.matches_gamertag(&p.gamertag)
    }

    fn matches_gamertag(&self, gamertag: &str) -> bool {
        !self.core_tag.is_empty() && core_tag(gamertag) == self.core_tag
    }
}

fn core_tag(raw: &str) -> String {
    let trimmed = raw.trim().to_lowercase();
    if let Some(idx) = trimmed.rfind('|') {
        trimmed[idx + 1..].trim().to_string()
    } else {
        trimmed
    }
}

fn split_display_tag(raw: &str) -> (String, String) {
    let trimmed = raw.trim();
    if let Some(idx) = trimmed.rfind('|') {
        let left = trimmed[..idx].trim();
        let right = trimmed[idx + 1..].trim();
        if !left.is_empty() && !right.is_empty() {
            return (right.to_string(), left.to_string());
        }
    }
    (trimmed.to_string(), String::new())
}

fn expand_startgg_key(raw: &str) -> Vec<String> {
    let cleaned = raw.trim().trim_start_matches('/').to_ascii_lowercase();
    if cleaned.is_empty() {
        return Vec::new();
    }
    let mut keys = vec![cleaned.clone()];
    if let Some(stripped) = cleaned.strip_prefix("user/") {
        if !stripped.is_empty() {
            keys.push(stripped.to_string());
        }
    } else if !cleaned.chars().all(|c| c.is_ascii_digit()) {
        keys.push(format!("user/{}", cleaned));
    }
    keys
}

fn normalize_challonge_key(raw: &str) -> String {
    raw.trim()
        .trim_start_matches('@')
        .trim_start_matches('/')
        .to_ascii_lowercase()
}

fn has_startgg_account_id(p: &HistoryParticipant) -> bool {
    p.startgg_user_slug
        .as_deref()
        .is_some_and(|s| !expand_startgg_key(s).is_empty())
        || p.startgg_player_id
            .as_deref()
            .is_some_and(|s| !expand_startgg_key(s).is_empty())
}

fn has_challonge_account_id(p: &HistoryParticipant) -> bool {
    p.challonge_username
        .as_deref()
        .is_some_and(|s| !normalize_challonge_key(s).is_empty())
}

fn participant_startgg_keys(p: &HistoryParticipant) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(ref slug) = p.startgg_user_slug {
        out.extend(expand_startgg_key(slug));
    }
    if let Some(ref pid) = p.startgg_player_id {
        out.extend(expand_startgg_key(pid));
    }
    if let Some(ref part_id) = p.participant_id {
        out.extend(expand_startgg_key(part_id));
    }
    out
}

fn participant_challonge_keys(p: &HistoryParticipant) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(ref uname) = p.challonge_username {
        let n = normalize_challonge_key(uname);
        if !n.is_empty() {
            out.push(n);
        }
    }
    if let Some(ref part_id) = p.participant_id {
        let n = normalize_challonge_key(part_id);
        if !n.is_empty() {
            out.push(n);
        }
    }
    let e = normalize_challonge_key(&p.entrant_id);
    if !e.is_empty() {
        out.push(e);
    }
    out
}

fn build_opponent_key(
    local_id: Option<&str>,
    participant: Option<&HistoryParticipant>,
    gamertag: &str,
) -> String {
    if let Some(lid) = local_id {
        return format!("local:{}", lid);
    }
    if let Some(p) = participant {
        if let Some(ref slug) = p.startgg_user_slug {
            return format!("sgg:{}", slug.trim().to_ascii_lowercase());
        }
        if let Some(ref pid) = p.startgg_player_id {
            return format!("sggp:{}", pid.trim().to_ascii_lowercase());
        }
        if let Some(ref ch) = p.challonge_username {
            return format!("ch:{}", ch.trim().to_ascii_lowercase());
        }
    }
    let ct = core_tag(gamertag);
    if !ct.is_empty() {
        format!("tag:{}", ct)
    } else {
        "tag:unknown".to_string()
    }
}

fn build_local_players_index(replicants: &ReplicantStore) -> LocalPlayersIndex {
    let mut index = LocalPlayersIndex {
        by_startgg: HashMap::new(),
        by_challonge: HashMap::new(),
        by_core_tag: HashMap::new(),
        has_startgg_id: HashSet::new(),
        has_challonge_id: HashSet::new(),
    };

    let Some(players_obj) = replicants
        .get("players")
        .and_then(|v| v.as_object().cloned())
    else {
        return index;
    };

    for (id, val) in players_obj {
        let Some(obj) = val.as_object() else {
            continue;
        };
        if let Some(sgg) = obj.get("startggId").and_then(|v| v.as_str()) {
            let keys = expand_startgg_key(sgg);
            if !keys.is_empty() {
                index.has_startgg_id.insert(id.clone());
            }
            for k in keys {
                index.by_startgg.entry(k).or_insert_with(|| id.clone());
            }
        }
        if let Some(ch) = obj.get("challongeId").and_then(|v| v.as_str()) {
            let k = normalize_challonge_key(ch);
            if !k.is_empty() {
                index.has_challonge_id.insert(id.clone());
                index.by_challonge.entry(k).or_insert_with(|| id.clone());
            }
        }
        if let Some(gt) = obj.get("gamertag").and_then(|v| v.as_str()) {
            let ct = core_tag(gt);
            if !ct.is_empty() {
                index.by_core_tag.entry(ct).or_default().push(id.clone());
            }
        }
    }

    index
}

fn compute_current_streak(
    sorted_sets: &[(i64, usize, PlayerSetHistoryItem)],
) -> Option<PlayerStreak> {
    let last = sorted_sets.last()?;
    let target_win = last.2.won;
    let mut count = 0u32;
    for (_, _, set) in sorted_sets.iter().rev() {
        if set.won == target_win {
            count += 1;
        } else {
            break;
        }
    }
    Some(PlayerStreak {
        kind: if target_win { "W" } else { "L" }.to_string(),
        count,
    })
}

fn ensure_participant(
    participants: &mut Vec<HistoryParticipant>,
    player: &crate::player_history::LocalSetPlayerInput,
) {
    let eid = player.id.trim();
    let tag = player.gamertag.trim();
    if eid.is_empty() && tag.is_empty() {
        return;
    }
    let already_exists = if !eid.is_empty() {
        participants.iter().any(|p| p.entrant_id.trim() == eid)
    } else {
        participants
            .iter()
            .any(|p| !tag.is_empty() && core_tag(&p.gamertag) == core_tag(tag))
    };
    if already_exists {
        return;
    }
    participants.push(HistoryParticipant {
        entrant_id: if !eid.is_empty() {
            eid.to_string()
        } else {
            core_tag(tag)
        },
        participant_id: (!eid.is_empty()).then(|| eid.to_string()),
        startgg_user_slug: None,
        startgg_player_id: None,
        challonge_username: None,
        gamertag: tag.to_string(),
        team: player.team.trim().to_string(),
        seed: None,
        placement: None,
    });
}

fn load_store_file(path: &Path) -> (PlayerHistoryStoreFile, bool) {
    if !path.is_file() {
        return (PlayerHistoryStoreFile::empty(), false);
    }

    match read_to_string_with_retry(path, 3, Duration::from_millis(50)) {
        Ok(raw) => match serde_json::from_str::<PlayerHistoryStoreFile>(&raw) {
            Ok(mut loaded) => {
                if loaded.version == 0 {
                    loaded.version = PLAYER_HISTORY_SCHEMA_VERSION;
                }
                (loaded, false)
            }
            Err(parse_err) => match backup_corrupt_file(path) {
                Ok(backup_path) => {
                    warn!(
                        "Corrupted player history file {:?} ({}); backed up to {:?} and starting empty",
                        path, parse_err, backup_path
                    );
                    (PlayerHistoryStoreFile::empty(), false)
                }
                Err(backup_err) => {
                    error!(
                        "Corrupted player history file {:?} ({}) and failed to back up ({:#}); keeping file untouched",
                        path, parse_err, backup_err
                    );
                    (PlayerHistoryStoreFile::empty(), true)
                }
            },
        },
        Err(io_err) if io_err.kind() == std::io::ErrorKind::InvalidData => {
            match backup_corrupt_file(path) {
                Ok(backup_path) => {
                    warn!(
                        "Unreadable (non-UTF8) player history file {:?} ({}); backed up to {:?} and starting empty",
                        path, io_err, backup_path
                    );
                    (PlayerHistoryStoreFile::empty(), false)
                }
                Err(backup_err) => {
                    error!(
                        "Unreadable player history file {:?} ({}) and failed to back up ({:#}); keeping file untouched",
                        path, io_err, backup_err
                    );
                    (PlayerHistoryStoreFile::empty(), true)
                }
            }
        }
        Err(io_err) => {
            error!(
                "Failed to read player history file {:?} ({}); refusing to overwrite on save",
                path, io_err
            );
            (PlayerHistoryStoreFile::empty(), true)
        }
    }
}

fn write_store_file_sync(file_path: &Path, data: &PlayerHistoryStoreFile) -> Result<()> {
    let serialized = serde_json::to_string_pretty(data)?;
    write_atomic(file_path, serialized.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::routing::{get, post};
    use axum::{Json, Router};
    use serde_json::{json, Value};
    use std::fs;
    use std::sync::atomic::AtomicUsize;
    use std::time::{SystemTime, UNIX_EPOCH};
    use tokio::net::TcpListener;

    use crate::challonge::api::ChallongeApiClient;
    use crate::config::BundleConfig;
    use crate::player_history::LocalSetPlayerInput;
    use crate::startgg::api::StartggApiClient;
    use crate::util::oauth_server::OAuthServer;
    use crate::util::token_store::TokenStore;

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "scoreko-player-history-test-{}-{}-{}",
            label,
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn make_service(
        dir: &Path,
        startgg_client: Option<StartggApiClient>,
        challonge_client: Option<ChallongeApiClient>,
    ) -> (PlayerHistoryService, Arc<ReplicantStore>, Arc<TokenStore>) {
        let cfg = Arc::new(BundleConfig::default());
        let replicants = Arc::new(ReplicantStore::new(dir.join("replicants"), &cfg).unwrap());
        let token_store = Arc::new(TokenStore::new(
            replicants.clone(),
            dir.join("encryption-key.txt"),
        ));
        let mut sgg = StartggService::new(
            replicants.clone(),
            cfg.clone(),
            token_store.clone(),
            Arc::new(OAuthServer::default_startgg(9090)),
        );
        if let Some(c) = startgg_client {
            sgg = sgg.with_api_client(c);
        }
        let mut ch = ChallongeService::new(
            replicants.clone(),
            cfg,
            token_store.clone(),
            Arc::new(OAuthServer::default_challonge(9090)),
        );
        if let Some(c) = challonge_client {
            ch = ch.with_api_client(c);
        }

        let svc = PlayerHistoryService::new(
            dir.join("player-history.json"),
            replicants.clone(),
            Arc::new(sgg),
            Arc::new(ch),
        );
        (svc, replicants, token_store)
    }

    #[tokio::test]
    async fn computes_stats_h2h_streak_and_persists_atomically() {
        let dir = temp_dir("stats");
        let (svc, replicants, _) = make_service(&dir, None, None);

        replicants
            .set(
                "players",
                json!({
                    "p-daigo": {
                        "gamertag": "Daigo",
                        "name": "Daigo Umehara",
                        "country": "JP",
                        "team": "Beast",
                        "twitter": "",
                        "twitch": "",
                        "avatarUrl": "",
                        "startggId": "user/daigo123",
                        "challongeId": ""
                    },
                    "p-tokido": {
                        "gamertag": "Tokido",
                        "name": "",
                        "country": "JP",
                        "team": "REJECT",
                        "twitter": "",
                        "twitch": "",
                        "avatarUrl": "",
                        "startggId": "user/tokido99",
                        "challongeId": ""
                    }
                }),
            )
            .unwrap();

        svc.record_local_set(LocalSetRecordInput {
            provider: "startgg".to_string(),
            tournament_slug: "tournament/weekly-1".to_string(),
            tournament_name: "Weekly #1".to_string(),
            tournament_url: Some("https://www.start.gg/tournament/weekly-1".to_string()),
            event_id: Some("ev1".to_string()),
            event_name: Some("SF6 Singles".to_string()),
            game_name: Some("Street Fighter 6".to_string()),
            set_id: "s1".to_string(),
            round_text: "Winners Final".to_string(),
            round: 4,
            player1: LocalSetPlayerInput {
                id: "e1".to_string(),
                gamertag: "Daigo".to_string(),
                team: "Beast".to_string(),
                score: Some(3),
            },
            player2: LocalSetPlayerInput {
                id: "e2".to_string(),
                gamertag: "Tokido".to_string(),
                team: "REJECT".to_string(),
                score: Some(1),
            },
            winner_side: 1,
            is_dq: false,
            completed_at: Some(1_700_000_100),
        })
        .await
        .unwrap();

        svc.record_standings_snapshot(StandingsSnapshotInput {
            provider: "startgg".to_string(),
            tournament_slug: "tournament/weekly-1".to_string(),
            tournament_name: "Weekly #1".to_string(),
            tournament_url: None,
            event_id: Some("ev1".to_string()),
            event_name: Some("SF6 Singles".to_string()),
            game_name: Some("Street Fighter 6".to_string()),
            standings: vec![
                crate::player_history::StandingSnapshotEntry {
                    entrant_id: "e1".to_string(),
                    entrant_name: "Beast | Daigo".to_string(),
                    placement: 1,
                    seed: Some(1),
                },
                crate::player_history::StandingSnapshotEntry {
                    entrant_id: "e2".to_string(),
                    entrant_name: "REJECT | Tokido".to_string(),
                    placement: 2,
                    seed: Some(2),
                },
            ],
        })
        .await
        .unwrap();

        let (reloaded, _, _) = make_service(&dir, None, None);
        let profile = reloaded.get_player_profile(&PlayerProfileQuery {
            player_id: "p-daigo".to_string(),
            gamertag: "Daigo".to_string(),
            startgg_id: "user/daigo123".to_string(),
            challonge_id: String::new(),
        });

        assert_eq!(profile.summary.tournaments_count, 1);
        assert_eq!(profile.summary.sets_won, 1);
        assert_eq!(profile.summary.sets_lost, 0);
        assert_eq!(profile.summary.win_rate, Some(100.0));
        assert_eq!(profile.summary.games_won, 3);
        assert_eq!(profile.summary.games_lost, 1);
        assert_eq!(profile.summary.best_placement, Some(1));
        assert_eq!(profile.summary.first_places, 1);
        assert_eq!(profile.summary.podiums, 1);
        assert_eq!(
            profile.summary.current_streak,
            Some(PlayerStreak {
                kind: "W".to_string(),
                count: 1
            })
        );
        assert_eq!(profile.rivals.len(), 1);
        assert_eq!(profile.rivals[0].opponent_gamertag, "Tokido");
        assert_eq!(
            profile.rivals[0].opponent_player_id.as_deref(),
            Some("p-tokido")
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn syncs_startgg_and_challonge_incrementally() {
        let dir = temp_dir("sync");
        let sgg_sets_hits = Arc::new(AtomicUsize::new(0));
        let ch_matches_hits = Arc::new(AtomicUsize::new(0));

        let sgg_hits_clone = sgg_sets_hits.clone();
        let ch_hits_clone = ch_matches_hits.clone();

        let mock_app = Router::new()
            .route(
                "/gql",
                post(move |Json(body): Json<Value>| {
                    let sgg_hits = sgg_hits_clone.clone();
                    async move {
                        let q = body.get("query").and_then(Value::as_str).unwrap_or("");
                        if q.contains("AdminTournamentsHistory") {
                            return Json(json!({
                                "data": {
                                    "currentUser": {
                                        "tournaments": {
                                            "pageInfo": { "totalPages": 1 },
                                            "nodes": [{
                                                "id": 10,
                                                "name": "Local Major",
                                                "slug": "tournament/local-major",
                                                "url": "/tournament/local-major",
                                                "startAt": 1700000000,
                                                "endAt": 1700010000,
                                                "state": 3,
                                                "numAttendees": 16,
                                                "events": [{
                                                    "id": 100,
                                                    "name": "SF6 Singles",
                                                    "numEntrants": 16,
                                                    "state": "COMPLETED",
                                                    "videogame": { "name": "Street Fighter 6" }
                                                }]
                                            }]
                                        }
                                    }
                                }
                            }));
                        }
                        if q.contains("HistoryEventStandings") {
                            return Json(json!({
                                "data": {
                                    "event": {
                                        "standings": {
                                            "pageInfo": { "totalPages": 1 },
                                            "nodes": [
                                                {
                                                    "placement": 1,
                                                    "entrant": {
                                                        "id": 1001,
                                                        "name": "FLY | Punk",
                                                        "initialSeedNum": 1,
                                                        "participants": [{
                                                            "id": 5001,
                                                            "gamerTag": "Punk",
                                                            "prefix": "FLY",
                                                            "player": { "id": 9001 },
                                                            "user": { "id": 8001, "slug": "user/punkgg" }
                                                        }]
                                                    }
                                                },
                                                {
                                                    "placement": 2,
                                                    "entrant": {
                                                        "id": 1002,
                                                        "name": "MenaRD",
                                                        "initialSeedNum": 2,
                                                        "participants": [{
                                                            "id": 5002,
                                                            "gamerTag": "MenaRD",
                                                            "prefix": "",
                                                            "player": { "id": 9002 },
                                                            "user": { "id": 8002, "slug": "user/menard" }
                                                        }]
                                                    }
                                                }
                                            ]
                                        }
                                    }
                                }
                            }));
                        }
                        sgg_hits.fetch_add(1, Ordering::SeqCst);
                        Json(json!({
                            "data": {
                                "event": {
                                    "sets": {
                                        "pageInfo": { "totalPages": 1 },
                                        "nodes": [{
                                            "id": 777,
                                            "fullRoundText": "Grand Final",
                                            "round": 5,
                                            "winnerId": 1001,
                                            "completedAt": 1700009000,
                                            "slots": [
                                                {
                                                    "entrant": { "id": 1001, "name": "FLY | Punk", "participants": [{ "id": 5001, "gamerTag": "Punk", "prefix": "FLY" }] },
                                                    "standing": { "stats": { "score": { "value": 3 } } }
                                                },
                                                {
                                                    "entrant": { "id": 1002, "name": "MenaRD", "participants": [{ "id": 5002, "gamerTag": "MenaRD", "prefix": "" }] },
                                                    "standing": { "stats": { "score": { "value": 2 } } }
                                                }
                                            ]
                                        }]
                                    }
                                }
                            }
                        }))
                    }
                }),
            )
            .route(
                "/v1/tournaments.json",
                get(|| async {
                    Json(json!([{
                        "tournament": {
                            "id": 50,
                            "name": "Friday Bracket",
                            "url": "friday_bracket",
                            "state": "complete",
                            "game_name": "Street Fighter 6",
                            "participants_count": 8,
                            "started_at": "2025-11-01T18:00:00Z",
                            "completed_at": "2025-11-01T21:00:00Z"
                        }
                    }]))
                }),
            )
            .route(
                "/v1/tournaments/friday_bracket/participants.json",
                get(|| async {
                    Json(json!([
                        { "participant": { "id": 301, "display_name": "FLY | Punk", "seed": 1, "final_rank": 1, "challonge_username": "punk_ch" } },
                        { "participant": { "id": 302, "display_name": "NuckleDu", "seed": 2, "final_rank": 2 } }
                    ]))
                }),
            )
            .route(
                "/v1/tournaments/friday_bracket/matches.json",
                get(move || {
                    let hits = ch_hits_clone.clone();
                    async move {
                        hits.fetch_add(1, Ordering::SeqCst);
                        Json(json!([{
                            "match": {
                                "id": 888,
                                "round": 3,
                                "state": "complete",
                                "player1_id": 301,
                                "player2_id": 302,
                                "winner_id": 301,
                                "scores_csv": "3-0",
                                "completed_at": "2025-11-01T20:45:00Z"
                            }
                        }]))
                    }
                }),
            );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, mock_app).await;
        });

        let sgg_client = StartggApiClient::new().with_endpoint(format!("http://{}/gql", addr));
        let ch_client = ChallongeApiClient::new().with_endpoints(
            format!("http://{}/v2.1", addr),
            format!("http://{}/v1", addr),
        );
        let (svc, _, token_store) = make_service(&dir, Some(sgg_client), Some(ch_client));
        token_store.set_token("startgg", "sgg_test_token").unwrap();
        token_store.set_token("challonge", "ch_api_key").unwrap();

        let first = svc.sync_tournaments("all", false, Some(10)).await.unwrap();
        assert_eq!(first.tournaments_scanned, 2);
        assert_eq!(first.events_added, 2);
        assert_eq!(first.events_updated, 0);
        assert_eq!(first.sets_indexed, 2);
        assert_eq!(sgg_sets_hits.load(Ordering::SeqCst), 1);
        assert_eq!(ch_matches_hits.load(Ordering::SeqCst), 1);

        let second = svc.sync_tournaments("all", false, Some(10)).await.unwrap();
        assert_eq!(second.events_skipped, 2);
        assert_eq!(sgg_sets_hits.load(Ordering::SeqCst), 1);
        assert_eq!(ch_matches_hits.load(Ordering::SeqCst), 1);

        let profile = svc.get_player_profile(&PlayerProfileQuery {
            player_id: "local-punk".to_string(),
            gamertag: "Punk".to_string(),
            startgg_id: "user/punkgg".to_string(),
            challonge_id: "punk_ch".to_string(),
        });
        assert_eq!(profile.summary.tournaments_count, 2);
        assert_eq!(profile.summary.sets_won, 2);
        assert_eq!(profile.summary.first_places, 2);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn backs_up_corrupt_player_history_file_on_startup() {
        let dir = temp_dir("corrupt_history");
        let history_path = dir.join("player-history.json");
        let broken_json = r#"{"version":1,"tournaments":{"bad""#;
        fs::write(&history_path, broken_json).unwrap();

        let (svc, _, _) = make_service(&dir, None, None);
        let summary = svc.get_summary();
        assert_eq!(summary.synced_tournaments_count, 0);
        assert_eq!(summary.total_sets_count, 0);

        let backup_path = dir.join("player-history.json.corrupt");
        assert!(backup_path.is_file());
        assert_eq!(fs::read_to_string(&backup_path).unwrap(), broken_json);
        assert!(!history_path.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn does_not_mix_players_with_same_gamertag_and_different_account_ids() {
        let dir = temp_dir("account_id_isolation");
        let (svc, replicants, _) = make_service(&dir, None, None);

        replicants
            .set(
                "players",
                json!({
                    "local-alex-1": {
                        "gamertag": "Alex",
                        "name": "",
                        "country": "US",
                        "team": "TeamA",
                        "twitter": "",
                        "twitch": "",
                        "avatarUrl": "",
                        "startggId": "user/alex_one",
                        "challongeId": "alex_ch_1"
                    },
                    "local-daigo": {
                        "gamertag": "Daigo",
                        "name": "",
                        "country": "JP",
                        "team": "Beast",
                        "twitter": "",
                        "twitch": "",
                        "avatarUrl": "",
                        "startggId": "user/daigo",
                        "challongeId": "daigo_ch"
                    }
                }),
            )
            .unwrap();

        {
            let mut guard = svc.data.write();
            guard.tournaments.insert(
                "startgg:tournament/sgg-1:event:ev1".to_string(),
                TournamentHistoryRecord {
                    key: "startgg:tournament/sgg-1:event:ev1".to_string(),
                    provider: "startgg".to_string(),
                    tournament_id: Some("1".to_string()),
                    tournament_slug: "tournament/sgg-1".to_string(),
                    tournament_name: "SGG Event".to_string(),
                    tournament_url: None,
                    event_id: Some("ev1".to_string()),
                    event_name: Some("SF6".to_string()),
                    game_name: Some("SF6".to_string()),
                    start_at: Some(1_700_000_000),
                    end_at: Some(1_700_003_600),
                    completed: true,
                    num_entrants: Some(8),
                    synced_at: 1_700_003_600,
                    participants: vec![
                        HistoryParticipant {
                            entrant_id: "e-alex-2".to_string(),
                            participant_id: Some("p-alex-2".to_string()),
                            startgg_user_slug: Some("user/alex_two".to_string()),
                            startgg_player_id: Some("2002".to_string()),
                            challonge_username: None,
                            gamertag: "Alex".to_string(),
                            team: "TeamB".to_string(),
                            seed: Some(2),
                            placement: Some(1),
                        },
                        HistoryParticipant {
                            entrant_id: "e-daigo".to_string(),
                            participant_id: Some("p-daigo".to_string()),
                            startgg_user_slug: Some("user/daigo".to_string()),
                            startgg_player_id: Some("1001".to_string()),
                            challonge_username: None,
                            gamertag: "Daigo".to_string(),
                            team: "Beast".to_string(),
                            seed: Some(1),
                            placement: Some(2),
                        },
                    ],
                    sets: vec![HistorySet {
                        id: "sgg-set-1".to_string(),
                        round_text: "Grand Final".to_string(),
                        round: 5,
                        p1_entrant_id: "e-alex-2".to_string(),
                        p1_gamertag: "Alex".to_string(),
                        p1_team: "TeamB".to_string(),
                        p1_score: Some(3),
                        p2_entrant_id: "e-daigo".to_string(),
                        p2_gamertag: "Daigo".to_string(),
                        p2_team: "Beast".to_string(),
                        p2_score: Some(1),
                        winner_side: 1,
                        is_dq: false,
                        completed_at: Some(1_700_003_000),
                    }],
                },
            );

            guard.tournaments.insert(
                "challonge:ch-weekly".to_string(),
                TournamentHistoryRecord {
                    key: "challonge:ch-weekly".to_string(),
                    provider: "challonge".to_string(),
                    tournament_id: Some("2".to_string()),
                    tournament_slug: "ch-weekly".to_string(),
                    tournament_name: "Challonge Weekly".to_string(),
                    tournament_url: None,
                    event_id: None,
                    event_name: None,
                    game_name: Some("SF6".to_string()),
                    start_at: Some(1_700_010_000),
                    end_at: Some(1_700_013_600),
                    completed: true,
                    num_entrants: Some(8),
                    synced_at: 1_700_013_600,
                    participants: vec![
                        HistoryParticipant {
                            entrant_id: "301".to_string(),
                            participant_id: Some("301".to_string()),
                            startgg_user_slug: None,
                            startgg_player_id: None,
                            challonge_username: Some("alex_ch_2".to_string()),
                            gamertag: "Alex".to_string(),
                            team: String::new(),
                            seed: Some(1),
                            placement: Some(1),
                        },
                        HistoryParticipant {
                            entrant_id: "302".to_string(),
                            participant_id: Some("302".to_string()),
                            startgg_user_slug: None,
                            startgg_player_id: None,
                            challonge_username: Some("daigo_ch".to_string()),
                            gamertag: "Daigo".to_string(),
                            team: String::new(),
                            seed: Some(2),
                            placement: Some(2),
                        },
                    ],
                    sets: vec![HistorySet {
                        id: "ch-set-1".to_string(),
                        round_text: "Final".to_string(),
                        round: 3,
                        p1_entrant_id: "301".to_string(),
                        p1_gamertag: "Alex".to_string(),
                        p1_team: String::new(),
                        p1_score: Some(2),
                        p2_entrant_id: "302".to_string(),
                        p2_gamertag: "Daigo".to_string(),
                        p2_team: String::new(),
                        p2_score: Some(0),
                        winner_side: 1,
                        is_dq: false,
                        completed_at: Some(1_700_013_000),
                    }],
                },
            );
        }

        let alex1_profile = svc.get_player_profile(&PlayerProfileQuery {
            player_id: "local-alex-1".to_string(),
            gamertag: "Alex".to_string(),
            startgg_id: "user/alex_one".to_string(),
            challonge_id: "alex_ch_1".to_string(),
        });
        assert_eq!(alex1_profile.summary.tournaments_count, 0);
        assert_eq!(alex1_profile.summary.sets_played, 0);
        assert!(alex1_profile.recent_sets.is_empty());

        let alex2_profile = svc.get_player_profile(&PlayerProfileQuery {
            player_id: String::new(),
            gamertag: "Alex".to_string(),
            startgg_id: "user/alex_two".to_string(),
            challonge_id: "alex_ch_2".to_string(),
        });
        assert_eq!(alex2_profile.summary.tournaments_count, 2);
        assert_eq!(alex2_profile.summary.sets_won, 2);
        assert_eq!(alex2_profile.summary.first_places, 2);

        // Daigo's rival list must not link alex_two or alex_ch_2 to local-alex-1
        let daigo_profile = svc.get_player_profile(&PlayerProfileQuery {
            player_id: "local-daigo".to_string(),
            gamertag: "Daigo".to_string(),
            startgg_id: "user/daigo".to_string(),
            challonge_id: "daigo_ch".to_string(),
        });
        assert_eq!(daigo_profile.summary.sets_lost, 2);
        assert!(daigo_profile
            .rivals
            .iter()
            .all(|r| r.opponent_player_id.is_none()));

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn standings_snapshot_does_not_collide_on_empty_entrant_ids_or_shared_core_tags() {
        let dir = temp_dir("standings_collisions");
        let (svc, _, _) = make_service(&dir, None, None);

        let snapshot = StandingsSnapshotInput {
            provider: "startgg".to_string(),
            tournament_slug: "tournament/weekly-standings".to_string(),
            tournament_name: "Weekly Standings".to_string(),
            tournament_url: None,
            event_id: Some("ev1".to_string()),
            event_name: Some("SF6".to_string()),
            game_name: Some("SF6".to_string()),
            standings: vec![
                crate::player_history::StandingSnapshotEntry {
                    entrant_id: "101".to_string(),
                    entrant_name: "TeamA | Alex".to_string(),
                    placement: 1,
                    seed: Some(1),
                },
                crate::player_history::StandingSnapshotEntry {
                    entrant_id: "102".to_string(),
                    entrant_name: "TeamB | Alex".to_string(),
                    placement: 5,
                    seed: Some(4),
                },
                crate::player_history::StandingSnapshotEntry {
                    entrant_id: String::new(),
                    entrant_name: "Alice".to_string(),
                    placement: 2,
                    seed: Some(2),
                },
                crate::player_history::StandingSnapshotEntry {
                    entrant_id: String::new(),
                    entrant_name: "Bob".to_string(),
                    placement: 3,
                    seed: Some(3),
                },
                crate::player_history::StandingSnapshotEntry {
                    entrant_id: String::new(),
                    entrant_name: "TeamC | Alex".to_string(),
                    placement: 7,
                    seed: Some(7),
                },
                crate::player_history::StandingSnapshotEntry {
                    entrant_id: String::new(),
                    entrant_name: "TeamD | Alex".to_string(),
                    placement: 9,
                    seed: Some(9),
                },
            ],
        };

        svc.record_standings_snapshot(snapshot.clone())
            .await
            .unwrap();
        // Refreshing the same snapshot must update in place without duplicating or dropping anyone
        svc.record_standings_snapshot(snapshot).await.unwrap();

        let guard = svc.data.read();
        let rec = guard
            .tournaments
            .get("startgg:tournament/weekly-standings:event:ev1")
            .unwrap();
        assert_eq!(rec.participants.len(), 6);

        let p101 = rec
            .participants
            .iter()
            .find(|p| p.entrant_id == "101")
            .unwrap();
        assert_eq!(p101.placement, Some(1));
        assert_eq!(p101.team, "TeamA");

        let p102 = rec
            .participants
            .iter()
            .find(|p| p.entrant_id == "102")
            .unwrap();
        assert_eq!(p102.placement, Some(5));
        assert_eq!(p102.team, "TeamB");

        let alice = rec
            .participants
            .iter()
            .find(|p| p.gamertag == "Alice")
            .unwrap();
        assert_eq!(alice.placement, Some(2));
        assert_eq!(alice.participant_id, None);

        let bob = rec
            .participants
            .iter()
            .find(|p| p.gamertag == "Bob")
            .unwrap();
        assert_eq!(bob.placement, Some(3));
        assert_eq!(bob.participant_id, None);

        let team_c = rec.participants.iter().find(|p| p.team == "TeamC").unwrap();
        assert_eq!(team_c.placement, Some(7));

        let team_d = rec.participants.iter().find(|p| p.team == "TeamD").unwrap();
        assert_eq!(team_d.placement, Some(9));

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn sync_tournaments_surfaces_disk_save_errors() {
        let dir = temp_dir("sync_save_err");
        // Make player-history.json a directory so atomic file replacement fails
        let history_path = dir.join("player-history.json");
        fs::create_dir_all(&history_path).unwrap();

        let mock_app =
            Router::new().route("/v1/tournaments.json", get(|| async { Json(json!([])) }));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, mock_app).await;
        });

        let ch_client = ChallongeApiClient::new().with_endpoints(
            format!("http://{}/v2.1", addr),
            format!("http://{}/v1", addr),
        );
        let (svc, _, token_store) = make_service(&dir, None, Some(ch_client));
        token_store.set_token("challonge", "ch_api_key").unwrap();

        let err = svc
            .sync_tournaments("challonge", true, Some(5))
            .await
            .unwrap_err();
        assert!(
            err.contains("Failed to save player history"),
            "unexpected error: {}",
            err
        );
        assert!(!svc.get_summary().is_syncing);

        let _ = fs::remove_dir_all(&dir);
    }
}
