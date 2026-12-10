// @vitest-environment happy-dom
import { createPinia, setActivePinia } from 'pinia';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { appBridge } from '@/bridge/client';
import { usePlayerHistoryStore } from '../player-history';

vi.mock('../../composables/useNotify', () => ({
  useNotify: () => ({
    notifySuccess: vi.fn(),
    notifyError: vi.fn(),
    notifyInfo: vi.fn(),
    notifyWarning: vi.fn(),
  }),
}));

describe('usePlayerHistoryStore', () => {
  beforeEach(() => {
    localStorage.clear();
    setActivePinia(createPinia());
    vi.restoreAllMocks();
  });

  it('syncs, records/removes local sets, and clears cache while bumping revision', async () => {
    const sendSpy = vi
      .spyOn(appBridge, 'sendMessage')
      .mockImplementation(async (method: string) => {
        if (method === 'playerHistory:getSummary') {
          return {
            lastSyncedAt: 1700000000,
            lastSyncByProvider: { startgg: 1700000000 },
            syncedTournamentsCount: 4,
            syncedEventsCount: 5,
            totalSetsCount: 82,
            isSyncing: false,
          };
        }
        if (method === 'playerHistory:syncTournaments') {
          return {
            tournamentsScanned: 4,
            eventsAdded: 2,
            eventsUpdated: 1,
            eventsSkipped: 2,
            setsIndexed: 40,
            errors: [],
            syncedAt: 1700000000,
          };
        }
        return { success: true };
      });

    const store = usePlayerHistoryStore();
    const rev0 = store.revision;

    const syncRes = await store.syncTournaments({ force: true, silent: true });
    expect(syncRes?.setsIndexed).toBe(40);
    expect(store.summary.syncedTournamentsCount).toBe(4);
    expect(store.revision).toBe(rev0 + 1);

    await store.recordLocalSet({
      provider: 'startgg',
      tournamentSlug: 'tournament/weekly-1',
      tournamentName: 'Weekly #1',
      setId: 's1',
      roundText: 'Grand Final',
      round: 5,
      player1: { id: 'p1', gamertag: 'Daigo', score: 3 },
      player2: { id: 'p2', gamertag: 'Tokido', score: 1 },
      winnerSide: 1,
    });
    await store.removeLocalSet({
      provider: 'startgg',
      tournamentSlug: 'tournament/weekly-1',
      setId: 's1',
    });
    expect(await store.clearCache()).toBe(true);
    expect(store.revision).toBe(rev0 + 4);
    expect(sendSpy).toHaveBeenCalledWith('playerHistory:clearCache', {});
  });

  it('auto-syncs only when summary is stale or never synced', async () => {
    let lastSyncedAt: number | null = null;
    const sendSpy = vi
      .spyOn(appBridge, 'sendMessage')
      .mockImplementation(async (method: string) => {
        if (method === 'playerHistory:getSummary') {
          return {
            lastSyncedAt,
            lastSyncByProvider: lastSyncedAt ? { startgg: lastSyncedAt } : {},
            syncedTournamentsCount: lastSyncedAt ? 2 : 0,
            syncedEventsCount: lastSyncedAt ? 2 : 0,
            totalSetsCount: lastSyncedAt ? 10 : 0,
            isSyncing: false,
          };
        }
        if (method === 'playerHistory:syncTournaments') {
          lastSyncedAt = Math.floor(Date.now() / 1000);
          return {
            tournamentsScanned: 2,
            eventsAdded: 2,
            eventsUpdated: 0,
            eventsSkipped: 0,
            setsIndexed: 10,
            errors: [],
            syncedAt: lastSyncedAt,
          };
        }
        return { success: true };
      });

    const store = usePlayerHistoryStore();
    expect(await store.ensureAutoSynced()).toBe(true);
    expect(await store.ensureAutoSynced()).toBe(false);
    const syncCalls = sendSpy.mock.calls.filter(([m]) => m === 'playerHistory:syncTournaments');
    expect(syncCalls).toHaveLength(1);
  });
});
