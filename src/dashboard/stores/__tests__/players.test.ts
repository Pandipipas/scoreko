// @vitest-environment happy-dom
import { createPinia, setActivePinia } from 'pinia';
import { beforeEach, describe, expect, it } from 'vitest';
import type { PlayerRowRecord } from '@/shared/player-utils';
import { usePlayersStore } from '../players';
import {
  cleanupExpiredTournamentPlayers,
  getPlayerTournaments,
  isTournamentOnlyPlayer,
  recordTournamentParticipationsBatch,
  setTournamentPlayersMap,
} from '../tournament-players';
import { buildPrioritizedPlayerOptions } from '../../composables/usePlayerSide';

const makeRow = (id: string, overrides: Partial<PlayerRowRecord> = {}): PlayerRowRecord => ({
  id,
  gamertag: 'Player',
  name: '',
  team: '',
  country: '',
  twitter: '',
  twitch: '',
  avatarUrl: '',
  startggId: '',
  challongeId: '',
  ...overrides,
});

describe('usePlayersStore tournament participation, expiration, merge safety, and batch ops', () => {
  beforeEach(() => {
    localStorage.clear();
    setTournamentPlayersMap({});
    setActivePinia(createPinia());
  });

  it('keeps tournament participation when saving a tournament player to the roster and cleans up on removePlayer', () => {
    const store = usePlayersStore();
    store.upsertPlayer('tourn-a', { gamertag: 'Alpha' });
    store.upsertPlayer('tourn-b', { gamertag: 'Beta' });
    recordTournamentParticipationsBatch([
      {
        playerId: 'tourn-a',
        tournamentOnly: true,
        participation: {
          source: 'startgg',
          tournamentSlug: 'evo-2026',
          tournamentName: 'EVO 2026',
          expiresAt: 9999999999,
        },
      },
      {
        playerId: 'tourn-b',
        tournamentOnly: true,
        participation: {
          source: 'startgg',
          tournamentSlug: 'evo-2026',
          tournamentName: 'EVO 2026',
          expiresAt: 9999999999,
        },
      },
    ]);

    expect(isTournamentOnlyPlayer('tourn-a')).toBe(true);
    expect(store.getPlayerTournaments('tourn-a')).toHaveLength(1);
    expect(store.activeTournaments).toEqual([
      expect.objectContaining({
        slug: 'evo-2026',
        name: 'EVO 2026',
        playerCount: 2,
        tournamentOnlyCount: 2,
      }),
    ]);

    store.saveToRoster(['tourn-a']);
    expect(isTournamentOnlyPlayer('tourn-a')).toBe(false);
    expect(store.getPlayerTournaments('tourn-a')[0]?.tournamentName).toBe('EVO 2026');
    expect(store.activeTournaments[0]).toMatchObject({
      playerCount: 2,
      tournamentOnlyCount: 1,
    });

    store.removePlayer('tourn-b');
    expect(isTournamentOnlyPlayer('tourn-b')).toBe(false);
    expect(getPlayerTournaments('tourn-b')).toEqual([]);
    expect(store.players['tourn-b']).toBeUndefined();
  });

  it('tracks tournament participation for already-saved players without deleting them on expiration', () => {
    const store = usePlayersStore();
    store.upsertPlayer('saved-p', { gamertag: 'Daigo' });
    store.upsertPlayer('temp-p', { gamertag: 'Guest1' });
    store.upsertPlayer('multi-p', { gamertag: 'Guest2' });

    recordTournamentParticipationsBatch([
      {
        playerId: 'saved-p',
        tournamentOnly: false,
        participation: {
          source: 'startgg',
          tournamentSlug: 'combo-breaker',
          tournamentName: 'Combo Breaker',
          expiresAt: 1000,
        },
      },
      {
        playerId: 'temp-p',
        tournamentOnly: true,
        participation: {
          source: 'startgg',
          tournamentSlug: 'combo-breaker',
          tournamentName: 'Combo Breaker',
          expiresAt: 1000,
        },
      },
      {
        playerId: 'multi-p',
        tournamentOnly: true,
        participation: {
          source: 'startgg',
          tournamentSlug: 'combo-breaker',
          tournamentName: 'Combo Breaker',
          expiresAt: 1000,
        },
      },
      {
        playerId: 'multi-p',
        tournamentOnly: true,
        participation: {
          source: 'challonge',
          tournamentSlug: 'weekly-42',
          tournamentName: 'Weekly #42',
          expiresAt: 5000,
        },
      },
    ]);

    recordTournamentParticipationsBatch([
      {
        playerId: 'saved-p',
        tournamentOnly: true,
        participation: {
          source: 'startgg',
          tournamentSlug: 'combo-breaker',
          tournamentName: 'Combo Breaker',
          expiresAt: 1000,
        },
      },
    ]);
    expect(isTournamentOnlyPlayer('saved-p')).toBe(false);

    const expiredIds = cleanupExpiredTournamentPlayers(2000);
    expect(expiredIds).toEqual(['temp-p']);
    expect(getPlayerTournaments('saved-p')).toEqual([]);
    expect(store.players['saved-p']).toBeDefined();
    expect(isTournamentOnlyPlayer('multi-p')).toBe(true);
    expect(getPlayerTournaments('multi-p')).toHaveLength(1);
    expect(getPlayerTournaments('multi-p')[0]?.tournamentName).toBe('Weekly #42');
  });

  it('keeps temporary players alive while their tournament is protected (pinned)', () => {
    const store = usePlayersStore();
    store.upsertPlayer('pinned-temp', { gamertag: 'PinnedPlayer' });
    store.upsertPlayer('other-temp', { gamertag: 'OtherPlayer' });

    recordTournamentParticipationsBatch([
      {
        playerId: 'pinned-temp',
        tournamentOnly: true,
        participation: {
          source: 'startgg',
          tournamentSlug: 'evo-2026',
          tournamentName: 'EVO 2026',
          expiresAt: 1000,
        },
      },
      {
        playerId: 'other-temp',
        tournamentOnly: true,
        participation: {
          source: 'challonge',
          tournamentSlug: 'old-weekly',
          tournamentName: 'Old Weekly',
          expiresAt: 1000,
        },
      },
    ]);

    const protectedKeys = new Set(['startgg:evo-2026']);
    const expiredWhilePinned = cleanupExpiredTournamentPlayers(2000, protectedKeys);
    expect(expiredWhilePinned).toEqual(['other-temp']);
    expect(isTournamentOnlyPlayer('pinned-temp')).toBe(true);
    expect(getPlayerTournaments('pinned-temp')).toHaveLength(1);

    const expiredAfterUnpin = cleanupExpiredTournamentPlayers(2000, new Set());
    expect(expiredAfterUnpin).toEqual(['pinned-temp']);
    expect(getPlayerTournaments('pinned-temp')).toEqual([]);
  });

  it('never turns a saved player into tournament-only when merging a tournament duplicate and preserves participation', () => {
    const store = usePlayersStore();
    store.upsertPlayer('saved-main', { gamertag: 'Punk', country: 'US' });
    store.upsertPlayer('tourn-dup', {
      gamertag: 'FLY | Punk',
      team: 'FLY',
      twitter: 'https://x.com/PunkDaGod',
      startggId: '777',
    });
    recordTournamentParticipationsBatch([
      {
        playerId: 'tourn-dup',
        tournamentOnly: true,
        participation: {
          source: 'startgg',
          tournamentSlug: 'combo-breaker',
          tournamentName: 'Combo Breaker',
          expiresAt: 9999999999,
        },
      },
    ]);

    store.mergePlayers('saved-main', ['tourn-dup']);

    expect(store.players['tourn-dup']).toBeUndefined();
    expect(store.players['saved-main']).toMatchObject({
      gamertag: 'Punk',
      team: 'FLY',
      country: 'US',
      twitter: 'PunkDaGod',
      startggId: '777',
    });
    expect(isTournamentOnlyPlayer('saved-main')).toBe(false);
    expect(isTournamentOnlyPlayer('tourn-dup')).toBe(false);
    expect(store.getPlayerTournaments('saved-main')).toEqual([
      expect.objectContaining({ tournamentName: 'Combo Breaker' }),
    ]);
  });

  it('prioritizes active tournament participants first in Scoreboard player options', () => {
    const players = {
      p1: makeRow('p1', { gamertag: 'Zangief' }),
      p2: makeRow('p2', { gamertag: 'Akuma' }),
      p3: makeRow('p3', { gamertag: 'Ken' }),
      p4: makeRow('p4', { gamertag: 'Chun-Li' }),
    };

    const tournamentPlayers = {
      p1: {
        tournamentOnly: false,
        tournaments: [
          {
            source: 'startgg' as const,
            tournamentSlug: 'evo-2026',
            tournamentName: 'EVO 2026',
            expiresAt: 9999999999,
          },
        ],
      },
      p3: {
        tournamentOnly: true,
        tournaments: [
          {
            source: 'challonge' as const,
            tournamentSlug: 'local-weekly',
            tournamentName: 'Local Weekly',
            expiresAt: 9999999999,
          },
        ],
      },
      p4: {
        tournamentOnly: true,
        tournaments: [
          {
            source: 'startgg' as const,
            tournamentSlug: 'evo-2026',
            tournamentName: 'EVO 2026',
            expiresAt: 9999999999,
          },
        ],
      },
    };

    const options = buildPrioritizedPlayerOptions(players, tournamentPlayers, {
      slug: 'evo-2026',
      provider: 'startgg',
    });

    expect(options.map((o) => o.label)).toEqual(['Chun-Li', 'Zangief', 'Ken', 'Akuma']);
    expect(options[0]).toMatchObject({
      isInActiveTournament: true,
      tournamentName: 'EVO 2026',
      isTournamentOnly: true,
    });
    expect(options[1]).toMatchObject({
      isInActiveTournament: true,
      tournamentName: 'EVO 2026',
      isTournamentOnly: false,
    });
    expect(options[2]).toMatchObject({
      isInActiveTournament: false,
      tournamentName: 'Local Weekly',
    });
    expect(options[3]).toMatchObject({
      isInActiveTournament: false,
      tournamentName: null,
    });
  });

  it('supports bulkSetCountry and merge vs replace backup import', () => {
    const store = usePlayersStore();
    store.upsertPlayer('p1', { gamertag: 'Shanks', team: 'GIA' });
    store.upsertPlayer('p2', { gamertag: 'VegaPatch' });

    store.bulkSetCountry(['p1', 'p2'], 'ES');
    expect(store.players.p1?.country).toBe('ES');
    expect(store.players.p2?.country).toBe('ES');

    const mergeResult = store.importPlayersBatch(
      {
        p1: {
          gamertag: 'Shanks',
          name: 'Joan Namay',
          team: 'OTHER',
          country: 'FR',
          twitter: '@ShanksFG',
          twitch: '',
          avatarUrl: '',
          startggId: '55',
          challongeId: '',
        },
        p3: {
          gamertag: 'NuckleDu',
          name: '',
          team: 'Liquid',
          country: 'US',
          twitter: '',
          twitch: '',
          avatarUrl: '',
          startggId: '',
          challongeId: '',
        },
      },
      'merge',
    );

    expect(mergeResult).toEqual({ added: 1, updated: 1, total: 2 });
    expect(store.players.p1?.team).toBe('GIA');
    expect(store.players.p1?.country).toBe('ES');
    expect(store.players.p1?.name).toBe('Joan Namay');
    expect(store.players.p1?.twitter).toBe('ShanksFG');
    expect(store.players.p3?.gamertag).toBe('NuckleDu');

    const replaceResult = store.importPlayersBatch(
      {
        only: {
          gamertag: 'OnlyOne',
          name: '',
          team: '',
          country: '',
          twitter: '',
          twitch: '',
          avatarUrl: '',
          startggId: '',
          challongeId: '',
        },
      },
      'replace',
    );
    expect(replaceResult).toEqual({ added: 1, updated: 0, total: 1 });
    expect(Object.keys(store.players)).toEqual(['only']);
  });

  it('bulkMergePlayers merges multiple duplicate groups cleanly in a single commit', () => {
    const store = usePlayersStore();
    store.upsertPlayer('a1', { gamertag: 'Alpha', team: 'TeamA' });
    store.upsertPlayer('a2', { gamertag: 'Alpha', country: 'ES', twitter: '@alpha' });
    store.upsertPlayer('b1', { gamertag: 'Beta', country: 'JP' });
    store.upsertPlayer('b2', { gamertag: 'Beta', team: 'TeamB' });

    store.bulkMergePlayers([
      { targetId: 'a1', sourceIds: ['a2'] },
      { targetId: 'b1', sourceIds: ['b2'] },
    ]);

    expect(store.players.a2).toBeUndefined();
    expect(store.players.b2).toBeUndefined();
    expect(store.players.a1).toMatchObject({
      gamertag: 'Alpha',
      team: 'TeamA',
      country: 'ES',
      twitter: 'alpha',
    });
    expect(store.players.b1).toMatchObject({
      gamertag: 'Beta',
      team: 'TeamB',
      country: 'JP',
    });
  });
});
