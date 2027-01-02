// @vitest-environment happy-dom
import { describe, expect, it } from 'vitest';
import type { BracketSet, StreamQueueItem } from '@/types';
import {
  flattenStreamQueueSets,
  matchesQuickSearch,
  matchesStationFilter,
  prioritizeQuickMatches,
} from '../quick-matches';

const makeMatch = (id: string, overrides: Partial<BracketSet> = {}): BracketSet => ({
  id,
  fullRoundText: 'Winners Round 1',
  round: 1,
  player1: { id: `${id}-p1`, gamertag: `Player1_${id}` },
  player2: { id: `${id}-p2`, gamertag: `Player2_${id}` },
  state: 'pending',
  ...overrides,
});

const makeSetWithPlayers = makeMatch;

describe('quick-matches helpers', () => {
  it('prioritizes active match, then in_progress, then stream-queued, then pending playable matches', () => {
    const mPending = makeMatch('m1');
    const mQueued = makeMatch('m2');
    const mInProgress = makeMatch('m3', { state: 'in_progress' });
    const mActive = makeMatch('m4');
    const mCompleted = makeMatch('m5', { state: 'completed', winnerId: 'm5-p1' });
    const mTbd = makeMatch('m6', { player2: null });

    const streamQueue: StreamQueueItem[] = [
      {
        stream: { id: 's1', streamName: 'MainStream', streamSource: 'TWITCH' },
        sets: [
          {
            id: 'm2',
            fullRoundText: 'Winners Round 1',
            identifier: 'A1',
            event: { id: 'e1', name: 'Tekken 8' },
            player1: mQueued.player1,
            player2: mQueued.player2,
          },
        ],
      },
    ];

    const result = prioritizeQuickMatches(
      [mPending, mQueued, mInProgress, mActive, mCompleted, mTbd],
      'm4',
      streamQueue,
    );

    expect(result.map((r) => r.match.id)).toEqual(['m4', 'm3', 'm2', 'm1']);
    expect(result.find((r) => r.match.id === 'm2')?.streamName).toBe('MainStream');
    expect(result.find((r) => r.match.id === 'm1')?.availability.status).toBe('ready');
  });

  it('ranks pending ready matches ahead of pending matches whose players are busy elsewhere', () => {
    const inProgress = makeSetWithPlayers('live', {
      state: 'in_progress',
      player1: { id: 'busy-1', gamertag: 'BusyPlayer' },
      player2: { id: 'busy-2', gamertag: 'OtherBusy' },
    });
    const busyPending = makeSetWithPlayers('pending-busy', {
      player1: { id: 'busy-1', gamertag: 'BusyPlayer' },
      player2: { id: 'free-3', gamertag: 'WaitingPlayer' },
    });
    const readyPending = makeSetWithPlayers('pending-ready', {
      player1: { id: 'free-1', gamertag: 'FreeA' },
      player2: { id: 'free-2', gamertag: 'FreeB' },
    });

    const result = prioritizeQuickMatches([busyPending, readyPending, inProgress], null);
    expect(result.map((r) => r.match.id)).toEqual(['live', 'pending-ready', 'pending-busy']);
    expect(result[1]?.availability.status).toBe('ready');
    expect(result[2]?.availability.status).toBe('busy');
  });

  it('flattens stream queue sets and prefers existing match data when loaded', () => {
    const existing = makeMatch('q1', { state: 'in_progress', round: 3 });
    const queue: StreamQueueItem[] = [
      {
        stream: { id: 's1', streamName: 'Station A', streamSource: 'TWITCH' },
        sets: [
          {
            id: 'q1',
            fullRoundText: 'Winners Semis',
            identifier: 'B2',
            event: { id: 'e1', name: 'SF6' },
            player1: existing.player1,
            player2: existing.player2,
          },
          {
            id: 'q2',
            fullRoundText: 'Losers Top 8',
            identifier: 'C1',
            event: { id: 'e2', name: 'GGST' },
            player1: { id: 'p3', gamertag: 'Sol' },
            player2: { id: 'p4', gamertag: 'Ky' },
          },
        ],
      },
    ];

    const flattened = flattenStreamQueueSets(queue, [existing]);

    expect(flattened).toHaveLength(2);
    expect(flattened[0]?.match.state).toBe('in_progress');
    expect(flattened[0]?.match.round).toBe(3);
    expect(flattened[0]?.streamName).toBe('Station A • B2');
    expect(flattened[1]?.match.state).toBe('pending');
    expect(flattened[1]?.streamName).toBe('Station A • C1');
  });

  it('filters matches case-insensitively across gamertags, round, and stream label', () => {
    const match = makeMatch('m1', {
      fullRoundText: 'Grand Final',
      player1: { id: '1', gamertag: 'Arslan Ash' },
      player2: { id: '2', gamertag: 'Knee' },
    });

    expect(matchesQuickSearch(match, '')).toBe(true);
    expect(matchesQuickSearch(match, 'arslan')).toBe(true);
    expect(matchesQuickSearch(match, 'KNEE')).toBe(true);
    expect(matchesQuickSearch(match, 'grand')).toBe(true);
    expect(matchesQuickSearch(match, 'mainstream', 'MainStream • A1')).toBe(true);
    expect(matchesQuickSearch(match, 'setup 2', undefined, 'Setup 2')).toBe(true);
    expect(matchesQuickSearch(match, 'nonexistent', 'MainStream')).toBe(false);
  });

  it('filters by all, stream-only, and specific station/stream names', () => {
    expect(matchesStationFilter('all', undefined, undefined)).toBe(true);
    expect(matchesStationFilter('__stream__', 'Setup 1', undefined)).toBe(false);
    expect(matchesStationFilter('__stream__', undefined, 'MainStream')).toBe(true);
    expect(matchesStationFilter('Setup 1', 'Setup 1', undefined)).toBe(true);
    expect(matchesStationFilter('Setup 1', 'Setup 2', undefined)).toBe(false);
    expect(matchesStationFilter('MainStream', undefined, 'MainStream • GF')).toBe(true);
  });

  it('propagates manual station assignments onto prioritized matches', () => {
    const m1 = makeMatch('m1', { stationName: 'Station 1' });
    const m2 = makeMatch('m2');
    const result = prioritizeQuickMatches([m1, m2], null, [], { m2: 'Setup 4' });

    expect(result.find((r) => r.match.id === 'm1')?.stationName).toBe('Station 1');
    expect(result.find((r) => r.match.id === 'm2')?.stationName).toBe('Setup 4');
  });

  it('matches partner gamertags in quick search', () => {
    const duoMatch = makeMatch('m-duo', {
      player1: { id: 's1', gamertag: 'Solo_C' },
      player2: {
        id: 'd1',
        gamertag: 'Duo3_P1',
        partner: { id: 'd2', gamertag: 'Duo3_P2' },
      },
    });

    expect(matchesQuickSearch(duoMatch, 'duo3_p2')).toBe(true);
    expect(matchesQuickSearch(duoMatch, 'duo3_p1')).toBe(true);
    expect(matchesQuickSearch(duoMatch, 'unknown')).toBe(false);
  });
});
