export type * as Schemas from './schemas.d.ts';

export interface RecentTournament {
  id: string | number;
  name: string;
  slug: string;
  startAt: number | null;
  endAt: number | null;
}

export interface ImportedPlayer {
  id: string;
  gamertag: string;
  name: string;
  team: string;
  country: string;
  twitter: string;
  twitch?: string;
  avatarUrl?: string;
  startggId?: string;
  challongeId?: string;
  seed?: number;
  finalRank?: number | null;
  checkedIn?: boolean;
  checkedInAt?: string | null;
  misc?: string;
  active?: boolean;
}

export type TournamentStateAction =
  'start' | 'finalize' | 'reset' | 'process_check_in' | 'abort_check_in' | 'open_for_predictions';

export interface BulkParticipantInput {
  name: string;
  seed?: number;
  misc?: string;
}

export interface BracketEvent {
  id: string;
  name: string;
}

export interface BracketPhase {
  id: string;
  name: string;
}

export interface BracketPhaseGroup {
  id: string;
  name: string;
}

export interface BracketSet {
  id: string;
  fullRoundText: string;
  round: number;
  player1: BracketPlayer | null;
  player2: BracketPlayer | null;
  state: 'pending' | 'called' | 'in_progress' | 'completed';
  winnerId?: string;
  identifier?: string;
  stationName?: string;
  streamName?: string;
  completedAt?: number;
}

export interface BracketPartner {
  id: string;
  gamertag: string;
  team?: string;
}

export interface BracketPlayer {
  id: string;
  gamertag: string;
  team?: string;
  score?: number | string | null;
  partner?: BracketPartner;
}

export interface TournamentStreamOption {
  id: string;
  streamName: string;
  streamSource: string;
}

export interface StreamQueueItem {
  stream: TournamentStreamOption;
  sets: StreamQueueSet[];
}

export interface StreamQueueSet {
  id: string;
  fullRoundText: string;
  identifier: string;
  stationName?: string;
  state?: 'pending' | 'called' | 'in_progress' | 'completed';
  event: { id: string; name: string };
  player1: BracketPlayer | null;
  player2: BracketPlayer | null;
}

export interface BracketStanding {
  placement: number;
  entrantId: string;
  entrantName: string;
  isPlacementResolved?: boolean;
  wins?: number;
  losses?: number;
  seed?: number;
}

export interface TournamentStation {
  id: string;
  name: string;
  number?: number;
  matchId?: string;
  streamUrl?: string;
}

export interface CreateTournamentParams {
  name: string;
  url?: string;
  tournamentType?: 'single elimination' | 'double elimination' | 'round robin' | 'swiss';
  gameName?: string;
  description?: string;
  openSignup?: boolean;
  checkInDuration?: number;
  holdThirdPlaceMatch?: boolean;
  grandFinalsModifier?: '' | 'single match' | 'skip';
}

export interface UpdateTournamentParams {
  name?: string;
  url?: string;
  tournamentType?: 'single elimination' | 'double elimination' | 'round robin' | 'swiss';
  gameName?: string;
  description?: string;
  openSignup?: boolean;
  checkInDuration?: number;
  holdThirdPlaceMatch?: boolean;
  grandFinalsModifier?: '' | 'single match' | 'skip';
}

export interface ChallongeTournamentDetails {
  id: string;
  name: string;
  slug: string;
  state: string;
  tournamentType: string;
  gameName?: string;
  description?: string;
  fullChallongeUrl?: string;
  participantsCount?: number;
  progressMeter?: number;
  checkInDuration?: number;
  openSignup?: boolean;
  holdThirdPlaceMatch?: boolean;
  grandFinalsModifier?: string;
  startedAt?: string;
  completedAt?: string;
}

export interface StartGGTournamentDetails {
  id: string;
  name: string;
  slug: string;
  url?: string;
  numAttendees?: number;
  state?: number;
  startAt?: number;
  endAt?: number;
  streams: TournamentStreamOption[];
}

export interface PhaseSeedEntry {
  seedId: string;
  seedNum: number;
  entrantId: string;
  entrantName: string;
  gamertag: string;
  team?: string;
}

export interface UpdateSeedMappingInput {
  seedId: string;
  seedNum: number;
}

export interface PlayerHistorySummary {
  lastSyncedAt?: number | null;
  lastSyncByProvider: Record<string, number>;
  syncedTournamentsCount: number;
  syncedEventsCount: number;
  totalSetsCount: number;
  isSyncing: boolean;
}

export interface PlayerHistorySyncResult {
  tournamentsScanned: number;
  eventsAdded: number;
  eventsUpdated: number;
  eventsSkipped: number;
  setsIndexed: number;
  errors: string[];
  syncedAt: number;
}

export interface PlayerStreak {
  kind: 'W' | 'L';
  count: number;
}

export interface PlayerStatsSummary {
  tournamentsCount: number;
  eventsCount: number;
  setsPlayed: number;
  setsWon: number;
  setsLost: number;
  winRate?: number | null;
  gamesWon: number;
  gamesLost: number;
  bestPlacement?: number | null;
  avgPlacement?: number | null;
  firstPlaces: number;
  podiums: number;
  top8s: number;
  currentStreak?: PlayerStreak | null;
}

export interface PlayerTournamentHistoryItem {
  key: string;
  provider: 'startgg' | 'challonge' | string;
  tournamentSlug: string;
  tournamentName: string;
  tournamentUrl?: string | null;
  eventName?: string | null;
  gameName?: string | null;
  startAt?: number | null;
  completed: boolean;
  numEntrants?: number | null;
  placement?: number | null;
  seed?: number | null;
  setsWon: number;
  setsLost: number;
}

export interface PlayerSetHistoryItem {
  setId: string;
  provider: 'startgg' | 'challonge' | string;
  tournamentName: string;
  tournamentSlug: string;
  eventName?: string | null;
  gameName?: string | null;
  roundText: string;
  opponentGamertag: string;
  opponentTeam: string;
  opponentPlayerId?: string | null;
  playerScore?: number | null;
  opponentScore?: number | null;
  won: boolean;
  isDq: boolean;
  completedAt?: number | null;
}

export interface PlayerHeadToHeadItem {
  opponentKey: string;
  opponentGamertag: string;
  opponentTeam: string;
  opponentPlayerId?: string | null;
  setsPlayed: number;
  wins: number;
  losses: number;
  winRate: number;
  lastPlayedAt?: number | null;
}

export interface PlayerProfileResponse {
  lastSyncedAt?: number | null;
  syncedTournamentsCount: number;
  summary: PlayerStatsSummary;
  tournaments: PlayerTournamentHistoryItem[];
  recentSets: PlayerSetHistoryItem[];
  rivals: PlayerHeadToHeadItem[];
}
