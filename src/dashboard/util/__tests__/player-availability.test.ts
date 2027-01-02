import { describe, expect, it } from 'vitest';
import type { BracketSet } from '@/types';
import {
  buildBusyPlayerIndex,
  getBusyTooltipParts,
  getMatchAvailability,
} from '../player-availability';

const makeSet = (id: string, overrides: Partial<BracketSet> = {}): BracketSet => ({
  id,
  fullRoundText: 'Winners Round 1',
  round: 1,
  player1: { id: `${id}-p1`, gamertag: `P1_${id}` },
  player2: { id: `${id}-p2`, gamertag: `P2_${id}` },
  state: 'pending',
  ...overrides,
});

describe('player-availability helpers', () => {
  it('marks pending matches as ready when neither player is in another ongoing match', () => {
    const live = makeSet('s1', {
      state: 'in_progress',
      player1: { id: 'a1', gamertag: 'Daigo' },
      player2: { id: 'a2', gamertag: 'Tokido' },
    });
    const pendingFree = makeSet('s2', {
      state: 'pending',
      player1: { id: 'b1', gamertag: 'Punk' },
      player2: { id: 'b2', gamertag: 'MenaRD' },
    });

    const index = buildBusyPlayerIndex([live, pendingFree], null);
    expect(getMatchAvailability(live, index).status).toBe('in_progress');
    expect(getMatchAvailability(pendingFree, index)).toEqual({
      status: 'ready',
      conflicts: [],
    });
  });

  it('detects busy players across other in_progress or activeMatchId sets (including core tag fallback)', () => {
    const ongoing = makeSet('live-1', {
      state: 'pending',
      fullRoundText: 'Winners Round 2',
      player1: { id: '10', gamertag: 'TEAM | SonicFox' },
      player2: { id: '11', gamertag: 'GO1' },
    });
    const conflictingPending = makeSet('next-1', {
      state: 'pending',
      player1: { id: '999', gamertag: 'SonicFox' }, // different id, same tag
      player2: { id: '12', gamertag: 'Fenritti' },
    });

    const index = buildBusyPlayerIndex([ongoing, conflictingPending], 'live-1', {
      'live-1': 'Setup 3',
    });

    const result = getMatchAvailability(conflictingPending, index);
    expect(result.status).toBe('busy');
    expect(result.conflicts).toHaveLength(1);
    expect(result.conflicts[0]).toMatchObject({
      gamertag: 'SonicFox',
      conflictingSetId: 'live-1',
      conflictingRoundText: 'Winners Round 2',
      conflictingStation: 'Setup 3',
    });

    expect(getBusyTooltipParts(result)).toEqual({
      players: 'SonicFox',
      round: 'Winners Round 2',
      station: ' (Setup 3)',
    });
  });

  it('classifies completed and TBD matches cleanly', () => {
    const completed = makeSet('c1', { state: 'completed', winnerId: 'c1-p1' });
    const tbd = makeSet('t1', { player2: null });

    const index = buildBusyPlayerIndex([completed, tbd]);
    expect(getMatchAvailability(completed, index).status).toBe('completed');
    expect(getMatchAvailability(tbd, index).status).toBe('incomplete');
  });

  it('detects busy conflicts involving duo partners', () => {
    const ongoing = makeSet('duo-live', {
      state: 'in_progress',
      player1: { id: 'p1', gamertag: 'Solo_C' },
      player2: {
        id: 'p2',
        gamertag: 'Duo3_P1',
        partner: { id: 'p3', gamertag: 'Duo3_P2' },
      },
    });
    const conflictingPending = makeSet('duo-next', {
      state: 'pending',
      player1: { id: 'p4', gamertag: 'Solo_A' },
      player2: { id: 'p3', gamertag: 'Duo3_P2' },
    });

    const index = buildBusyPlayerIndex([ongoing, conflictingPending]);
    const result = getMatchAvailability(conflictingPending, index);
    expect(result.status).toBe('busy');
    expect(result.conflicts[0]?.gamertag).toBe('Duo3_P2');
  });
});
