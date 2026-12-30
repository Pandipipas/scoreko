import { defineStore } from 'pinia';
import { ref } from 'vue';
import { appBridge } from '@/bridge/client';
import type { PlayerHistorySummary, PlayerHistorySyncResult, PlayerProfileResponse } from '@/types';
import { useNotify } from '../composables/useNotify';
import { t } from '../i18n';
import { extractApiErrorMessage, formatApiError, getErrorMessage } from '../util/api-errors';

export interface PlayerProfileLookupParams {
  playerId: string;
  gamertag: string;
  startggId?: string;
  challongeId?: string;
}

export interface LocalSetPlayerPayload {
  id: string;
  gamertag: string;
  team?: string;
  score?: number | null;
}

export interface LocalSetRecordPayload {
  provider: 'startgg' | 'challonge';
  tournamentSlug: string;
  tournamentName: string;
  tournamentUrl?: string | null;
  eventId?: string | null;
  eventName?: string | null;
  gameName?: string | null;
  setId: string;
  roundText: string;
  round: number;
  player1: LocalSetPlayerPayload;
  player2: LocalSetPlayerPayload;
  winnerSide: 1 | 2;
  isDq?: boolean;
  completedAt?: number;
}

export interface StandingsSnapshotPayload {
  provider: 'startgg' | 'challonge';
  tournamentSlug: string;
  tournamentName: string;
  tournamentUrl?: string | null;
  eventId?: string | null;
  eventName?: string | null;
  gameName?: string | null;
  standings: {
    entrantId: string;
    entrantName: string;
    placement: number;
    seed?: number;
  }[];
}

const AUTO_SYNC_STALE_SECONDS = 10 * 60;
const AUTO_SYNC_ATTEMPT_COOLDOWN_SECONDS = 60;

export const usePlayerHistoryStore = defineStore('playerHistory', () => {
  const { notifySuccess, notifyError, notifyWarning } = useNotify();

  const summary = ref<PlayerHistorySummary>({
    lastSyncedAt: null,
    lastSyncByProvider: {},
    syncedTournamentsCount: 0,
    syncedEventsCount: 0,
    totalSetsCount: 0,
    isSyncing: false,
  });
  const syncing = ref(false);
  const revision = ref(0);
  let summaryLoaded = false;
  let lastAutoSyncAttemptAt = 0;

  const loadSummary = async (): Promise<PlayerHistorySummary> => {
    try {
      const res = await appBridge.sendMessage<PlayerHistorySummary>('playerHistory:getSummary', {});
      if (res && typeof res === 'object') {
        summary.value = res;
        syncing.value = Boolean(res.isSyncing);
        summaryLoaded = true;
      }
    } catch {
      // ignore offline or uninitialized bridge during tests
    }
    return summary.value;
  };

  const getPlayerProfile = (params: PlayerProfileLookupParams): Promise<PlayerProfileResponse> => {
    return appBridge.sendMessage<PlayerProfileResponse>('playerHistory:getPlayerProfile', {
      playerId: params.playerId,
      gamertag: params.gamertag,
      startggId: params.startggId ?? '',
      challongeId: params.challongeId ?? '',
    });
  };

  const syncTournaments = async (options?: {
    provider?: 'all' | 'startgg' | 'challonge';
    force?: boolean;
    maxTournaments?: number;
    silent?: boolean;
  }): Promise<PlayerHistorySyncResult | null> => {
    if (syncing.value) return null;
    syncing.value = true;

    try {
      const res = await appBridge.sendMessage<PlayerHistorySyncResult>(
        'playerHistory:syncTournaments',
        {
          provider: options?.provider ?? 'all',
          force: options?.force ?? false,
          ...(options?.maxTournaments ? { maxTournaments: options.maxTournaments } : {}),
        },
        { timeoutMs: 0 },
      );
      revision.value += 1;
      await loadSummary();

      if (!options?.silent) {
        if (res.errors.length > 0 && res.eventsAdded + res.eventsUpdated === 0) {
          notifyWarning(
            t('playerHistorySyncPartialWarning', {
              count: res.tournamentsScanned,
              error: formatApiError(res.errors[0] ?? ''),
            }),
          );
        } else {
          notifySuccess(
            t('playerHistorySyncSuccess', {
              tournaments: res.tournamentsScanned,
              sets: res.setsIndexed,
            }),
          );
        }
      }
      return res;
    } catch (err) {
      const msg = extractApiErrorMessage(err, t('playerHistorySyncFailed'));
      if (!options?.silent) {
        notifyError(msg);
      }
      return null;
    } finally {
      syncing.value = false;
    }
  };

  const persistBackgroundEvent = async (channel: string, payload: unknown): Promise<void> => {
    try {
      await appBridge.sendMessage(channel, payload);
      revision.value += 1;
    } catch {
      // non-blocking background persistence
    }
  };

  const recordLocalSet = (payload: LocalSetRecordPayload): Promise<void> =>
    persistBackgroundEvent('playerHistory:recordLocalSet', payload);

  const removeLocalSet = (params: {
    provider: 'startgg' | 'challonge';
    tournamentSlug: string;
    eventId?: string | null;
    setId: string;
  }): Promise<void> => persistBackgroundEvent('playerHistory:removeLocalSet', params);

  const recordStandingsSnapshot = (payload: StandingsSnapshotPayload): Promise<void> =>
    persistBackgroundEvent('playerHistory:recordStandingsSnapshot', payload);

  const ensureAutoSynced = async (options?: { maxAgeSeconds?: number }): Promise<boolean> => {
    if (syncing.value) return false;
    if (!summaryLoaded) {
      await loadSummary();
    }
    if (syncing.value || summary.value.isSyncing) return false;

    const nowSec = Math.floor(Date.now() / 1000);
    const maxAge = options?.maxAgeSeconds ?? AUTO_SYNC_STALE_SECONDS;
    const lastSynced = summary.value.lastSyncedAt;
    if (lastSynced && nowSec - lastSynced < maxAge) {
      return false;
    }
    if (nowSec - lastAutoSyncAttemptAt < AUTO_SYNC_ATTEMPT_COOLDOWN_SECONDS) {
      return false;
    }

    lastAutoSyncAttemptAt = nowSec;
    await syncTournaments({ silent: true });
    return true;
  };

  const clearCache = async (): Promise<boolean> => {
    try {
      await appBridge.sendMessage('playerHistory:clearCache', {});
      revision.value += 1;
      await loadSummary();
      notifySuccess(t('playerHistoryCacheCleared'));
      return true;
    } catch (err) {
      notifyError(getErrorMessage(err, t('playerHistorySyncFailed')));
      return false;
    }
  };

  return {
    summary,
    syncing,
    revision,
    loadSummary,
    getPlayerProfile,
    syncTournaments,
    ensureAutoSynced,
    recordLocalSet,
    removeLocalSet,
    recordStandingsSnapshot,
    clearCache,
  };
});
