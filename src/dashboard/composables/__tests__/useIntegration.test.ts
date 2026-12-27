// @vitest-environment happy-dom
import { createApp, defineComponent, nextTick, reactive } from 'vue';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { RecentTournament } from '@/types';

const { sendMessageMock, notifyErrorMock, notifySuccessMock } = vi.hoisted(() => ({
  sendMessageMock: vi.fn(),
  notifyErrorMock: vi.fn(),
  notifySuccessMock: vi.fn(),
}));

vi.mock('@/bridge/client', () => ({
  appBridge: {
    sendMessage: sendMessageMock,
  },
}));

vi.mock('@/bridge/replicants', () => ({
  integrationAuthStateReplicant: reactive({
    data: { startgg: true, challonge: false } as Record<string, boolean>,
  }),
  graphicsSettingsReplicant: reactive({ data: { locale: 'en' } }),
}));

vi.mock('../../stores/graphics-settings', () => ({
  useGraphicsSettingsStore: () => ({ defaultCountry: '' }),
}));

vi.mock('../../stores/tournament-players', () => ({
  formatTournamentSlugFallback: (slug: string) => slug,
  isTournamentOnlyPlayer: () => false,
  recordParticipations: vi.fn(),
  reloadTournamentPlayers: vi.fn(),
  promotePlayersToRoster: vi.fn(),
  tournamentPlayersRef: { value: {} },
}));

vi.mock('../useNotify', () => ({
  useNotify: () => ({
    notifyError: notifyErrorMock,
    notifySuccess: notifySuccessMock,
  }),
}));

vi.mock('../../i18n', () => ({
  t: (key: string) => key,
}));

import { integrationAuthStateReplicant } from '@/bridge/replicants';
import { useIntegration, type IntegrationHandle, type PlayersStore } from '../useIntegration';

function createDeferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

function mountIntegration(): { handle: IntegrationHandle; unmount: () => void } {
  let handle!: IntegrationHandle;
  const playersStore: PlayersStore = {
    upsertPlayer: vi.fn(),
    removePlayer: vi.fn(),
    findExistingPlayer: () => null,
    mergeIncomingPlayer: vi.fn(),
    applyImportedPlayersBatch: () => [],
  };

  const Host = defineComponent({
    setup() {
      handle = useIntegration({
        messagePrefix: 'startgg',
        providerLabel: 'start.gg',
        playersStore,
      });
      return () => null;
    },
  });

  const el = document.createElement('div');
  const app = createApp(Host);
  app.mount(el);
  return { handle, unmount: () => app.unmount() };
}

describe('useIntegration', () => {
  beforeEach(() => {
    sendMessageMock.mockReset();
    notifyErrorMock.mockReset();
    notifySuccessMock.mockReset();
    integrationAuthStateReplicant.data = { startgg: true, challonge: false };
  });

  it('does not flip back to connected when disconnected while recent tournaments are loading', async () => {
    const deferred = createDeferred<RecentTournament[]>();
    sendMessageMock.mockImplementation((channel: string) => {
      if (channel === 'startgg:fetchRecentTournaments') {
        return deferred.promise;
      }
      if (channel === 'startgg:setManualToken') {
        integrationAuthStateReplicant.data = { startgg: false, challonge: false };
        return Promise.resolve(null);
      }
      return Promise.resolve(null);
    });

    const { handle, unmount } = mountIntegration();
    expect(handle.loadingTournaments).toBe(true);

    const disconnected = await handle.setManualToken('', { silent: true });
    await nextTick();
    expect(disconnected).toBe(true);
    expect(handle.hasTokenConfigured).toBe(false);
    expect(handle.hasValidatedToken).toBe(false);
    expect(handle.loadingTournaments).toBe(false);

    // late response from the pre-disconnect request must be ignored
    deferred.resolve([
      {
        id: 1,
        name: 'Old Account Major',
        slug: 'tournament/old-major',
        startAt: 1700000000,
        endAt: 1700003600,
      },
    ]);
    await nextTick();
    await Promise.resolve();

    expect(handle.hasValidatedToken).toBe(false);
    expect(handle.recentTournaments).toEqual([]);
    expect(handle.loadingTournaments).toBe(false);
    unmount();
  });

  it('ignores late tournament load errors after disconnecting', async () => {
    const deferred = createDeferred<RecentTournament[]>();
    sendMessageMock.mockImplementation((channel: string) => {
      if (channel === 'startgg:fetchRecentTournaments') {
        return deferred.promise;
      }
      if (channel === 'startgg:setManualToken') {
        integrationAuthStateReplicant.data = { startgg: false, challonge: false };
        return Promise.resolve(null);
      }
      return Promise.resolve(null);
    });

    const { handle, unmount } = mountIntegration();
    await handle.setManualToken('', { silent: true });
    await nextTick();

    deferred.reject(new Error('401 Unauthorized'));
    await nextTick();
    await Promise.resolve();

    expect(handle.hasValidatedToken).toBe(false);
    expect(handle.connectionError).toBe('');
    expect(handle.tournamentsError).toBe('');
    expect(notifyErrorMock).not.toHaveBeenCalled();
    unmount();
  });
});
