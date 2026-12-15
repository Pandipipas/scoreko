import type { BracketSet } from '@/types';
import type { PlayerRow } from '../components/players/PlayerTable.vue';
import type { BracketSideValue } from './bracket-round';
import type { PrioritizedQuickMatch } from './quick-matches';

export const TOUR_DEMO_SCOREBOARD = {
  game: 'Tekken 8',
  packIdFallback: 'tekken-8',
  round: 'Winners Finals',
  leftTeam: 'MEIGA',
  leftPlayer: 'Eipols',
  leftCountry: 'ES',
  leftCharacterFallbackSlug: 'xiaoyu',
  leftCharacterFallbackName: 'Xiaoyu',
  leftScore: 2,
  leftBracketStatus: 'W' as const,
  rightTeam: 'MEIGA',
  rightPlayer: 'Skarr',
  rightCountry: 'ES',
  rightCharacterFallbackSlug: 'roger-jr',
  rightCharacterFallbackName: 'Roger Jr.',
  rightScore: 1,
  rightBracketStatus: 'L' as const,
  bestOf: 5,
  targetWins: 3,
} as const;

export const TOUR_DEMO_COMMENTARY = {
  leftName: 'Esire',
  leftTwitter: 'esire_mc',
  rightName: 'Abelsame',
  rightTwitter: 'abelignacio85',
} as const;

export const TOUR_DEMO_BRACKET: { side: BracketSideValue; stage: string; round: string } = {
  side: 'Winners',
  stage: 'Semi-Finals',
  round: 'Winners Semi-Finals',
};

export const TOUR_DEMO_TOURNAMENT_NAME = 'Scoreko Demo Major 2026';

export const TOUR_DEMO_TOURNAMENT_MATCHES: readonly BracketSet[] = [
  {
    id: 'tour-demo-set-1',
    fullRoundText: 'Winners Semi-Final',
    round: 3,
    identifier: 'A',
    state: 'in_progress',
    stationName: 'Station 1',
    streamName: 'twitch.tv/esire_mc',
    player1: { id: 'tour-p1', gamertag: 'Eipols', team: 'MEIGA', score: 2 },
    player2: { id: 'tour-p2', gamertag: 'Skarr', team: 'MEIGA', score: 1 },
  },
  {
    id: 'tour-demo-set-2',
    fullRoundText: 'Winners Semi-Final',
    round: 3,
    identifier: 'B',
    state: 'pending',
    stationName: 'Station 2',
    player1: { id: 'tour-p3', gamertag: 'MenaRD', team: 'BCN', score: 0 },
    player2: { id: 'tour-p4', gamertag: 'Tokido', team: 'EVO', score: 0 },
  },
  {
    id: 'tour-demo-set-3',
    fullRoundText: 'Losers Quarter-Final',
    round: -3,
    identifier: 'C',
    state: 'called',
    stationName: 'Station 3',
    player1: { id: 'tour-p5', gamertag: 'SonicFox', team: 'FGC', score: 0 },
    player2: { id: 'tour-p6', gamertag: 'Leffen', team: 'TSM', score: 0 },
  },
  {
    id: 'tour-demo-set-4',
    fullRoundText: 'Losers Round 2',
    round: -2,
    identifier: 'D',
    state: 'completed',
    winnerId: 'tour-p5',
    player1: { id: 'tour-p5', gamertag: 'SonicFox', team: 'FGC', score: 3 },
    player2: { id: 'tour-p7', gamertag: 'NuckleDu', team: 'LIQ', score: 1 },
  },
];

export const TOUR_DEMO_QUICK_MATCHES: readonly PrioritizedQuickMatch[] = [
  {
    match: TOUR_DEMO_TOURNAMENT_MATCHES[0]!,
    streamName: TOUR_DEMO_TOURNAMENT_MATCHES[0]!.streamName,
    stationName: TOUR_DEMO_TOURNAMENT_MATCHES[0]!.stationName,
    availability: { status: 'ready', conflicts: [] },
  },
  {
    match: TOUR_DEMO_TOURNAMENT_MATCHES[1]!,
    streamName: TOUR_DEMO_TOURNAMENT_MATCHES[1]!.streamName,
    stationName: TOUR_DEMO_TOURNAMENT_MATCHES[1]!.stationName,
    availability: { status: 'ready', conflicts: [] },
  },
];

export const TOUR_DEMO_PLAYERS: readonly PlayerRow[] = [
  {
    id: 'tour-demo-player-1',
    gamertag: 'Eipols',
    name: 'Eipols',
    team: 'MEIGA',
    country: 'ES',
    twitter: '',
    twitch: '',
    avatarUrl: '',
    startggId: 'tour-demo-1',
    challongeId: '',
  },
  {
    id: 'tour-demo-player-2',
    gamertag: 'Skarr',
    name: 'Skarr',
    team: 'MEIGA',
    country: 'ES',
    twitter: '',
    twitch: '',
    avatarUrl: '',
    startggId: 'tour-demo-2',
    challongeId: '',
  },
  {
    id: 'tour-demo-player-3',
    gamertag: 'MenaRD',
    name: 'Saul Mena',
    team: 'BCN',
    country: 'DO',
    twitter: '_MenaRD__',
    twitch: '',
    avatarUrl: '',
    startggId: '',
    challongeId: 'tour-demo-3',
  },
  {
    id: 'tour-demo-player-4',
    gamertag: 'Tokido',
    name: 'Hajime Taniguchi',
    team: 'EVO',
    country: 'JP',
    twitter: 'tokidoki77',
    twitch: '',
    avatarUrl: '',
    startggId: '',
    challongeId: '',
  },
];
