import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue';
import { DEFAULT_TOURNAMENT_TTL_SEC } from '@/shared/constants';
import type { RecentTournament, ImportedPlayer } from '@/types';
import { t } from '../i18n';
import { extractApiErrorMessage, formatApiError, getErrorMessage } from '../util/api-errors';
import { useNotify } from './useNotify';
import { useGraphicsSettingsStore } from '../stores/graphics-settings';
import { integrationAuthStateReplicant } from '@/bridge/replicants';
import { appBridge } from '@/bridge/client';
import {
  formatTournamentSlugFallback,
  isTournamentOnlyPlayer,
  recordParticipations,
  reloadTournamentPlayers,
  promotePlayersToRoster,
  tournamentPlayersRef,
  type TournamentParticipationInput,
  type TournamentSource,
} from '../stores/tournament-players';

interface TournamentOption {
  label: string;
  value: string;
  caption: string;
}

interface OAuthSessionResponse {
  sessionId: string;
  authUrl: string;
}

interface OAuthStatusResponse {
  status: 'pending' | 'completed' | 'error' | 'expired';
  token?: string;
  error?: string;
}

export interface PlayersStore {
  players?: Record<
    string,
    {
      team?: string;
      country?: string;
      twitter?: string;
      twitch?: string;
      avatarUrl?: string;
      startggId?: string;
      challongeId?: string;
    }
  >;
  upsertPlayer: (
    id: string,
    data: Partial<Omit<ImportedPlayer, 'id'>> & { gamertag: string },
  ) => void;
  removePlayer: (id: string) => void;
  findExistingPlayer: (
    imported: Pick<ImportedPlayer, 'startggId' | 'challongeId' | 'gamertag'>,
  ) => string | null;
  mergeIncomingPlayer: (existingId: string, incoming: ImportedPlayer) => void;
  applyImportedPlayersBatch: (
    incomingPlayers: ImportedPlayer[],
  ) => Array<{ playerId: string; existed: boolean; enriched: boolean }>;
}

export interface UseIntegrationOptions {
  messagePrefix: TournamentSource;

  providerLabel: string;

  fallbackDurationSeconds?: number;

  on401Message?: string | (() => string);

  playersStore: PlayersStore;
}

export function useIntegration(options: UseIntegrationOptions) {
  const {
    messagePrefix,
    providerLabel,
    fallbackDurationSeconds = DEFAULT_TOURNAMENT_TTL_SEC,
    on401Message,
    playersStore,
  } = options;

  const graphicsSettingsStore = useGraphicsSettingsStore();
  const hasTokenConfigured = computed(() =>
    Boolean(integrationAuthStateReplicant?.data?.[messagePrefix]),
  );
  const hasValidatedToken = ref(false);
  const { notifyError, notifySuccess } = useNotify();

  const recentTournaments = ref<RecentTournament[]>([]);
  const loadingTournaments = ref(false);
  const tournamentsError = ref('');
  const connectionError = ref('');
  const selectedTournamentSlug = ref('');
  const tournamentInput = ref('');
  let recentTournamentsSeq = 0;

  watch(hasTokenConfigured, (configured) => {
    recentTournamentsSeq += 1;
    hasValidatedToken.value = false;
    connectionError.value = '';
    if (!configured) {
      loadingTournaments.value = false;
      recentTournaments.value = [];
      selectedTournamentSlug.value = '';
      tournamentInput.value = '';
      tournamentsError.value = '';
    } else {
      void loadRecentTournaments();
    }
  });

  const tournamentOptions = computed<TournamentOption[]>(() =>
    recentTournaments.value.map((t) => ({
      label: t.name,
      value: t.slug,
      caption: t.slug,
    })),
  );

  const filteredTournamentOptions = ref<TournamentOption[]>(tournamentOptions.value);

  watch(tournamentOptions, (value) => {
    filteredTournamentOptions.value = value;
  });

  const filterTournaments = (value: string, update: (cb: () => void) => void) => {
    update(() => {
      const needle = value.toLowerCase().trim();
      filteredTournamentOptions.value = needle
        ? tournamentOptions.value.filter(
            (o) =>
              o.label.toLowerCase().includes(needle) || o.caption.toLowerCase().includes(needle),
          )
        : tournamentOptions.value;
    });
  };

  const selectedTournamentOption = computed<RecentTournament | null>(
    () => recentTournaments.value.find((t) => t.slug === selectedTournamentSlug.value) ?? null,
  );

  const canImportSelectedTournament = computed(() => Boolean(selectedTournamentOption.value));

  const loadRecentTournaments = async (options?: { silentError?: boolean }): Promise<boolean> => {
    if (!hasTokenConfigured.value) {
      tournamentsError.value = t('integrationNotConfigured', { provider: providerLabel });
      connectionError.value = '';
      recentTournaments.value = [];
      return false;
    }

    const seq = ++recentTournamentsSeq;
    tournamentsError.value = '';
    connectionError.value = '';
    loadingTournaments.value = true;
    try {
      const tournaments = await appBridge.sendMessage<RecentTournament[]>(
        `${messagePrefix}:fetchRecentTournaments`,
        {},
      );
      if (isDisposed || seq !== recentTournamentsSeq || !hasTokenConfigured.value) {
        return false;
      }
      hasValidatedToken.value = true;
      recentTournaments.value = tournaments;
      if (!tournaments.length) {
        tournamentsError.value = t('integrationNoRecentTournaments');
      }
      return true;
    } catch (error) {
      if (isDisposed || seq !== recentTournamentsSeq || !hasTokenConfigured.value) {
        return false;
      }
      hasValidatedToken.value = false;
      const message = getErrorMessage(error, t('integrationLoadTournamentsFailed'));
      const resolved401 = typeof on401Message === 'function' ? on401Message() : on401Message;
      const resolvedError = formatApiError(
        resolved401 && message.includes('401') ? resolved401 : message,
      );
      tournamentsError.value = resolvedError;
      connectionError.value = resolvedError;
      if (!options?.silentError) {
        notifyError(resolvedError);
      }
      recentTournaments.value = [];
      return false;
    } finally {
      if (seq === recentTournamentsSeq) {
        loadingTournaments.value = false;
      }
    }
  };
  const players = ref<ImportedPlayer[]>([]);
  const selectedPlayerIds = ref<string[]>([]);
  const importDialogOpen = ref(false);
  const importDialogError = ref('');
  const loadingPlayers = ref(false);
  const importingTournament = ref<RecentTournament | null>(null);
  let importDialogSeq = 0;

  const openImportDialog = async (tournament: RecentTournament): Promise<void> => {
    const seq = ++importDialogSeq;
    importingTournament.value = tournament;
    importDialogOpen.value = true;
    importDialogError.value = '';
    loadingPlayers.value = true;
    selectedPlayerIds.value = [];
    selectedTournamentSlug.value = tournament.slug;
    tournamentInput.value = tournament.name;
    players.value = [];

    try {
      const importedPlayers = await appBridge.sendMessage<ImportedPlayer[]>(
        `${messagePrefix}:fetchTournamentPlayers`,
        { slug: tournament.slug },
      );
      if (seq !== importDialogSeq) return;
      const defaultCountry = graphicsSettingsStore.defaultCountry;
      const processedPlayers = importedPlayers.map((p) => ({
        ...p,
        country: p.country || defaultCountry,
      }));
      players.value = processedPlayers;
      selectedPlayerIds.value = processedPlayers.map((p) => p.id);
    } catch (error) {
      if (seq !== importDialogSeq) return;
      importDialogError.value = extractApiErrorMessage(error, t('integrationLoadPlayersFailed'));
      notifyError(importDialogError.value);
      importDialogOpen.value = false;
    } finally {
      if (seq === importDialogSeq) {
        loadingPlayers.value = false;
      }
    }
  };

  const openSelectedTournamentImportDialog = () => {
    if (selectedTournamentOption.value) {
      void openImportDialog(selectedTournamentOption.value);
    }
  };

  const toggleAllPlayers = () => {
    selectedPlayerIds.value =
      selectedPlayerIds.value.length === players.value.length ? [] : players.value.map((p) => p.id);
  };

  const applyImportedPlayers = (
    incoming: ImportedPlayer[],
    tournament:
      | (Pick<RecentTournament, 'slug'> &
          Partial<Pick<RecentTournament, 'name' | 'startAt' | 'endAt'>>)
      | null,
    asSaved: boolean,
  ): { added: number; updated: number } => {
    const fallbackEndAt =
      (tournament?.startAt ?? Math.floor(Date.now() / 1000)) + fallbackDurationSeconds;
    const expiresAt = tournament?.endAt ?? fallbackEndAt;
    const tournamentName = tournament
      ? tournament.name?.trim() || formatTournamentSlugFallback(tournament.slug)
      : '';
    const participations: TournamentParticipationInput[] = [];
    const idsToSaveToRoster: string[] = [];
    let added = 0;
    let updated = 0;

    const prepared = incoming.map((player) => ({
      ...player,
      country: player.country || graphicsSettingsStore.defaultCountry,
    }));
    const results = playersStore.applyImportedPlayersBatch(prepared);

    for (const result of results) {
      if (result.existed) {
        if (result.enriched) {
          updated += 1;
        }
        if (asSaved) {
          idsToSaveToRoster.push(result.playerId);
        }
      } else {
        added += 1;
      }

      if (tournament) {
        participations.push({
          playerId: result.playerId,
          tournamentOnly: result.existed
            ? asSaved
              ? false
              : isTournamentOnlyPlayer(result.playerId)
            : !asSaved,
          participation: {
            source: messagePrefix,
            tournamentSlug: tournament.slug,
            tournamentName,
            expiresAt,
          },
        });
      }
    }

    if (idsToSaveToRoster.length > 0) {
      promotePlayersToRoster(idsToSaveToRoster);
    }
    recordParticipations(participations);
    return { added, updated };
  };

  const importSelectedPlayers = (importOptions?: { asSaved?: boolean }) => {
    const asSaved = importOptions?.asSaved ?? false;
    const selectedIdSet = new Set(selectedPlayerIds.value);
    const selected = players.value.filter((p) => selectedIdSet.has(p.id));

    applyImportedPlayers(selected, importingTournament.value, asSaved);
    importDialogOpen.value = false;
    notifySuccess(t('integrationImportedPlayers', { count: selected.length }));
  };

  const syncAndEnrichPlayers = async (
    tournament: Pick<RecentTournament, 'slug'> &
      Partial<Pick<RecentTournament, 'name' | 'startAt' | 'endAt'>>,
    options?: { silent?: boolean },
  ): Promise<{ added: number; updated: number; total: number }> => {
    const silent = options?.silent ?? false;
    loadingPlayers.value = true;
    try {
      const importedPlayers = await appBridge.sendMessage<ImportedPlayer[]>(
        `${messagePrefix}:fetchTournamentPlayers`,
        { slug: tournament.slug },
      );

      const { added, updated } = applyImportedPlayers(importedPlayers, tournament, false);
      if (!silent) {
        notifySuccess(t('integrationAutoImportedPlayers', { count: importedPlayers.length }));
      }
      return { added, updated, total: importedPlayers.length };
    } catch (error) {
      if (!silent) {
        notifyError(getErrorMessage(error, t('integrationAutoImportFailed')));
      }
      throw error;
    } finally {
      loadingPlayers.value = false;
    }
  };

  const autoImportAllPlayers = async (tournament: RecentTournament): Promise<void> => {
    try {
      await syncAndEnrichPlayers(tournament, { silent: false });
    } catch {
      // error toast already shown by syncAndEnrichPlayers
    }
  };

  const tournamentPlayers = tournamentPlayersRef;
  const oauthLoading = ref(false);
  const oauthSessionId = ref('');
  let oauthPollingTimer: ReturnType<typeof setInterval> | null = null;

  const stopPolling = () => {
    if (oauthPollingTimer) {
      clearInterval(oauthPollingTimer);
      oauthPollingTimer = null;
    }
  };

  let isCheckingOAuth = false;

  const checkOAuthStatus = async () => {
    const activeSessionId = oauthSessionId.value;
    if (!activeSessionId || isCheckingOAuth) return;

    isCheckingOAuth = true;
    try {
      const status = await appBridge.sendMessage<OAuthStatusResponse>(
        `${messagePrefix}:getOAuthSessionStatus`,
        { sessionId: activeSessionId },
      );
      if (oauthSessionId.value !== activeSessionId) return;

      if (status.status === 'completed') {
        oauthLoading.value = false;
        stopPolling();
        oauthSessionId.value = '';
        tournamentsError.value = '';
        notifySuccess(t('integrationConnectedProvider', { provider: providerLabel }));
        await loadRecentTournaments();
        return;
      }

      if (status.status === 'error' || status.status === 'expired') {
        oauthLoading.value = false;
        stopPolling();
        oauthSessionId.value = '';
        tournamentsError.value =
          status.error ?? t('integrationOAuthFailed', { provider: providerLabel });
        notifyError(tournamentsError.value);
      }
    } catch (error) {
      if (oauthSessionId.value !== activeSessionId) return;
      oauthLoading.value = false;
      stopPolling();
      oauthSessionId.value = '';
      tournamentsError.value = getErrorMessage(
        error,
        t('integrationOAuthVerifyFailed', { provider: providerLabel }),
      );
      notifyError(tournamentsError.value);
    } finally {
      isCheckingOAuth = false;
    }
  };

  let isDisposed = false;

  const connectWithOAuth = async () => {
    oauthLoading.value = true;
    tournamentsError.value = '';
    stopPolling();

    try {
      const session = await appBridge.sendMessage<OAuthSessionResponse>(
        `${messagePrefix}:createOAuthSession`,
        {},
      );
      if (isDisposed) return;

      oauthSessionId.value = session.sessionId;
      window.open(session.authUrl, '_blank', 'noopener,noreferrer');

      stopPolling();
      oauthPollingTimer = setInterval(() => {
        void checkOAuthStatus();
      }, 1500);
    } catch (error) {
      if (isDisposed) return;
      oauthLoading.value = false;
      tournamentsError.value = getErrorMessage(
        error,
        t('integrationOAuthInitFailed', { provider: providerLabel }),
      );
      notifyError(tournamentsError.value);
    }
  };

  const setManualToken = async (
    manualToken: string,
    options?: { silent?: boolean },
  ): Promise<boolean> => {
    try {
      await appBridge.sendMessage(`${messagePrefix}:setManualToken`, { token: manualToken });
      if (!manualToken.trim()) {
        recentTournamentsSeq += 1;
        hasValidatedToken.value = false;
        loadingTournaments.value = false;
        recentTournaments.value = [];
        tournamentsError.value = '';
        connectionError.value = '';
      }
      if (!options?.silent) {
        notifySuccess(t('integrationTokenSavedProvider', { provider: providerLabel }));
      }
      return true;
    } catch (err) {
      console.warn(`[useIntegration] setManualToken failed for ${messagePrefix}:`, err);
      if (!options?.silent) {
        notifyError(t('integrationTokenSaveFailedProvider', { provider: providerLabel }));
      }
      return false;
    }
  };

  onMounted(() => {
    reloadTournamentPlayers();
    if (hasTokenConfigured.value) {
      void loadRecentTournaments();
    }
  });

  onBeforeUnmount(() => {
    isDisposed = true;
    stopPolling();
  });

  return reactive({
    hasTokenConfigured,
    hasValidatedToken,
    recentTournaments,
    loadingTournaments,
    tournamentsError,
    connectionError,
    selectedTournamentSlug,
    tournamentInput,
    tournamentOptions,
    filteredTournamentOptions,
    selectedTournamentOption,
    canImportSelectedTournament,
    filterTournaments,
    loadRecentTournaments,
    players,
    selectedPlayerIds,
    importDialogOpen,
    importDialogError,
    loadingPlayers,
    importingTournament,
    openImportDialog,
    openSelectedTournamentImportDialog,
    importSelectedPlayers,
    autoImportAllPlayers,
    syncAndEnrichPlayers,
    toggleAllPlayers,
    tournamentPlayers,
    playerExistenceMap: computed(() => {
      const map = new Map<string, string | null>();
      for (const p of players.value) {
        map.set(p.id, playersStore.findExistingPlayer(p));
      }
      return map;
    }),
    oauthLoading,
    connectWithOAuth,
    setManualToken,
  });
}

export type IntegrationHandle = ReturnType<typeof useIntegration>;

export function useProviderIntegrations(playersStore: PlayersStore) {
  const startgg = useIntegration({
    messagePrefix: 'startgg',
    providerLabel: 'start.gg',
    playersStore,
  });

  const challonge = useIntegration({
    messagePrefix: 'challonge',
    providerLabel: 'Challonge',
    on401Message: () => t('settingsChallongeRejectedToken'),
    playersStore,
  });

  return { startgg, challonge };
}
