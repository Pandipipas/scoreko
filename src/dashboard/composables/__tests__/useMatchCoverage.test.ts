// @vitest-environment happy-dom
import { describe, expect, it, vi } from 'vitest';
import type { BracketSet, Schemas } from '@/types';
import {
  buildMatchReport,
  formatBracketPlayerName,
  isPlayer1OnLeft,
  findBracketPlayerId,
} from '../useMatchCoverage';

const sampleMatch: Pick<BracketSet, 'player1' | 'player2'> = {
  player1: { id: 'entrant-1', gamertag: 'Daigo', team: 'BST' },
  player2: { id: 'entrant-2', gamertag: 'Tokido', team: 'RC' },
};

const samplePlayers: Schemas.Players = {
  'local-daigo': {
    gamertag: 'Daigo',
    name: '',
    country: 'JP',
    team: 'BST',
    twitter: '',
    twitch: '',
    avatarUrl: '',
    startggId: 'entrant-1',
    challongeId: '',
  },
  'local-tokido': {
    gamertag: 'Tokido',
    name: '',
    country: 'JP',
    team: 'RC',
    twitter: '',
    twitch: '',
    avatarUrl: '',
    startggId: 'entrant-2',
    challongeId: '',
  },
};

describe('useMatchCoverage helpers', () => {
  it('detects swapped sides for known local roster players', () => {
    expect(
      isPlayer1OnLeft(
        sampleMatch,
        {
          leftPlayerId: 'local-daigo',
          rightPlayerId: 'local-tokido',
          leftNameOverride: '',
          rightNameOverride: '',
        },
        samplePlayers,
        'startgg',
      ),
    ).toBe(true);

    expect(
      isPlayer1OnLeft(
        sampleMatch,
        {
          leftPlayerId: 'local-tokido',
          rightPlayerId: 'local-daigo',
          leftNameOverride: '',
          rightNameOverride: '',
        },
        samplePlayers,
        'startgg',
      ),
    ).toBe(false);
  });

  it('computes winner and scoresCsv for numeric scores and ties', () => {
    expect(buildMatchReport(sampleMatch, 3, 1, 'startgg')).toEqual({
      winnerId: 'entrant-1',
      scoresCsv: '3-1',
      isDq: false,
    });
    expect(buildMatchReport(sampleMatch, 1, 2, 'challonge')).toEqual({
      winnerId: 'entrant-2',
      scoresCsv: '1-2',
      isDq: false,
    });
    expect(buildMatchReport(sampleMatch, 2, 2, 'startgg')).toEqual({
      winnerId: null,
      scoresCsv: '2-2',
      isDq: false,
    });
  });

  it('formats DQ differently for start.gg and Challonge and rejects double DQ', () => {
    expect(buildMatchReport(sampleMatch, 'DQ', 0, 'startgg')).toEqual({
      winnerId: 'entrant-2',
      scoresCsv: '0-0',
      isDq: true,
    });
    expect(buildMatchReport(sampleMatch, 'DQ', 0, 'challonge')).toEqual({
      winnerId: 'entrant-2',
      scoresCsv: '-1-0',
      isDq: true,
    });
    expect(buildMatchReport(sampleMatch, 0, 'DQ', 'challonge')).toEqual({
      winnerId: 'entrant-1',
      scoresCsv: '0--1',
      isDq: true,
    });
    expect(buildMatchReport(sampleMatch, 'DQ', 'DQ', 'challonge').winnerId).toBeNull();
  });

  it('resolves local players across exact ID, provider ID, or core gamertag', () => {
    const mockPlayersStore = {
      players: {
        'local-1': { startggId: 'sgg-10', gamertag: 'TAG | MenaRD' },
        'local-2': { challongeId: 'ch-20', gamertag: 'Punk' },
      },
      findExistingPlayer: vi.fn(
        (imported: { startggId?: string; challongeId?: string; gamertag: string }) => {
          if (imported.startggId === 'sgg-10') return 'local-1';
          if (imported.challongeId === 'ch-20') return 'local-2';
          if (imported.gamertag.toLowerCase().includes('menard')) return 'local-1';
          return null;
        },
      ),
    };

    expect(
      findBracketPlayerId({ id: 'local-1', gamertag: 'MenaRD' }, mockPlayersStore, 'startgg'),
    ).toBe('local-1');
    expect(
      findBracketPlayerId({ id: 'sgg-10', gamertag: 'MenaRD' }, mockPlayersStore, 'startgg'),
    ).toBe('local-1');
    expect(
      findBracketPlayerId({ id: 'ch-20', gamertag: 'PunkDagod' }, mockPlayersStore, 'challonge'),
    ).toBe('local-2');
    expect(
      findBracketPlayerId({ id: 'unknown-id', gamertag: 'Unknown' }, mockPlayersStore, 'startgg'),
    ).toBeNull();
  });

  it('keeps swapped 2v2 side detection accurate even after rotating partner into primary slot', () => {
    const duoMatch: Pick<BracketSet, 'player1' | 'player2'> = {
      player1: {
        id: 'p1',
        gamertag: 'Eipols',
        team: 'MEIGA',
        partner: { id: 'p2', gamertag: 'Pandipipas', team: 'MEIGA' },
      },
      player2: {
        id: 'p3',
        gamertag: 'Skarr',
        team: 'MEIGA',
        partner: { id: 'p4', gamertag: 'Partner4', team: 'MEIGA' },
      },
    };

    const swappedAndRotated = isPlayer1OnLeft(
      duoMatch,
      {
        leftPlayerId: '__custom_left_player__',
        rightPlayerId: '__custom_right_player__',
        leftNameOverride: 'Partner4',
        rightNameOverride: 'Pandipipas',
      },
      {},
      'startgg',
    );
    expect(swappedAndRotated).toBe(false);

    const report = buildMatchReport(duoMatch, 2, 1, 'startgg');
    expect(report).toEqual({
      winnerId: 'p1',
      scoresCsv: '2-1',
      isDq: false,
    });
  });

  it('formats solo and duo bracket player names with fallback', () => {
    expect(formatBracketPlayerName({ gamertag: 'Solo_C' })).toBe('Solo_C');
    expect(
      formatBracketPlayerName({
        gamertag: 'Duo3_P1',
        partner: { gamertag: 'Duo3_P2' },
      }),
    ).toBe('Duo3_P1 / Duo3_P2');
    expect(formatBracketPlayerName({ gamertag: 'Solo_A', partner: { gamertag: '  ' } })).toBe(
      'Solo_A',
    );
    expect(formatBracketPlayerName(null)).toBe('TBD');
    expect(formatBracketPlayerName(undefined, 'P1')).toBe('P1');
  });
});
