import { defineStore } from 'pinia';
import { computed, ref, watch } from 'vue';
import { useNotify } from '../composables/useNotify';
import { t } from '../i18n';
import { attachedBracketReplicant } from '@/bridge/replicants';
import { appBridge } from '@/bridge/client';
import { LS_KEYS } from '@/shared/constants';
import { readBooleanStorage, writeBooleanStorage, writeJsonStorage } from '@/shared/storage';
import { playQueueChime } from '../util/sound-alert';

import type {
  BracketEvent,
  BracketPhase,
  BracketPhaseGroup,
  BracketSet,
  StreamQueueItem,
  BracketStanding,
  ImportedPlayer,
  TournamentStation,
  ChallongeTournamentDetails,
  StartGGTournamentDetails,
  TournamentStreamOption,
  PhaseSeedEntry,
  UpdateSeedMappingInput,
} from '@/types';
import { readStorageSnapshot, syncStateWithReplicant } from './store-sync';
import { debounce } from 'quasar';
import {
  resolveMatchFormat,
  type MatchFormatPreference,
  type ResolvedMatchFormat,
} from '../util/match-format';
import { usePlayerHistoryStore } from './player-history';
import { useScoreboardStore } from './scoreboard';
import { extractApiErrorMessage, getErrorMessage } from '../util/api-errors';
import {
  AUTO_SYNC_INTERVAL_MS,
  MAX_REPORT_HISTORY_ENTRIES,
  STATION_FILTER_ALL,
  STATION_FILTER_STREAM,
  buildScoresCsvFromMatch,
  collectPlayableIds,
  collectStreamQueueIds,
  formatReportHistoryScore,
  normalizeAttachedBracket,
  persistStorageValue,
  readNullableNumber,
  readNumberPreference,
  readSavedTournaments,
  readObjectStorage,
  readStringPreference,
  sortAndTrimSavedTournaments,
  type AttachedBracket,
  type ReportHistoryEntry,
  type ReportHistoryPlayer,
  type RunActionOptions,
  type SavedTournamentEntry,
} from './bracket/storage';
import { createChallongeBracketActions } from './bracket/challonge-actions';

export { STATION_FILTER_ALL, STATION_FILTER_STREAM, formatReportHistoryScore };
export type { ReportHistoryEntry, ReportHistoryPlayer, SavedTournamentEntry };

export const useBracketStore = defineStore('bracket', () => {
  const { notifyError, notifyInfo, notifySuccess, notifyWarning } = useNotify();
  const provider = ref<'startgg' | 'challonge' | null>(null);

  const startggTournamentSlug = ref('');
  const startggEventId = ref('');
  const startggPhaseId = ref('');
  const startggGroupId = ref('');

  const challongeTournamentSlug = ref('');

  const events = ref<BracketEvent[]>([]);
  const phases = ref<BracketPhase[]>([]);
  const groups = ref<BracketPhaseGroup[]>([]);
  const matches = ref<BracketSet[]>([]);

  const activeMatchId = ref<string | null>(null);
  const activeMatchSnapshot = ref<BracketSet | null>(null);
  const loading = ref(false);
  const isAutoSyncing = ref(false);
  const error = ref<string | null>(null);
  const reportDialogTrigger = ref(0);

  const autoMarkInProgress = ref<boolean>(readBooleanStorage(LS_KEYS.AUTO_MARK_IN_PROGRESS, true));
  watch(autoMarkInProgress, (val) => writeBooleanStorage(LS_KEYS.AUTO_MARK_IN_PROGRESS, val));

  const autoSyncEnabled = ref<boolean>(readBooleanStorage(LS_KEYS.AUTO_SYNC_ENABLED, false));
  watch(autoSyncEnabled, (val) => writeBooleanStorage(LS_KEYS.AUTO_SYNC_ENABLED, val));

  const activeMatchStartedAt = ref<number | null>(
    readNullableNumber(LS_KEYS.ACTIVE_MATCH_STARTED_AT),
  );
  const matchTimerWarningMinutes = ref<number>(
    readNumberPreference(LS_KEYS.MATCH_TIMER_WARNING_MINUTES, 10),
  );
  watch(matchTimerWarningMinutes, (val) => {
    const normalized = Number.isFinite(val) ? Math.max(0, Math.min(180, Math.floor(val))) : 10;
    if (normalized !== val) matchTimerWarningMinutes.value = normalized;
    persistStorageValue(LS_KEYS.MATCH_TIMER_WARNING_MINUTES, String(normalized));
  });

  const queueAlertsEnabled = ref<boolean>(readBooleanStorage(LS_KEYS.QUEUE_ALERTS_ENABLED, true));
  watch(queueAlertsEnabled, (val) => writeBooleanStorage(LS_KEYS.QUEUE_ALERTS_ENABLED, val));

  const queueSoundEnabled = ref<boolean>(readBooleanStorage(LS_KEYS.QUEUE_SOUND_ENABLED, false));
  watch(queueSoundEnabled, (val) => writeBooleanStorage(LS_KEYS.QUEUE_SOUND_ENABLED, val));

  const newStreamQueueSetIds = ref<string[]>([]);
  const newPlayableMatchIds = ref<string[]>([]);
  let knownPlayableIds: Set<string> | null = null;
  let knownStreamQueueIds: Set<string> | null = null;

  const allReportHistory = ref<Record<string, ReportHistoryEntry[]>>(
    readObjectStorage(LS_KEYS.REPORT_HISTORY_BY_TOURNAMENT, {}),
  );
  const allStationAssignments = ref<Record<string, Record<string, string>>>(
    readObjectStorage(LS_KEYS.STATION_ASSIGNMENTS_BY_TOURNAMENT, {}),
  );
  const allMatchFormatPrefs = ref<Record<string, MatchFormatPreference>>(
    readObjectStorage(LS_KEYS.MATCH_FORMAT_BY_TOURNAMENT, {}),
  );
  const savedTournaments = ref<SavedTournamentEntry[]>(readSavedTournaments());
  const selectedStationFilter = ref<string>(
    readStringPreference(LS_KEYS.SELECTED_STATION_FILTER, STATION_FILTER_ALL),
  );
  watch(selectedStationFilter, (val) =>
    persistStorageValue(LS_KEYS.SELECTED_STATION_FILTER, val || STATION_FILTER_ALL),
  );

  const requestOpenActiveMatchReport = () => {
    reportDialogTrigger.value += 1;
  };

  const consumePendingActiveMatchReport = (): boolean => {
    if (reportDialogTrigger.value <= 0) return false;
    reportDialogTrigger.value = 0;
    return true;
  };

  const clearNewMatchHighlight = (matchId: string) => {
    if (newStreamQueueSetIds.value.includes(matchId)) {
      newStreamQueueSetIds.value = newStreamQueueSetIds.value.filter((id) => id !== matchId);
    }
    if (newPlayableMatchIds.value.includes(matchId)) {
      newPlayableMatchIds.value = newPlayableMatchIds.value.filter((id) => id !== matchId);
    }
  };

  const markQueueUpdatesSeen = (scope: 'stream' | 'playable' | 'all' = 'all') => {
    if (scope === 'stream' || scope === 'all') {
      newStreamQueueSetIds.value = [];
    }
    if (scope === 'playable' || scope === 'all') {
      newPlayableMatchIds.value = [];
    }
  };

  const activeMatch = computed<BracketSet | null>(() => {
    if (!activeMatchId.value) return null;
    const fromMatches = matches.value.find((m) => m.id === activeMatchId.value);
    if (fromMatches) return fromMatches;
    if (activeMatchSnapshot.value?.id === activeMatchId.value) {
      return activeMatchSnapshot.value;
    }
    return null;
  });

  const setActiveMatch = (match: BracketSet | null) => {
    if (!match) {
      activeMatchId.value = null;
      activeMatchSnapshot.value = null;
      activeMatchStartedAt.value = null;
      persistStorageValue(LS_KEYS.ACTIVE_MATCH_STARTED_AT, null);
      return;
    }

    const isSameMatch = activeMatchId.value === match.id;
    activeMatchId.value = match.id;
    activeMatchSnapshot.value = { ...match };
    if (!isSameMatch || !activeMatchStartedAt.value) {
      const now = Date.now();
      activeMatchStartedAt.value = now;
      persistStorageValue(LS_KEYS.ACTIVE_MATCH_STARTED_AT, String(now));
    }
    clearNewMatchHighlight(match.id);
  };

  const streamQueue = ref<StreamQueueItem[]>([]);
  const loadingStreamQueue = ref(false);

  const standings = ref<BracketStanding[]>([]);
  const loadingStandings = ref(false);
  const tournamentStations = ref<TournamentStation[]>([]);

  const challongeDetails = ref<ChallongeTournamentDetails | null>(null);
  const startggDetails = ref<StartGGTournamentDetails | null>(null);
  const loadingDetails = ref(false);
  const phaseSeeds = ref<PhaseSeedEntry[]>([]);
  const loadingPhaseSeeds = ref(false);
  const challongeParticipants = ref<ImportedPlayer[]>([]);
  const loadingParticipants = ref(false);

  const tournamentStreams = computed<TournamentStreamOption[]>(() => {
    const fromDetails = startggDetails.value?.streams ?? [];
    if (fromDetails.length > 0) return fromDetails;
    const seen = new Map<string, TournamentStreamOption>();
    for (const item of streamQueue.value) {
      if (item.stream?.id && item.stream?.streamName && !seen.has(item.stream.id)) {
        seen.set(item.stream.id, item.stream);
      }
    }
    return Array.from(seen.values());
  });

  const attached = ref<AttachedBracket>({
    provider: null,
    tournamentSlug: null,
    startggEventId: null,
    startggPhaseId: null,
    startggGroupId: null,
    activeMatchId: null,
  });

  const attachedSnapshot = readStorageSnapshot(LS_KEYS.ATTACHED_BRACKET, normalizeAttachedBracket);
  if (attachedSnapshot) {
    attached.value = attachedSnapshot;
  }

  syncStateWithReplicant(
    attached,
    attachedBracketReplicant,
    normalizeAttachedBracket,
    LS_KEYS.ATTACHED_BRACKET,
  );

  const pinnedTournamentName = computed(() => {
    const prov = attached.value.provider;
    const slug = attached.value.tournamentSlug;
    if (!prov || !slug) return '';
    if (
      prov === 'challonge' &&
      challongeDetails.value?.slug === slug &&
      challongeDetails.value.name
    ) {
      return challongeDetails.value.name;
    }
    if (prov === 'startgg' && startggDetails.value?.slug === slug && startggDetails.value.name) {
      return startggDetails.value.name;
    }
    const saved = savedTournaments.value.find(
      (entry) => entry.provider === prov && entry.slug === slug,
    );
    return saved?.name || slug;
  });

  const pinnedTournamentUrl = computed(() => {
    const prov = attached.value.provider;
    const slug = attached.value.tournamentSlug;
    if (!prov || !slug) return '';
    if (prov === 'challonge') {
      return challongeDetails.value?.fullChallongeUrl || `https://challonge.com/${slug}`;
    }
    if (startggDetails.value?.url) return startggDetails.value.url;
    const normalized = slug.startsWith('tournament/') ? slug : `tournament/${slug}`;
    return `https://www.start.gg/${normalized}`;
  });

  const currentTournamentSlug = computed(
    () =>
      attached.value.tournamentSlug ||
      startggTournamentSlug.value ||
      challongeTournamentSlug.value ||
      '',
  );

  const currentTournamentKey = computed(() => {
    const prov = provider.value || attached.value.provider || 'local';
    return `${prov}:${currentTournamentSlug.value || 'default'}`;
  });

  const currentMatchFormatKey = computed(() => {
    const eventId = startggEventId.value || attached.value.startggEventId || '';
    return eventId ? `${currentTournamentKey.value}:${eventId}` : currentTournamentKey.value;
  });

  const matchFormatPreference = computed<MatchFormatPreference>(
    () => allMatchFormatPrefs.value[currentMatchFormatKey.value] ?? 'auto',
  );

  const setTournamentMatchFormat = (pref: MatchFormatPreference) => {
    const key = currentMatchFormatKey.value;
    allMatchFormatPrefs.value = {
      ...allMatchFormatPrefs.value,
      [key]: pref,
    };
    writeJsonStorage(LS_KEYS.MATCH_FORMAT_BY_TOURNAMENT, allMatchFormatPrefs.value);
  };

  const getMatchFormat = (
    match:
      | Pick<BracketSet, 'fullRoundText' | 'identifier'>
      | { fullRoundText?: string | null }
      | null
      | undefined,
  ): ResolvedMatchFormat => resolveMatchFormat(match, matchFormatPreference.value);

  const activeMatchFormat = computed<ResolvedMatchFormat>(() => getMatchFormat(activeMatch.value));

  const reportHistory = computed<ReportHistoryEntry[]>(
    () => allReportHistory.value[currentTournamentKey.value] ?? [],
  );

  // include remote completed matches so TOs can undo/edit results reported outside Scoreko
  const combinedReportHistory = computed<ReportHistoryEntry[]>(() => {
    const prov = provider.value || attached.value.provider;
    const slug = currentTournamentSlug.value;
    const remoteById = new Map<string, BracketSet>();
    for (const m of matches.value) {
      remoteById.set(m.id, m);
    }

    const merged: ReportHistoryEntry[] = [];
    const seenMatchIds = new Set<string>();

    for (const local of reportHistory.value) {
      const remote = remoteById.get(local.matchId);
      if (remote && remote.state !== 'completed') {
        continue;
      }
      seenMatchIds.add(local.matchId);
      if (remote && remote.state === 'completed') {
        const remoteCsv = buildScoresCsvFromMatch(remote);
        merged.push({
          ...local,
          source: 'local',
          fullRoundText: remote.fullRoundText || local.fullRoundText,
          winnerId: remote.winnerId || local.winnerId,
          scoresCsv: remoteCsv || local.scoresCsv,
          player1: remote.player1
            ? {
                id: remote.player1.id,
                gamertag: remote.player1.gamertag,
                team: remote.player1.team,
              }
            : local.player1,
          player2: remote.player2
            ? {
                id: remote.player2.id,
                gamertag: remote.player2.gamertag,
                team: remote.player2.team,
              }
            : local.player2,
        });
      } else {
        merged.push({ ...local, source: 'local' });
      }
    }

    if (prov) {
      for (const m of matches.value) {
        if (m.state !== 'completed' || !m.winnerId || seenMatchIds.has(m.id)) {
          continue;
        }
        merged.push({
          id: `remote:${m.id}`,
          tournamentSlug: slug,
          provider: prov,
          matchId: m.id,
          fullRoundText: m.fullRoundText || '',
          player1: m.player1
            ? { id: m.player1.id, gamertag: m.player1.gamertag, team: m.player1.team }
            : null,
          player2: m.player2
            ? { id: m.player2.id, gamertag: m.player2.gamertag, team: m.player2.team }
            : null,
          winnerId: m.winnerId,
          scoresCsv: buildScoresCsvFromMatch(m),
          reportedAt: m.completedAt ? m.completedAt * 1000 : 0,
          source: 'remote',
        });
      }
    }

    return merged.sort((a, b) => b.reportedAt - a.reportedAt);
  });

  const stationAssignments = computed<Record<string, string>>(
    () => allStationAssignments.value[currentTournamentKey.value] ?? {},
  );

  const streamQueueLookup = computed(() => {
    const streamMap = new Map<string, string>();
    const stationMap = new Map<string, string>();
    for (const item of streamQueue.value) {
      const sName = item.stream?.streamName?.trim() || '';
      for (const set of item.sets ?? []) {
        if (!set.id) continue;
        if (sName && !streamMap.has(set.id)) streamMap.set(set.id, sName);
        if (set.stationName && !stationMap.has(set.id)) stationMap.set(set.id, set.stationName);
      }
    }
    return { streamMap, stationMap };
  });

  const getMatchStationAndStream = (
    match: Pick<BracketSet, 'id' | 'stationName' | 'streamName'>,
  ): { stationName?: string; streamName?: string } => {
    const manualStation = stationAssignments.value[match.id];
    const stationName =
      manualStation ||
      match.stationName ||
      streamQueueLookup.value.stationMap.get(match.id) ||
      undefined;
    const streamName =
      match.streamName || streamQueueLookup.value.streamMap.get(match.id) || undefined;
    return { stationName, streamName };
  };

  const availableStationFilters = computed<string[]>(() => {
    const names = new Set<string>();
    for (const val of Object.values(stationAssignments.value)) {
      if (val.trim()) names.add(val.trim());
    }
    for (const m of matches.value) {
      const { stationName, streamName } = getMatchStationAndStream(m);
      if (stationName) names.add(stationName);
      if (streamName) names.add(streamName);
    }
    for (const item of streamQueue.value) {
      const sName = item.stream?.streamName?.trim();
      if (sName) names.add(sName);
      for (const set of item.sets ?? []) {
        if (set.stationName?.trim()) names.add(set.stationName.trim());
      }
    }
    return Array.from(names).sort((a, b) =>
      a.localeCompare(b, undefined, { numeric: true, sensitivity: 'base' }),
    );
  });

  const stationMenuPresets = computed<string[]>(() => {
    const remoteNames = tournamentStations.value.map((s) => s.name);
    const activeProvider = provider.value || attached.value.provider;
    const isStartggWithRemote = activeProvider === 'startgg' && remoteNames.length > 0;
    const base = isStartggWithRemote
      ? []
      : ['Main Stream', 'Setup 1', 'Setup 2', 'Setup 3', 'Setup 4'];
    return Array.from(new Set([...remoteNames, ...base, ...availableStationFilters.value]));
  });

  const setLocalStationOverride = (matchId: string, stationName: string | null) => {
    const key = currentTournamentKey.value;
    const current = { ...(allStationAssignments.value[key] ?? {}) };
    const trimmed = stationName?.trim() ?? '';
    if (trimmed) {
      current[matchId] = trimmed;
    } else {
      delete current[matchId];
    }
    allStationAssignments.value = {
      ...allStationAssignments.value,
      [key]: current,
    };
    writeJsonStorage(LS_KEYS.STATION_ASSIGNMENTS_BY_TOURNAMENT, allStationAssignments.value);
  };

  const applyRemoteStationToMatch = (matchId: string, stationName?: string) => {
    const target = matches.value.find((m) => m.id === matchId);
    if (target) {
      target.stationName = stationName;
    }
    if (activeMatchSnapshot.value?.id === matchId) {
      activeMatchSnapshot.value.stationName = stationName;
    }
    for (const item of streamQueue.value) {
      for (const sqSet of item.sets ?? []) {
        if (sqSet.id === matchId) {
          sqSet.stationName = stationName;
        }
      }
    }
  };

  let contextGen = 0;
  let stationsFetchSeq = 0;
  let eventsFetchSeq = 0;
  let phasesFetchSeq = 0;
  let groupsFetchSeq = 0;
  let setsFetchSeq = 0;
  let streamQueueFetchSeq = 0;
  let standingsFetchSeq = 0;
  let detailsFetchSeq = 0;
  let phaseSeedsFetchSeq = 0;
  let participantsFetchSeq = 0;
  let bracketSwitchSeq = 0;

  const fetchTournamentStations = async (options?: {
    silent?: boolean;
    provider?: 'startgg' | 'challonge';
    slug?: string;
  }): Promise<TournamentStation[]> => {
    const prov = options?.provider || provider.value || attached.value.provider;
    const slug =
      options?.slug ||
      (prov === 'startgg'
        ? startggTournamentSlug.value || attached.value.tournamentSlug
        : challongeTournamentSlug.value || attached.value.tournamentSlug);

    if (!prov || !slug) {
      tournamentStations.value = [];
      return [];
    }

    const ctx = contextGen;
    const seq = ++stationsFetchSeq;
    try {
      const method = prov === 'challonge' ? 'challonge:fetchStations' : 'startgg:fetchStations';
      const fetched: TournamentStation[] = await appBridge.sendMessage(method, { slug });
      if (ctx !== contextGen || seq !== stationsFetchSeq) {
        return tournamentStations.value;
      }
      tournamentStations.value = Array.isArray(fetched) ? fetched : [];
      return tournamentStations.value;
    } catch (e) {
      if (ctx !== contextGen || seq !== stationsFetchSeq) {
        return tournamentStations.value;
      }
      if (!options?.silent) {
        notifyError(getErrorMessage(e, String(e)));
      }
      return tournamentStations.value;
    }
  };

  const findMatchingStartggStation = (
    stations: TournamentStation[],
    rawInput: string,
  ): TournamentStation | undefined => {
    const trimmed = rawInput.trim();
    if (!trimmed) return undefined;
    const lower = trimmed.toLowerCase();
    const byName = stations.find((s) => s.name.trim().toLowerCase() === lower);
    if (byName) return byName;

    const numMatch = trimmed.match(/^(?:station\s*)?(\d+)$/i);
    if (numMatch) {
      const targetNum = Number(numMatch[1]);
      return stations.find((s) => s.number === targetNum);
    }
    return undefined;
  };

  const setMatchStation = async (matchId: string, stationName: string | null) => {
    const trimmed = stationName?.trim() ?? '';
    const activeProvider = provider.value || attached.value.provider;

    if (activeProvider === 'challonge') {
      const slug = challongeTournamentSlug.value || attached.value.tournamentSlug;
      if (!slug) {
        setLocalStationOverride(matchId, trimmed || null);
        return;
      }

      try {
        const updatedStations: TournamentStation[] = await appBridge.sendMessage(
          'challonge:assignStation',
          {
            slug,
            matchId,
            stationName: trimmed || null,
          },
        );
        tournamentStations.value = Array.isArray(updatedStations)
          ? updatedStations
          : tournamentStations.value;

        const stationByMatch = new Map<string, string>();
        for (const st of tournamentStations.value) {
          if (st.matchId) {
            stationByMatch.set(st.matchId, st.name);
          }
        }
        for (const m of matches.value) {
          if (m.id === matchId || m.stationName || stationByMatch.has(m.id)) {
            m.stationName = stationByMatch.get(m.id);
          }
        }
        if (activeMatchSnapshot.value) {
          activeMatchSnapshot.value.stationName = stationByMatch.get(activeMatchSnapshot.value.id);
        }
        // drop any local override so we show what Challonge actually has
        setLocalStationOverride(matchId, null);
        notifySuccess(
          trimmed
            ? t('stationAssignSuccess', { station: stationByMatch.get(matchId) || trimmed })
            : t('stationClearSuccess'),
        );
        debouncedFetchChallongeMatches(slug);
      } catch (e) {
        notifyError(getErrorMessage(e, t('stationAssignFailed')));
      }
      return;
    }

    if (activeProvider === 'startgg') {
      const slug = startggTournamentSlug.value || attached.value.tournamentSlug;
      if (!trimmed) {
        const matchObj = findMatchById(matchId);
        const hadRemoteStation = Boolean(
          matchObj?.stationName || streamQueueLookup.value.stationMap.get(matchId),
        );
        setLocalStationOverride(matchId, null);
        if (hadRemoteStation) {
          notifyInfo(t('stationStartggClearUnsupported'));
        } else {
          notifySuccess(t('stationClearSuccess'));
        }
        return;
      }

      let stations = tournamentStations.value;
      if (stations.length === 0 && slug) {
        stations = await fetchTournamentStations({ silent: true, provider: 'startgg', slug });
      }

      const matched = findMatchingStartggStation(stations, trimmed);
      if (!matched) {
        setLocalStationOverride(matchId, trimmed);
        notifyWarning(t('stationStartggNotFoundLocal', { station: trimmed }));
        return;
      }

      try {
        await appBridge.sendMessage('startgg:assignStation', {
          setId: matchId,
          stationId: matched.id,
        });
        applyRemoteStationToMatch(matchId, matched.name);
        setLocalStationOverride(matchId, null);
        notifySuccess(t('stationAssignSuccess', { station: matched.name }));
        if (startggGroupId.value) {
          debouncedFetchStartggSets(startggGroupId.value);
        }
        if (slug) {
          void fetchStartggStreamQueue(slug, { silent: true });
        }
      } catch (e) {
        notifyError(getErrorMessage(e, t('stationAssignFailed')));
      }
      return;
    }

    setLocalStationOverride(matchId, trimmed || null);
  };

  const findMatchById = (matchId: string): BracketSet | null => {
    const fromMatches = matches.value.find((m) => m.id === matchId);
    if (fromMatches) return fromMatches;
    if (activeMatchSnapshot.value?.id === matchId) return activeMatchSnapshot.value;
    for (const item of streamQueue.value) {
      const sqSet = item.sets?.find((s) => s.id === matchId);
      if (sqSet) {
        return {
          id: sqSet.id,
          fullRoundText: sqSet.fullRoundText,
          round: 0,
          player1: sqSet.player1,
          player2: sqSet.player2,
          state: 'pending',
          identifier: sqSet.identifier,
          stationName: sqSet.stationName,
          streamName: item.stream?.streamName,
        };
      }
    }
    return null;
  };

  const recordReportHistory = (
    match: BracketSet | null,
    matchId: string,
    winnerId: string,
    scoresCsv?: string,
  ) => {
    const key = currentTournamentKey.value;
    const prov = provider.value || attached.value.provider || 'startgg';
    const existingList = allReportHistory.value[key] ?? [];
    const entry: ReportHistoryEntry = {
      id: `${matchId}:${Date.now()}`,
      tournamentSlug: currentTournamentSlug.value,
      provider: prov,
      matchId,
      fullRoundText: match?.fullRoundText || '',
      player1: match?.player1
        ? { id: match.player1.id, gamertag: match.player1.gamertag, team: match.player1.team }
        : null,
      player2: match?.player2
        ? { id: match.player2.id, gamertag: match.player2.gamertag, team: match.player2.team }
        : null,
      winnerId,
      scoresCsv: scoresCsv || '',
      reportedAt: Date.now(),
    };
    const filtered = existingList.filter((item) => item.matchId !== matchId);
    const updated = [entry, ...filtered].slice(0, MAX_REPORT_HISTORY_ENTRIES);
    allReportHistory.value = {
      ...allReportHistory.value,
      [key]: updated,
    };
    writeJsonStorage(LS_KEYS.REPORT_HISTORY_BY_TOURNAMENT, allReportHistory.value);
  };

  const removeReportHistoryEntry = (entryId: string, matchId?: string) => {
    const key = currentTournamentKey.value;
    const existingList = allReportHistory.value[key] ?? [];
    allReportHistory.value = {
      ...allReportHistory.value,
      [key]: existingList.filter(
        (item) => item.id !== entryId && (matchId ? item.matchId !== matchId : true),
      ),
    };
    writeJsonStorage(LS_KEYS.REPORT_HISTORY_BY_TOURNAMENT, allReportHistory.value);
  };

  let syncAddedMatchIds: Set<string> | null = null;

  const checkPlayableUpdates = (list: BracketSet[], silent: boolean) => {
    const nextIds = collectPlayableIds(list);
    if (!silent || knownPlayableIds === null) {
      knownPlayableIds = nextIds;
      newPlayableMatchIds.value = newPlayableMatchIds.value.filter((id) => nextIds.has(id));
      return;
    }

    const added: string[] = [];
    for (const id of nextIds) {
      if (!knownPlayableIds.has(id) && id !== activeMatchId.value) {
        added.push(id);
        syncAddedMatchIds?.add(id);
      }
    }
    knownPlayableIds = nextIds;
    const merged = new Set(newPlayableMatchIds.value.filter((id) => nextIds.has(id)));
    for (const id of added) merged.add(id);
    newPlayableMatchIds.value = Array.from(merged);
  };

  const checkStreamQueueUpdates = (queue: StreamQueueItem[], silent: boolean) => {
    const nextIds = collectStreamQueueIds(queue);
    if (!silent || knownStreamQueueIds === null) {
      knownStreamQueueIds = nextIds;
      newStreamQueueSetIds.value = newStreamQueueSetIds.value.filter((id) => nextIds.has(id));
      return;
    }

    const added: string[] = [];
    for (const id of nextIds) {
      if (!knownStreamQueueIds.has(id) && id !== activeMatchId.value) {
        added.push(id);
        syncAddedMatchIds?.add(id);
      }
    }
    knownStreamQueueIds = nextIds;
    const merged = new Set(newStreamQueueSetIds.value.filter((id) => nextIds.has(id)));
    for (const id of added) merged.add(id);
    newStreamQueueSetIds.value = Array.from(merged);
  };

  let syncTickHadError = false;

  const runBracketAction = async <T>(
    task: () => Promise<T>,
    options: RunActionOptions,
  ): Promise<T | null> => {
    const silent = options.silent ?? false;
    if (!silent) {
      if (options.loadingRef) options.loadingRef.value = true;
      if (options.setGlobalError) error.value = null;
    }
    try {
      return await task();
    } catch (err) {
      if (silent && isAutoSyncing.value) {
        syncTickHadError = true;
      }
      if (!silent) {
        const msg = extractApiErrorMessage(err, options.errorFallback);
        if (options.setGlobalError) error.value = msg;
        notifyError(msg);
      }
      return null;
    } finally {
      if (!silent && options.loadingRef) {
        options.loadingRef.value = false;
      }
    }
  };

  const fetchStartggEvents = async (slug: string) => {
    const ctx = contextGen;
    const seq = ++eventsFetchSeq;
    await runBracketAction(
      async () => {
        const fetched: BracketEvent[] = await appBridge.sendMessage('startgg:fetchEvents', {
          slug,
        });
        if (ctx !== contextGen || seq !== eventsFetchSeq) return;
        events.value = fetched;
        startggTournamentSlug.value = slug;
        startggEventId.value = '';
        startggPhaseId.value = '';
        startggGroupId.value = '';
        phases.value = [];
        groups.value = [];
        matches.value = [];
        void fetchTournamentStations({ silent: true, provider: 'startgg', slug });
        void fetchStartggTournamentDetails(slug, { silent: true });

        if (events.value.length === 1 && events.value[0]?.id) {
          await fetchStartggPhases(String(events.value[0].id));
        }
      },
      {
        loadingRef: loading,
        setGlobalError: true,
        errorFallback: t('bracketFetchStartggEventsFailed'),
      },
    );
  };

  const fetchStartggPhases = async (eventId: string, options?: { autoSelectFirst?: boolean }) => {
    const ctx = contextGen;
    const seq = ++phasesFetchSeq;
    await runBracketAction(
      async () => {
        const fetched: BracketPhase[] = await appBridge.sendMessage('startgg:fetchPhases', {
          eventId,
        });
        if (ctx !== contextGen || seq !== phasesFetchSeq) return;
        phases.value = fetched;
        startggEventId.value = eventId;
        startggPhaseId.value = '';
        startggGroupId.value = '';
        groups.value = [];
        matches.value = [];

        if ((phases.value.length === 1 || options?.autoSelectFirst) && phases.value[0]?.id) {
          await fetchStartggGroups(String(phases.value[0].id), options);
        }
      },
      {
        loadingRef: loading,
        setGlobalError: true,
        errorFallback: t('bracketFetchStartggPhasesFailed'),
      },
    );
  };

  const fetchStartggGroups = async (phaseId: string, options?: { autoSelectFirst?: boolean }) => {
    const ctx = contextGen;
    const seq = ++groupsFetchSeq;
    await runBracketAction(
      async () => {
        const fetched: BracketPhaseGroup[] = await appBridge.sendMessage('startgg:fetchGroups', {
          phaseId,
        });
        if (ctx !== contextGen || seq !== groupsFetchSeq) return;
        groups.value = fetched;
        startggPhaseId.value = phaseId;
        startggGroupId.value = '';
        matches.value = [];

        if ((groups.value.length === 1 || options?.autoSelectFirst) && groups.value[0]?.id) {
          await fetchStartggSets(String(groups.value[0].id));
        }
      },
      {
        loadingRef: loading,
        setGlobalError: true,
        errorFallback: t('bracketFetchStartggGroupsFailed'),
      },
    );
  };

  const fetchStartggSets = async (groupId: string, options?: { silent?: boolean }) => {
    const silent = options?.silent ?? false;
    const ctx = contextGen;
    const seq = ++setsFetchSeq;
    await runBracketAction(
      async () => {
        const fetched: BracketSet[] = await appBridge.sendMessage('startgg:fetchSets', {
          phaseGroupId: groupId,
        });
        if (ctx !== contextGen || seq !== setsFetchSeq) return;
        matches.value = fetched;
        startggGroupId.value = groupId;
        checkPlayableUpdates(fetched, silent);
      },
      {
        loadingRef: loading,
        setGlobalError: true,
        silent,
        errorFallback: t('bracketFetchStartggSetsFailed'),
      },
    );
  };

  const fetchChallongeMatches = async (slug: string, options?: { silent?: boolean }) => {
    const silent = options?.silent ?? false;
    const ctx = contextGen;
    const seq = ++setsFetchSeq;
    challongeTournamentSlug.value = slug;
    await runBracketAction(
      async () => {
        const fetched: BracketSet[] = await appBridge.sendMessage('challonge:fetchMatches', {
          slug,
        });
        if (ctx !== contextGen || seq !== setsFetchSeq) return;
        matches.value = fetched;
        challongeTournamentSlug.value = slug;
        checkPlayableUpdates(fetched, silent);
        void fetchTournamentStations({ silent: true, provider: 'challonge', slug });
        void fetchChallongeTournamentDetails(slug, { silent: true });
      },
      {
        loadingRef: loading,
        setGlobalError: true,
        silent,
        errorFallback: t('bracketFetchChallongeMatchesFailed'),
      },
    );
  };

  const debouncedFetchStartggSets = debounce(fetchStartggSets, 500);
  const debouncedFetchChallongeMatches = debounce(fetchChallongeMatches, 500);

  const fetchStartggStreamQueue = async (slug?: string, options?: { silent?: boolean }) => {
    const targetSlug = slug || startggTournamentSlug.value || attached.value.tournamentSlug;
    if (!targetSlug) return;
    const silent = options?.silent ?? false;
    const ctx = contextGen;
    const seq = ++streamQueueFetchSeq;
    await runBracketAction(
      async () => {
        const fetched: StreamQueueItem[] = await appBridge.sendMessage('startgg:fetchStreamQueue', {
          slug: targetSlug,
        });
        if (ctx !== contextGen || seq !== streamQueueFetchSeq) return;
        streamQueue.value = fetched;
        checkStreamQueueUpdates(fetched, silent);
      },
      {
        loadingRef: loadingStreamQueue,
        silent,
        errorFallback: t('bracketFetchStartggStreamQueueFailed'),
      },
    );
  };

  const fetchStartggStandings = async (eventId?: string) => {
    const targetEventId = eventId || startggEventId.value || attached.value.startggEventId;
    if (!targetEventId) return;
    const ctx = contextGen;
    const seq = ++standingsFetchSeq;
    await runBracketAction(
      async () => {
        const fetched: BracketStanding[] = await appBridge.sendMessage('startgg:fetchStandings', {
          eventId: targetEventId,
        });
        if (ctx !== contextGen || seq !== standingsFetchSeq) return;
        standings.value = fetched;
        const slug = startggTournamentSlug.value || attached.value.tournamentSlug || '';
        if (slug && fetched.length > 0) {
          const eventName =
            events.value.find((e) => String(e.id) === String(targetEventId))?.name || null;
          void usePlayerHistoryStore().recordStandingsSnapshot({
            provider: 'startgg',
            tournamentSlug: slug,
            tournamentName: pinnedTournamentName.value || startggDetails.value?.name || slug,
            tournamentUrl: pinnedTournamentUrl.value || startggDetails.value?.url || null,
            eventId: String(targetEventId),
            eventName,
            gameName: useScoreboardStore().scoreboard.game || null,
            standings: fetched.map((s) => ({
              entrantId: s.entrantId,
              entrantName: s.entrantName,
              placement: s.placement,
              seed: s.seed,
            })),
          });
        }
      },
      { loadingRef: loadingStandings, errorFallback: t('bracketFetchStartggStandingsFailed') },
    );
  };

  const fetchChallongeStandings = async (slug?: string) => {
    const targetSlug = slug || challongeTournamentSlug.value || attached.value.tournamentSlug;
    if (!targetSlug) return;
    const ctx = contextGen;
    const seq = ++standingsFetchSeq;
    await runBracketAction(
      async () => {
        const fetched: BracketStanding[] = await appBridge.sendMessage('challonge:fetchStandings', {
          slug: targetSlug,
        });
        if (ctx !== contextGen || seq !== standingsFetchSeq) return;
        standings.value = fetched;
        if (fetched.length > 0) {
          void usePlayerHistoryStore().recordStandingsSnapshot({
            provider: 'challonge',
            tournamentSlug: targetSlug,
            tournamentName:
              challongeDetails.value?.name || pinnedTournamentName.value || targetSlug,
            tournamentUrl:
              challongeDetails.value?.fullChallongeUrl || pinnedTournamentUrl.value || null,
            eventId: null,
            eventName: null,
            gameName:
              challongeDetails.value?.gameName || useScoreboardStore().scoreboard.game || null,
            standings: fetched.map((s) => ({
              entrantId: s.entrantId,
              entrantName: s.entrantName,
              placement: s.placement,
              seed: s.seed,
            })),
          });
        }
      },
      { loadingRef: loadingStandings, errorFallback: t('bracketFetchChallongeStandingsFailed') },
    );
  };

  const fetchStartggTournamentDetails = async (slug?: string, options?: { silent?: boolean }) => {
    const targetSlug = slug || startggTournamentSlug.value || attached.value.tournamentSlug;
    if (!targetSlug) return null;
    const ctx = contextGen;
    const seq = ++detailsFetchSeq;
    return runBracketAction(
      async () => {
        const details: StartGGTournamentDetails = await appBridge.sendMessage(
          'startgg:fetchTournamentDetails',
          {
            slug: targetSlug,
          },
        );
        if (ctx !== contextGen || seq !== detailsFetchSeq) return null;
        startggDetails.value = details;
        return details;
      },
      {
        loadingRef: loadingDetails,
        silent: options?.silent,
        errorFallback: t('bracketFetchStartggDetailsFailed'),
      },
    );
  };

  const fetchChallongeTournamentDetails = async (slug?: string, options?: { silent?: boolean }) => {
    const targetSlug = slug || challongeTournamentSlug.value || attached.value.tournamentSlug;
    if (!targetSlug) return null;
    const ctx = contextGen;
    const seq = ++detailsFetchSeq;
    return runBracketAction(
      async () => {
        const details: ChallongeTournamentDetails = await appBridge.sendMessage(
          'challonge:fetchTournamentDetails',
          {
            slug: targetSlug,
          },
        );
        if (ctx !== contextGen || seq !== detailsFetchSeq) return null;
        challongeDetails.value = details;
        return details;
      },
      {
        loadingRef: loadingDetails,
        silent: options?.silent,
        errorFallback: t('bracketFetchChallongeDetailsFailed'),
      },
    );
  };

  const fetchStartggPhaseSeeds = async (phaseId?: string) => {
    const targetPhaseId = phaseId || startggPhaseId.value || attached.value.startggPhaseId;
    if (!targetPhaseId) {
      phaseSeeds.value = [];
      return [];
    }
    const ctx = contextGen;
    const seq = ++phaseSeedsFetchSeq;
    const result = await runBracketAction(
      async () => {
        const fetched: PhaseSeedEntry[] = await appBridge.sendMessage('startgg:fetchPhaseSeeds', {
          phaseId: targetPhaseId,
        });
        if (ctx !== contextGen || seq !== phaseSeedsFetchSeq) return phaseSeeds.value;
        phaseSeeds.value = Array.isArray(fetched) ? fetched : [];
        return phaseSeeds.value;
      },
      { loadingRef: loadingPhaseSeeds, errorFallback: t('bracketFetchPhaseSeedingFailed') },
    );
    return result ?? phaseSeeds.value;
  };

  const updateStartggPhaseSeeding = async (
    phaseId: string,
    seedMapping: UpdateSeedMappingInput[],
  ): Promise<boolean> => {
    const ok = await runBracketAction(
      async () => {
        await appBridge.sendMessage('startgg:updatePhaseSeeding', {
          phaseId,
          seedMapping,
        });
        await fetchStartggPhaseSeeds(phaseId);
        if (startggGroupId.value) {
          debouncedFetchStartggSets(startggGroupId.value);
        }
        notifySuccess(t('seedingUpdateSuccess'));
        return true;
      },
      { loadingRef: loadingPhaseSeeds, errorFallback: t('seedingUpdateFailed') },
    );
    return ok === true;
  };

  const runStationMutation = (
    method: string,
    payload: Record<string, unknown>,
    successMsg: string,
    errorFallback: string,
    afterSuccess?: () => void,
  ): Promise<TournamentStation[] | null> =>
    runBracketAction(
      async () => {
        const updated: TournamentStation[] = await appBridge.sendMessage(method, payload);
        tournamentStations.value = Array.isArray(updated) ? updated : tournamentStations.value;
        notifySuccess(successMsg);
        afterSuccess?.();
        return tournamentStations.value;
      },
      { errorFallback },
    );

  const createStartggStation = async (number: number) => {
    const slug = startggTournamentSlug.value || attached.value.tournamentSlug;
    if (!slug) return null;
    return runStationMutation(
      'startgg:createStation',
      { slug, tournamentId: startggDetails.value?.id, number },
      t('stationCreateSuccess'),
      t('stationCreateFailed'),
    );
  };

  const deleteStartggStation = async (stationId: string) => {
    const slug = startggTournamentSlug.value || attached.value.tournamentSlug;
    if (!slug) return null;
    return runStationMutation(
      'startgg:deleteStation',
      { slug, stationId },
      t('stationDeleteSuccess'),
      t('stationDeleteFailed'),
    );
  };

  const createChallongeStation = (slug: string, name: string, streamUrl?: string) =>
    runStationMutation(
      'challonge:createStation',
      { slug, name, streamUrl: streamUrl?.trim() || undefined },
      t('stationCreateSuccess'),
      t('stationCreateFailed'),
    );

  const deleteChallongeStation = (slug: string, stationId: string) =>
    runStationMutation(
      'challonge:deleteStation',
      { slug, stationId },
      t('stationDeleteSuccess'),
      t('stationDeleteFailed'),
      () => debouncedFetchChallongeMatches(slug),
    );

  const applyReportedScoreToMatch = (match: BracketSet, winnerId: string, scoresCsv?: string) => {
    match.state = 'completed';
    match.winnerId = winnerId;
    if (!scoresCsv) return;
    const parts = scoresCsv.match(/^(-?\d+)-(-?\d+)$/);
    if (!parts) return;
    const p1Score = Number(parts[1]);
    const p2Score = Number(parts[2]);
    if (match.player1 && Number.isFinite(p1Score)) {
      match.player1 = { ...match.player1, score: p1Score };
    }
    if (match.player2 && Number.isFinite(p2Score)) {
      match.player2 = { ...match.player2, score: p2Score };
    }
  };

  const applyResetToMatch = (match: BracketSet) => {
    match.state = 'pending';
    match.winnerId = undefined;
    if (match.player1) match.player1 = { ...match.player1, score: null };
    if (match.player2) match.player2 = { ...match.player2, score: null };
  };

  const refreshActiveBracket = async (options?: {
    includeStreamQueue?: boolean;
    silent?: boolean;
  }) => {
    const silent = options?.silent ?? false;
    if (provider.value === 'startgg') {
      const tasks: Promise<unknown>[] = [];
      if (startggGroupId.value) {
        tasks.push(fetchStartggSets(startggGroupId.value, { silent }));
      }
      if (
        options?.includeStreamQueue &&
        (startggTournamentSlug.value || attached.value.tournamentSlug)
      ) {
        tasks.push(fetchStartggStreamQueue(undefined, { silent }));
      }
      if (startggTournamentSlug.value || attached.value.tournamentSlug) {
        tasks.push(fetchTournamentStations({ silent: true, provider: 'startgg' }));
      }
      await Promise.all(tasks);
    } else if (provider.value === 'challonge') {
      const slug = challongeTournamentSlug.value || attached.value.tournamentSlug;
      if (slug) {
        await fetchChallongeMatches(slug, { silent });
      }
    }
  };

  let consecutiveSyncErrors = 0;
  let skippedSyncTicks = 0;

  const runBackgroundSyncTick = async (options?: { force?: boolean }) => {
    if (
      !autoSyncEnabled.value ||
      !attached.value.provider ||
      loading.value ||
      isAutoSyncing.value
    ) {
      return;
    }
    if (typeof document !== 'undefined' && document.hidden) {
      return;
    }
    if (!options?.force && consecutiveSyncErrors > 0) {
      const backoffTicks = Math.min(2 ** consecutiveSyncErrors - 1, 8);
      if (skippedSyncTicks < backoffTicks) {
        skippedSyncTicks += 1;
        return;
      }
      skippedSyncTicks = 0;
    }
    isAutoSyncing.value = true;
    syncTickHadError = false;
    const addedSet = new Set<string>();
    syncAddedMatchIds = addedSet;
    try {
      await refreshActiveBracket({ includeStreamQueue: true, silent: true });
      if (syncTickHadError) {
        consecutiveSyncErrors = Math.min(consecutiveSyncErrors + 1, 4);
      } else {
        consecutiveSyncErrors = 0;
        skippedSyncTicks = 0;
      }
      if (addedSet.size > 0) {
        if (queueAlertsEnabled.value) {
          notifyInfo(t('queueAlertNewMatches', { count: addedSet.size }));
        }
        if (queueSoundEnabled.value) {
          playQueueChime();
        }
      }
    } catch {
      consecutiveSyncErrors = Math.min(consecutiveSyncErrors + 1, 4);
    } finally {
      syncAddedMatchIds = null;
      isAutoSyncing.value = false;
    }
  };

  watch(
    [autoSyncEnabled, () => attached.value.provider],
    ([enabled, attachedProvider], _prev, onCleanup) => {
      if (!enabled || !attachedProvider) return;
      consecutiveSyncErrors = 0;
      skippedSyncTicks = 0;

      const intervalId = setInterval(() => {
        void runBackgroundSyncTick();
      }, AUTO_SYNC_INTERVAL_MS);

      const handleVisibilityChange = () => {
        if (typeof document !== 'undefined' && !document.hidden) {
          consecutiveSyncErrors = 0;
          skippedSyncTicks = 0;
          void runBackgroundSyncTick({ force: true });
        }
      };

      if (typeof document !== 'undefined') {
        document.addEventListener('visibilitychange', handleVisibilityChange);
      }

      onCleanup(() => {
        clearInterval(intervalId);
        if (typeof document !== 'undefined') {
          document.removeEventListener('visibilitychange', handleVisibilityChange);
        }
      });
    },
    { immediate: true },
  );

  const reportMatch = async (
    winnerId: string,
    scoresCsv?: string,
    targetMatchId?: string,
    options?: { isDq?: boolean; player1Id?: string; player2Id?: string },
  ): Promise<boolean> => {
    const matchId = targetMatchId || activeMatchId.value;
    if (!matchId) return false;
    const existingMatch = findMatchById(matchId);
    const snapshotMatch = existingMatch
      ? {
          ...existingMatch,
          player1: existingMatch.player1 ? { ...existingMatch.player1 } : null,
          player2: existingMatch.player2 ? { ...existingMatch.player2 } : null,
        }
      : null;
    const player1Id = snapshotMatch?.player1?.id ?? options?.player1Id;
    const player2Id = snapshotMatch?.player2?.id ?? options?.player2Id;

    const ok = await runBracketAction(
      async () => {
        if (provider.value === 'startgg') {
          await appBridge.sendMessage('startgg:reportSet', {
            setId: matchId,
            winnerId,
            scoresCsv,
            ...(options?.isDq ? { isDq: true } : {}),
          });
        } else if (provider.value === 'challonge') {
          await appBridge.sendMessage('challonge:reportMatch', {
            slug: challongeTournamentSlug.value,
            matchId,
            winnerId,
            scoresCsv,
            ...(player1Id ? { player1Id } : {}),
            ...(player2Id ? { player2Id } : {}),
          });
        }

        const match = matches.value.find((m) => m.id === matchId);
        if (match) applyReportedScoreToMatch(match, winnerId, scoresCsv);
        if (activeMatchSnapshot.value?.id === matchId) {
          applyReportedScoreToMatch(activeMatchSnapshot.value, winnerId, scoresCsv);
        }

        if (provider.value === 'startgg') {
          if (startggGroupId.value) debouncedFetchStartggSets(startggGroupId.value);
          if (startggTournamentSlug.value || attached.value.tournamentSlug) {
            void fetchStartggStreamQueue();
          }
        } else if (provider.value === 'challonge' && challongeTournamentSlug.value) {
          debouncedFetchChallongeMatches(challongeTournamentSlug.value);
        }

        recordReportHistory(snapshotMatch, matchId, winnerId, scoresCsv);
        if (
          snapshotMatch?.player1 &&
          snapshotMatch?.player2 &&
          (provider.value === 'startgg' || provider.value === 'challonge') &&
          currentTournamentSlug.value
        ) {
          const scoreParts = scoresCsv?.match(/^(-?\d+)-(-?\d+)$/);
          const p1Score = scoreParts ? Number(scoreParts[1]) : null;
          const p2Score = scoreParts ? Number(scoreParts[2]) : null;
          const winnerSide: 1 | 2 = winnerId === snapshotMatch.player1.id ? 1 : 2;
          const sb = useScoreboardStore().scoreboard;
          const eventId =
            provider.value === 'startgg'
              ? startggEventId.value || attached.value.startggEventId || null
              : null;
          const eventName =
            provider.value === 'startgg' && eventId
              ? events.value.find((e) => String(e.id) === String(eventId))?.name || null
              : null;
          const gameName =
            (provider.value === 'challonge' ? challongeDetails.value?.gameName : null) ||
            sb.game ||
            null;

          void usePlayerHistoryStore().recordLocalSet({
            provider: provider.value,
            tournamentSlug: currentTournamentSlug.value,
            tournamentName: pinnedTournamentName.value || currentTournamentSlug.value,
            tournamentUrl: pinnedTournamentUrl.value || null,
            eventId,
            eventName,
            gameName,
            setId: matchId,
            roundText: snapshotMatch.fullRoundText || '',
            round: snapshotMatch.round || 0,
            player1: {
              id: snapshotMatch.player1.id,
              gamertag: snapshotMatch.player1.gamertag,
              team: snapshotMatch.player1.team ?? '',
              score: Number.isFinite(p1Score) ? p1Score : null,
            },
            player2: {
              id: snapshotMatch.player2.id,
              gamertag: snapshotMatch.player2.gamertag,
              team: snapshotMatch.player2.team ?? '',
              score: Number.isFinite(p2Score) ? p2Score : null,
            },
            winnerSide,
            isDq: Boolean(options?.isDq) || p1Score === -1 || p2Score === -1,
            completedAt: Math.floor(Date.now() / 1000),
          });
        }
        clearNewMatchHighlight(matchId);
        notifySuccess(t('bracketReportSuccess'));
        return true;
      },
      { loadingRef: loading, setGlobalError: true, errorFallback: t('bracketReportFailed') },
    );
    return ok === true;
  };

  const undoReportHistoryEntry = async (entryId: string): Promise<BracketSet | null> => {
    const entry = combinedReportHistory.value.find((item) => item.id === entryId);
    if (!entry) return null;

    const ok = await resetMatch(entry.matchId);
    if (!ok) return null;
    removeReportHistoryEntry(entryId, entry.matchId);

    const existing = findMatchById(entry.matchId);
    if (existing) return existing;

    return {
      id: entry.matchId,
      fullRoundText: entry.fullRoundText,
      round: 0,
      state: 'pending',
      player1: entry.player1
        ? { id: entry.player1.id, gamertag: entry.player1.gamertag, team: entry.player1.team }
        : null,
      player2: entry.player2
        ? { id: entry.player2.id, gamertag: entry.player2.gamertag, team: entry.player2.team }
        : null,
    };
  };

  const editReportHistoryEntry = async (
    entryId: string,
    winnerId: string,
    scoresCsv: string,
    options?: { isDq?: boolean },
  ): Promise<boolean> => {
    const entry = combinedReportHistory.value.find((item) => item.id === entryId);
    if (!entry) return false;
    return reportMatch(winnerId, scoresCsv, entry.matchId, {
      ...options,
      player1Id: entry.player1?.id,
      player2Id: entry.player2?.id,
    });
  };

  const resetMatch = async (
    matchId: string,
    challongeAction?: 'reopen' | 'unmark_as_underway',
  ): Promise<boolean> => {
    const ok = await runBracketAction(
      async () => {
        const match = matches.value.find((m) => m.id === matchId);
        if (provider.value === 'startgg') {
          await appBridge.sendMessage('startgg:resetSet', { setId: matchId });
        } else if (provider.value === 'challonge') {
          const action =
            challongeAction ?? (match?.state === 'in_progress' ? 'unmark_as_underway' : 'reopen');
          await appBridge.sendMessage('challonge:changeMatchState', {
            slug: challongeTournamentSlug.value,
            matchId,
            action,
          });
        }

        if (match) applyResetToMatch(match);
        if (activeMatchSnapshot.value?.id === matchId) {
          applyResetToMatch(activeMatchSnapshot.value);
        }
        for (const item of streamQueue.value) {
          for (const sqSet of item.sets ?? []) {
            if (sqSet.id === matchId) {
              sqSet.state = 'pending';
            }
          }
        }

        if (provider.value === 'startgg') {
          if (startggGroupId.value) debouncedFetchStartggSets(startggGroupId.value);
          if (startggTournamentSlug.value || attached.value.tournamentSlug) {
            void fetchStartggStreamQueue(undefined, { silent: true });
          }
        } else if (provider.value === 'challonge' && challongeTournamentSlug.value) {
          debouncedFetchChallongeMatches(challongeTournamentSlug.value);
        }

        if (
          (provider.value === 'startgg' || provider.value === 'challonge') &&
          currentTournamentSlug.value
        ) {
          void usePlayerHistoryStore().removeLocalSet({
            provider: provider.value,
            tournamentSlug: currentTournamentSlug.value,
            eventId:
              provider.value === 'startgg'
                ? startggEventId.value || attached.value.startggEventId || null
                : null,
            setId: matchId,
          });
        }

        notifySuccess(t('matchActionResetSuccess'));
        return true;
      },
      { loadingRef: loading, setGlobalError: true, errorFallback: t('matchActionResetFailed') },
    );
    return ok === true;
  };

  const markMatchCalled = async (matchId: string): Promise<boolean> => {
    if (provider.value !== 'startgg') return false;
    const ok = await runBracketAction(
      async () => {
        await appBridge.sendMessage('startgg:markSetCalled', { setId: matchId });
        const match = matches.value.find((m) => m.id === matchId);
        if (match) match.state = 'called';
        if (activeMatchSnapshot.value?.id === matchId) {
          activeMatchSnapshot.value.state = 'called';
        }
        if (startggGroupId.value) debouncedFetchStartggSets(startggGroupId.value);
        if (startggTournamentSlug.value || attached.value.tournamentSlug) {
          void fetchStartggStreamQueue(undefined, { silent: true });
        }
        notifySuccess(t('matchActionCalledSuccess'));
        return true;
      },
      { loadingRef: loading, setGlobalError: true, errorFallback: t('matchActionCalledFailed') },
    );
    return ok === true;
  };

  const assignMatchStream = async (matchId: string, streamId: string): Promise<boolean> => {
    if (provider.value !== 'startgg') return false;
    const ok = await runBracketAction(
      async () => {
        const res: { success?: boolean; streamName?: string } = await appBridge.sendMessage(
          'startgg:assignStream',
          {
            setId: matchId,
            streamId,
          },
        );
        const resolvedName =
          res?.streamName ||
          tournamentStreams.value.find((s) => s.id === streamId)?.streamName ||
          undefined;
        const target = matches.value.find((m) => m.id === matchId);
        if (target && resolvedName) target.streamName = resolvedName;
        if (activeMatchSnapshot.value?.id === matchId && resolvedName) {
          activeMatchSnapshot.value.streamName = resolvedName;
        }
        if (startggGroupId.value) debouncedFetchStartggSets(startggGroupId.value);
        if (startggTournamentSlug.value || attached.value.tournamentSlug) {
          void fetchStartggStreamQueue(undefined, { silent: true });
        }
        notifySuccess(t('streamAssignSuccess', { stream: resolvedName || streamId }));
        return true;
      },
      { errorFallback: t('streamAssignFailed') },
    );
    return ok === true;
  };

  const markMatchInProgress = async (
    matchId: string,
    options?: { silent?: boolean },
  ): Promise<void> => {
    const silent = options?.silent ?? false;
    await runBracketAction(
      async () => {
        if (provider.value === 'startgg') {
          await appBridge.sendMessage('startgg:markSetInProgress', { setId: matchId });
        } else if (provider.value === 'challonge') {
          await appBridge.sendMessage('challonge:changeMatchState', {
            slug: challongeTournamentSlug.value,
            matchId,
            action: 'mark_as_underway',
          });
        }

        const match = matches.value.find((m) => m.id === matchId);
        if (match) match.state = 'in_progress';
        if (activeMatchSnapshot.value?.id === matchId) {
          activeMatchSnapshot.value.state = 'in_progress';
        }

        if (provider.value === 'startgg' && startggGroupId.value) {
          debouncedFetchStartggSets(startggGroupId.value);
        } else if (provider.value === 'challonge' && challongeTournamentSlug.value) {
          debouncedFetchChallongeMatches(challongeTournamentSlug.value);
        }

        if (!silent) {
          notifySuccess(t('matchActionInProgressSuccess'));
        }
      },
      {
        loadingRef: loading,
        setGlobalError: true,
        silent,
        errorFallback: t('matchActionInProgressFailed'),
      },
    );
  };

  const {
    createChallongeTournament,
    changeChallongeTournamentState,
    updateChallongeTournament,
    deleteChallongeTournament,
    fetchChallongeParticipants,
    createChallongeParticipant,
    bulkCreateChallongeParticipants,
    updateChallongeParticipant,
    checkInChallongeParticipant,
    clearChallongeParticipants,
    randomizeChallongeSeeds,
    deleteChallongeParticipant,
  } = createChallongeBracketActions({
    provider,
    challongeTournamentSlug,
    challongeDetails,
    challongeParticipants,
    attached,
    loading,
    loadingDetails,
    loadingParticipants,
    runBracketAction,
    notifySuccess,
    fetchChallongeMatches,
    debouncedFetchChallongeMatches: (slug) => debouncedFetchChallongeMatches(slug),
    fetchChallongeTournamentDetails,
    syncCurrentPresetMetadata: (name) => syncCurrentPresetMetadata(name),
    removeSavedTournament: (key) => removeSavedTournament(key),
    detachTournament: () => detachTournament(),
    getContextGen: () => contextGen,
    nextParticipantsSeq: () => ++participantsFetchSeq,
    getParticipantsSeq: () => participantsFetchSeq,
  });

  const upsertSavedTournament = (
    patch: Omit<SavedTournamentEntry, 'key' | 'isFavorite' | 'lastUsedAt'> & {
      isFavorite?: boolean;
      lastUsedAt?: number;
    },
  ) => {
    const key = `${patch.provider}:${patch.slug}`;
    const existing = savedTournaments.value.find((e) => e.key === key);
    const updated: SavedTournamentEntry = {
      key,
      provider: patch.provider,
      slug: patch.slug,
      name: patch.name || existing?.name || patch.slug,
      startggEventId:
        patch.startggEventId !== undefined
          ? patch.startggEventId
          : (existing?.startggEventId ?? null),
      startggEventName:
        patch.startggEventName !== undefined
          ? patch.startggEventName
          : (existing?.startggEventName ?? null),
      startggPhaseId:
        patch.startggPhaseId !== undefined
          ? patch.startggPhaseId
          : (existing?.startggPhaseId ?? null),
      startggGroupId:
        patch.startggGroupId !== undefined
          ? patch.startggGroupId
          : (existing?.startggGroupId ?? null),
      isFavorite: patch.isFavorite ?? existing?.isFavorite ?? false,
      lastUsedAt: patch.lastUsedAt ?? Date.now(),
    };

    savedTournaments.value = sortAndTrimSavedTournaments([
      updated,
      ...savedTournaments.value.filter((e) => e.key !== key),
    ]);
    writeJsonStorage(LS_KEYS.PINNED_TOURNAMENTS_HISTORY, savedTournaments.value);
  };

  const toggleFavoriteTournament = (key: string) => {
    savedTournaments.value = sortAndTrimSavedTournaments(
      savedTournaments.value.map((entry) =>
        entry.key === key ? { ...entry, isFavorite: !entry.isFavorite } : entry,
      ),
    );
    writeJsonStorage(LS_KEYS.PINNED_TOURNAMENTS_HISTORY, savedTournaments.value);
  };

  const removeSavedTournament = (key: string) => {
    savedTournaments.value = savedTournaments.value.filter((entry) => entry.key !== key);
    writeJsonStorage(LS_KEYS.PINNED_TOURNAMENTS_HISTORY, savedTournaments.value);
  };

  const syncCurrentPresetMetadata = (tournamentName?: string) => {
    const prov = attached.value.provider || provider.value;
    const slug =
      attached.value.tournamentSlug ||
      (prov === 'startgg' ? startggTournamentSlug.value : challongeTournamentSlug.value);
    if (!prov || !slug) return;
    const activeEvent = events.value.find((e) => String(e.id) === String(startggEventId.value));
    upsertSavedTournament({
      provider: prov,
      slug,
      name:
        tournamentName ||
        savedTournaments.value.find((e) => e.key === `${prov}:${slug}`)?.name ||
        slug,
      startggEventId: prov === 'startgg' ? startggEventId.value || null : null,
      startggEventName: prov === 'startgg' ? activeEvent?.name || null : null,
      startggPhaseId: prov === 'startgg' ? startggPhaseId.value || null : null,
      startggGroupId: prov === 'startgg' ? startggGroupId.value || null : null,
    });
  };

  const attachTournament = (tournamentName?: string) => {
    if (provider.value === 'startgg' && startggTournamentSlug.value) {
      attached.value = {
        provider: 'startgg',
        tournamentSlug: startggTournamentSlug.value,
        startggEventId: startggEventId.value || null,
        startggPhaseId: startggPhaseId.value || null,
        startggGroupId: startggGroupId.value || null,
        activeMatchId: activeMatchId.value,
      };
      syncCurrentPresetMetadata(tournamentName);
    } else if (provider.value === 'challonge' && challongeTournamentSlug.value) {
      attached.value = {
        provider: 'challonge',
        tournamentSlug: challongeTournamentSlug.value,
        startggEventId: null,
        startggPhaseId: null,
        startggGroupId: null,
        activeMatchId: activeMatchId.value,
      };
      syncCurrentPresetMetadata(tournamentName);
    }
    notifySuccess(t('bracketAttachSuccess'));
  };

  const resetTransientTournamentState = () => {
    contextGen += 1;
    debouncedFetchStartggSets.cancel();
    debouncedFetchChallongeMatches.cancel();
    activeMatchId.value = null;
    activeMatchSnapshot.value = null;
    activeMatchStartedAt.value = null;
    persistStorageValue(LS_KEYS.ACTIVE_MATCH_STARTED_AT, null);
    knownPlayableIds = null;
    knownStreamQueueIds = null;
    newPlayableMatchIds.value = [];
    newStreamQueueSetIds.value = [];
    selectedStationFilter.value = STATION_FILTER_ALL;
    streamQueue.value = [];
    standings.value = [];
    tournamentStations.value = [];
    challongeDetails.value = null;
    startggDetails.value = null;
    phaseSeeds.value = [];
    challongeParticipants.value = [];
  };

  const pinTournament = (input: {
    provider: 'startgg' | 'challonge';
    slug: string;
    name?: string;
    startgg?: {
      events: BracketEvent[];
      phases: BracketPhase[];
      groups: BracketPhaseGroup[];
      eventId: string;
      phaseId: string;
      groupId: string;
    };
  }) => {
    resetTransientTournamentState();
    matches.value = [];
    provider.value = input.provider;

    if (input.provider === 'startgg') {
      challongeTournamentSlug.value = '';
      startggTournamentSlug.value = input.slug;
      events.value = input.startgg?.events ?? [];
      phases.value = input.startgg?.phases ?? [];
      groups.value = input.startgg?.groups ?? [];
      startggEventId.value = input.startgg?.eventId ?? '';
      startggPhaseId.value = input.startgg?.phaseId ?? '';
      startggGroupId.value = input.startgg?.groupId ?? '';
      attachTournament(input.name);
      if (startggGroupId.value) {
        void fetchStartggSets(startggGroupId.value);
      }
      void fetchStartggStreamQueue(input.slug, { silent: true });
      void fetchTournamentStations({ silent: true, provider: 'startgg', slug: input.slug });
      void fetchStartggTournamentDetails(input.slug, { silent: true });
    } else {
      startggTournamentSlug.value = '';
      startggEventId.value = '';
      startggPhaseId.value = '';
      startggGroupId.value = '';
      events.value = [];
      phases.value = [];
      groups.value = [];
      challongeTournamentSlug.value = input.slug;
      attachTournament(input.name);
      void fetchChallongeMatches(input.slug);
    }
  };

  const switchStartggEvent = async (eventId: string) => {
    if (!eventId || provider.value !== 'startgg') return;
    const ctx = contextGen;
    const switchSeq = ++bracketSwitchSeq;
    debouncedFetchStartggSets.cancel();
    activeMatchId.value = null;
    activeMatchSnapshot.value = null;
    knownPlayableIds = null;
    newPlayableMatchIds.value = [];
    standings.value = [];
    standingsFetchSeq += 1;
    phaseSeeds.value = [];
    phaseSeedsFetchSeq += 1;

    await fetchStartggPhases(eventId, { autoSelectFirst: true });
    if (ctx !== contextGen || switchSeq !== bracketSwitchSeq) return;

    if (attached.value.provider === 'startgg') {
      attached.value = {
        ...attached.value,
        startggEventId: startggEventId.value || null,
        startggPhaseId: startggPhaseId.value || null,
        startggGroupId: startggGroupId.value || null,
        activeMatchId: null,
      };
      syncCurrentPresetMetadata();
    }
  };

  const switchStartggPhase = async (phaseId: string) => {
    if (!phaseId || provider.value !== 'startgg') return;
    const ctx = contextGen;
    const switchSeq = ++bracketSwitchSeq;
    debouncedFetchStartggSets.cancel();
    knownPlayableIds = null;
    newPlayableMatchIds.value = [];
    phaseSeeds.value = [];
    phaseSeedsFetchSeq += 1;

    await fetchStartggGroups(phaseId, { autoSelectFirst: true });
    if (ctx !== contextGen || switchSeq !== bracketSwitchSeq) return;

    if (attached.value.provider === 'startgg') {
      attached.value = {
        ...attached.value,
        startggPhaseId: startggPhaseId.value || null,
        startggGroupId: startggGroupId.value || null,
      };
      syncCurrentPresetMetadata();
    }
  };

  const switchStartggGroup = async (groupId: string) => {
    if (!groupId || provider.value !== 'startgg') return;
    const ctx = contextGen;
    const switchSeq = ++bracketSwitchSeq;
    debouncedFetchStartggSets.cancel();
    knownPlayableIds = null;
    newPlayableMatchIds.value = [];

    await fetchStartggSets(groupId);
    if (ctx !== contextGen || switchSeq !== bracketSwitchSeq) return;

    if (attached.value.provider === 'startgg') {
      attached.value = {
        ...attached.value,
        startggGroupId: startggGroupId.value || null,
      };
      syncCurrentPresetMetadata();
    }
  };

  const quickSwitchTournament = async (entry: SavedTournamentEntry) => {
    resetTransientTournamentState();
    const switchCtx = contextGen;
    provider.value = entry.provider;

    if (entry.provider === 'challonge') {
      startggTournamentSlug.value = '';
      startggEventId.value = '';
      startggPhaseId.value = '';
      startggGroupId.value = '';
      events.value = [];
      phases.value = [];
      groups.value = [];
      challongeTournamentSlug.value = entry.slug;
      await fetchChallongeMatches(entry.slug);
      if (switchCtx !== contextGen) return;
      attached.value = {
        provider: 'challonge',
        tournamentSlug: entry.slug,
        startggEventId: null,
        startggPhaseId: null,
        startggGroupId: null,
        activeMatchId: null,
      };
    } else {
      challongeTournamentSlug.value = '';
      startggTournamentSlug.value = entry.slug;
      await fetchStartggEvents(entry.slug);
      if (switchCtx !== contextGen) return;

      const targetEventId =
        entry.startggEventId && events.value.some((e) => String(e.id) === entry.startggEventId)
          ? entry.startggEventId
          : events.value[0]?.id
            ? String(events.value[0].id)
            : '';

      if (targetEventId && startggEventId.value !== targetEventId) {
        await fetchStartggPhases(targetEventId);
        if (switchCtx !== contextGen) return;
      }

      if (targetEventId) {
        const targetPhaseId =
          entry.startggPhaseId && phases.value.some((p) => String(p.id) === entry.startggPhaseId)
            ? entry.startggPhaseId
            : phases.value[0]?.id
              ? String(phases.value[0].id)
              : '';

        if (targetPhaseId && startggPhaseId.value !== targetPhaseId) {
          await fetchStartggGroups(targetPhaseId);
          if (switchCtx !== contextGen) return;
        }

        if (targetPhaseId) {
          const targetGroupId =
            entry.startggGroupId && groups.value.some((g) => String(g.id) === entry.startggGroupId)
              ? entry.startggGroupId
              : groups.value[0]?.id
                ? String(groups.value[0].id)
                : '';

          if (targetGroupId && startggGroupId.value !== targetGroupId) {
            await fetchStartggSets(targetGroupId);
            if (switchCtx !== contextGen) return;
          }
        }
      }

      attached.value = {
        provider: 'startgg',
        tournamentSlug: entry.slug,
        startggEventId: startggEventId.value || null,
        startggPhaseId: startggPhaseId.value || null,
        startggGroupId: startggGroupId.value || null,
        activeMatchId: null,
      };
      void fetchStartggStreamQueue(entry.slug, { silent: true });
    }

    syncCurrentPresetMetadata(entry.name);
    notifySuccess(t('bracketAttachSuccess'));
  };

  const detachTournament = () => {
    resetTransientTournamentState();
    matches.value = [];
    attached.value = {
      provider: null,
      tournamentSlug: null,
      startggEventId: null,
      startggPhaseId: null,
      startggGroupId: null,
      activeMatchId: null,
    };
    notifySuccess(t('bracketDetachSuccess'));
  };

  watch(activeMatchId, (newId) => {
    if (!newId) {
      activeMatchSnapshot.value = null;
      activeMatchStartedAt.value = null;
      persistStorageValue(LS_KEYS.ACTIVE_MATCH_STARTED_AT, null);
    } else if (!activeMatchStartedAt.value) {
      const now = Date.now();
      activeMatchStartedAt.value = now;
      persistStorageValue(LS_KEYS.ACTIVE_MATCH_STARTED_AT, String(now));
    }
    if (attached.value.activeMatchId !== newId) {
      attached.value = {
        ...attached.value,
        activeMatchId: newId,
      };
    }
  });

  watch(
    attached,
    (newAttached) => {
      if (newAttached.activeMatchId !== activeMatchId.value) {
        activeMatchId.value = newAttached.activeMatchId;
      }
      if (!newAttached.provider || !newAttached.tournamentSlug) return;

      if (!provider.value && !startggTournamentSlug.value && !challongeTournamentSlug.value) {
        provider.value = newAttached.provider;
        if (newAttached.provider === 'challonge') {
          fetchChallongeMatches(newAttached.tournamentSlug);
        } else if (newAttached.provider === 'startgg') {
          const ctx = contextGen;
          fetchStartggEvents(newAttached.tournamentSlug).then(async () => {
            if (ctx !== contextGen) return;
            if (newAttached.startggEventId && startggEventId.value !== newAttached.startggEventId) {
              await fetchStartggPhases(newAttached.startggEventId);
              if (ctx !== contextGen) return;
            }
            if (newAttached.startggPhaseId && startggPhaseId.value !== newAttached.startggPhaseId) {
              await fetchStartggGroups(newAttached.startggPhaseId);
              if (ctx !== contextGen) return;
            }
            if (newAttached.startggGroupId && startggGroupId.value !== newAttached.startggGroupId) {
              debouncedFetchStartggSets(newAttached.startggGroupId);
            }
          });
        }
      }
    },
    { immediate: true },
  );

  return {
    provider,
    startggTournamentSlug,
    startggEventId,
    startggPhaseId,
    startggGroupId,
    challongeTournamentSlug,
    events,
    phases,
    groups,
    matches,
    streamQueue,
    loadingStreamQueue,
    standings,
    loadingStandings,
    activeMatchId,
    activeMatch,
    activeMatchSnapshot,
    activeMatchStartedAt,
    matchTimerWarningMinutes,
    autoMarkInProgress,
    autoSyncEnabled,
    queueAlertsEnabled,
    queueSoundEnabled,
    newStreamQueueSetIds,
    newPlayableMatchIds,
    markQueueUpdatesSeen,
    reportHistory,
    combinedReportHistory,
    undoReportHistoryEntry,
    editReportHistoryEntry,
    stationAssignments,
    tournamentStations,
    fetchTournamentStations,
    selectedStationFilter,
    availableStationFilters,
    stationMenuPresets,
    setMatchStation,
    getMatchStationAndStream,
    matchFormatPreference,
    activeMatchFormat,
    setTournamentMatchFormat,
    savedTournaments,
    toggleFavoriteTournament,
    removeSavedTournament,
    switchStartggEvent,
    switchStartggPhase,
    switchStartggGroup,
    quickSwitchTournament,
    reportDialogTrigger,
    requestOpenActiveMatchReport,
    consumePendingActiveMatchReport,
    runBackgroundSyncTick,
    setActiveMatch,
    loading,
    error,
    fetchStartggEvents,
    fetchStartggPhases,
    fetchStartggGroups,
    fetchStartggSets: debouncedFetchStartggSets,
    fetchStartggStreamQueue,
    fetchStartggStandings,
    fetchChallongeStandings,
    challongeDetails,
    startggDetails,
    loadingDetails,
    pinnedTournamentName,
    pinnedTournamentUrl,
    tournamentStreams,
    phaseSeeds,
    loadingPhaseSeeds,
    challongeParticipants,
    loadingParticipants,
    fetchStartggTournamentDetails,
    fetchChallongeTournamentDetails,
    fetchStartggPhaseSeeds,
    updateStartggPhaseSeeding,
    createStartggStation,
    deleteStartggStation,
    createChallongeStation,
    deleteChallongeStation,
    fetchChallongeMatches,
    refreshActiveBracket,
    fetchChallongeParticipants,
    createChallongeTournament,
    updateChallongeTournament,
    deleteChallongeTournament,
    changeChallongeTournamentState,
    createChallongeParticipant,
    bulkCreateChallongeParticipants,
    updateChallongeParticipant,
    checkInChallongeParticipant,
    clearChallongeParticipants,
    randomizeChallongeSeeds,
    deleteChallongeParticipant,
    reportMatch,
    markMatchCalled,
    assignMatchStream,
    resetMatch,
    markMatchInProgress,
    attached,
    attachTournament,
    pinTournament,
    detachTournament,
  };
});
