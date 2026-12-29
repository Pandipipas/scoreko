import { computed, type ComputedRef, type Ref } from 'vue';
import { appBridge } from '@/bridge/client';
import { LS_KEYS } from '@/shared/constants';
import { writeJsonStorage } from '@/shared/storage';
import type {
  BracketSet,
  StartGGTournamentDetails,
  StreamQueueItem,
  TournamentStation,
} from '@/types';
import { t } from '../../i18n';
import { getErrorMessage } from '../../util/api-errors';
import { buildStreamQueueMaps } from '../../util/quick-matches';
import type { AttachedBracket, RunActionOptions } from './storage';

export interface StationActionsContext {
  provider: Ref<'startgg' | 'challonge' | null>;
  attached: Ref<AttachedBracket>;
  startggTournamentSlug: Ref<string>;
  challongeTournamentSlug: Ref<string>;
  startggGroupId: Ref<string | null>;
  startggDetails: Ref<StartGGTournamentDetails | null>;
  matches: Ref<BracketSet[]>;
  activeMatchSnapshot: Ref<BracketSet | null>;
  streamQueue: Ref<StreamQueueItem[]>;
  tournamentStations: Ref<TournamentStation[]>;
  allStationAssignments: Ref<Record<string, Record<string, string>>>;
  currentTournamentKey: ComputedRef<string>;
  getContextGen: () => number;
  findMatchById: (matchId: string) => BracketSet | null;
  runBracketAction: <T>(task: () => Promise<T>, options: RunActionOptions) => Promise<T | null>;
  debouncedFetchChallongeMatches: (slug: string) => void;
  debouncedFetchStartggSets: (groupId: string) => void;
  fetchStartggStreamQueue: (
    slug?: string,
    options?: { silent?: boolean },
  ) => Promise<unknown>;
  notifySuccess: (msg: string) => void;
  notifyError: (msg: string) => void;
  notifyWarning: (msg: string) => void;
  notifyInfo: (msg: string) => void;
}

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

export function createStationActions(ctx: StationActionsContext) {
  let stationsFetchSeq = 0;

  const stationAssignments = computed<Record<string, string>>(
    () => ctx.allStationAssignments.value[ctx.currentTournamentKey.value] ?? {},
  );

  const streamQueueLookup = computed(() => buildStreamQueueMaps(ctx.streamQueue.value));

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
    for (const m of ctx.matches.value) {
      const { stationName, streamName } = getMatchStationAndStream(m);
      if (stationName) names.add(stationName);
      if (streamName) names.add(streamName);
    }
    for (const item of ctx.streamQueue.value) {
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
    const remoteNames = ctx.tournamentStations.value.map((s) => s.name);
    const activeProvider = ctx.provider.value || ctx.attached.value.provider;
    const isStartggWithRemote = activeProvider === 'startgg' && remoteNames.length > 0;
    const base = isStartggWithRemote
      ? []
      : ['Main Stream', 'Setup 1', 'Setup 2', 'Setup 3', 'Setup 4'];
    return Array.from(new Set([...remoteNames, ...base, ...availableStationFilters.value]));
  });

  const setLocalStationOverride = (matchId: string, stationName: string | null) => {
    const key = ctx.currentTournamentKey.value;
    const current = { ...(ctx.allStationAssignments.value[key] ?? {}) };
    const trimmed = stationName?.trim() ?? '';
    if (trimmed) {
      current[matchId] = trimmed;
    } else {
      delete current[matchId];
    }
    ctx.allStationAssignments.value = {
      ...ctx.allStationAssignments.value,
      [key]: current,
    };
    writeJsonStorage(LS_KEYS.STATION_ASSIGNMENTS_BY_TOURNAMENT, ctx.allStationAssignments.value);
  };

  const applyRemoteStationToMatch = (matchId: string, stationName?: string) => {
    const target = ctx.matches.value.find((m) => m.id === matchId);
    if (target) {
      target.stationName = stationName;
    }
    if (ctx.activeMatchSnapshot.value?.id === matchId) {
      ctx.activeMatchSnapshot.value.stationName = stationName;
    }
    for (const item of ctx.streamQueue.value) {
      for (const sqSet of item.sets ?? []) {
        if (sqSet.id === matchId) {
          sqSet.stationName = stationName;
        }
      }
    }
  };

  const fetchTournamentStations = async (options?: {
    silent?: boolean;
    provider?: 'startgg' | 'challonge';
    slug?: string;
  }): Promise<TournamentStation[]> => {
    const prov = options?.provider || ctx.provider.value || ctx.attached.value.provider;
    const slug =
      options?.slug ||
      (prov === 'startgg'
        ? ctx.startggTournamentSlug.value || ctx.attached.value.tournamentSlug
        : ctx.challongeTournamentSlug.value || ctx.attached.value.tournamentSlug);

    if (!prov || !slug) {
      ctx.tournamentStations.value = [];
      return [];
    }

    const gen = ctx.getContextGen();
    const seq = ++stationsFetchSeq;
    try {
      const method = prov === 'challonge' ? 'challonge:fetchStations' : 'startgg:fetchStations';
      const fetched: TournamentStation[] = await appBridge.sendMessage(method, { slug });
      if (gen !== ctx.getContextGen() || seq !== stationsFetchSeq) {
        return ctx.tournamentStations.value;
      }
      ctx.tournamentStations.value = Array.isArray(fetched) ? fetched : [];
      return ctx.tournamentStations.value;
    } catch (e) {
      if (gen !== ctx.getContextGen() || seq !== stationsFetchSeq) {
        return ctx.tournamentStations.value;
      }
      if (!options?.silent) {
        ctx.notifyError(getErrorMessage(e, String(e)));
      }
      return ctx.tournamentStations.value;
    }
  };

  const setMatchStation = async (matchId: string, stationName: string | null) => {
    const trimmed = stationName?.trim() ?? '';
    const activeProvider = ctx.provider.value || ctx.attached.value.provider;

    if (activeProvider === 'challonge') {
      const slug = ctx.challongeTournamentSlug.value || ctx.attached.value.tournamentSlug;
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
        ctx.tournamentStations.value = Array.isArray(updatedStations)
          ? updatedStations
          : ctx.tournamentStations.value;

        const stationByMatch = new Map<string, string>();
        for (const st of ctx.tournamentStations.value) {
          if (st.matchId) {
            stationByMatch.set(st.matchId, st.name);
          }
        }
        for (const m of ctx.matches.value) {
          if (m.id === matchId || m.stationName || stationByMatch.has(m.id)) {
            m.stationName = stationByMatch.get(m.id);
          }
        }
        if (ctx.activeMatchSnapshot.value) {
          ctx.activeMatchSnapshot.value.stationName = stationByMatch.get(
            ctx.activeMatchSnapshot.value.id,
          );
        }
        // drop any local override so we show what Challonge actually has
        setLocalStationOverride(matchId, null);
        ctx.notifySuccess(
          trimmed
            ? t('stationAssignSuccess', { station: stationByMatch.get(matchId) || trimmed })
            : t('stationClearSuccess'),
        );
        ctx.debouncedFetchChallongeMatches(slug);
      } catch (e) {
        ctx.notifyError(getErrorMessage(e, t('stationAssignFailed')));
      }
      return;
    }

    if (activeProvider === 'startgg') {
      const slug = ctx.startggTournamentSlug.value || ctx.attached.value.tournamentSlug;
      if (!trimmed) {
        const matchObj = ctx.findMatchById(matchId);
        const hadRemoteStation = Boolean(
          matchObj?.stationName || streamQueueLookup.value.stationMap.get(matchId),
        );
        setLocalStationOverride(matchId, null);
        if (hadRemoteStation) {
          ctx.notifyInfo(t('stationStartggClearUnsupported'));
        } else {
          ctx.notifySuccess(t('stationClearSuccess'));
        }
        return;
      }

      let stations = ctx.tournamentStations.value;
      if (stations.length === 0 && slug) {
        stations = await fetchTournamentStations({ silent: true, provider: 'startgg', slug });
      }

      const matched = findMatchingStartggStation(stations, trimmed);
      if (!matched) {
        setLocalStationOverride(matchId, trimmed);
        ctx.notifyWarning(t('stationStartggNotFoundLocal', { station: trimmed }));
        return;
      }

      try {
        await appBridge.sendMessage('startgg:assignStation', {
          setId: matchId,
          stationId: matched.id,
        });
        applyRemoteStationToMatch(matchId, matched.name);
        setLocalStationOverride(matchId, null);
        ctx.notifySuccess(t('stationAssignSuccess', { station: matched.name }));
        if (ctx.startggGroupId.value) {
          ctx.debouncedFetchStartggSets(ctx.startggGroupId.value);
        }
        if (slug) {
          void ctx.fetchStartggStreamQueue(slug, { silent: true });
        }
      } catch (e) {
        ctx.notifyError(getErrorMessage(e, t('stationAssignFailed')));
      }
      return;
    }

    setLocalStationOverride(matchId, trimmed || null);
  };

  const runStationMutation = (
    method: string,
    payload: Record<string, unknown>,
    successMsg: string,
    errorFallback: string,
    afterSuccess?: () => void,
  ): Promise<TournamentStation[] | null> =>
    ctx.runBracketAction(
      async () => {
        const updated: TournamentStation[] = await appBridge.sendMessage(method, payload);
        ctx.tournamentStations.value = Array.isArray(updated)
          ? updated
          : ctx.tournamentStations.value;
        ctx.notifySuccess(successMsg);
        afterSuccess?.();
        return ctx.tournamentStations.value;
      },
      { errorFallback },
    );

  const createStartggStation = async (number: number) => {
    const slug = ctx.startggTournamentSlug.value || ctx.attached.value.tournamentSlug;
    if (!slug) return null;
    return runStationMutation(
      'startgg:createStation',
      { slug, tournamentId: ctx.startggDetails.value?.id, number },
      t('stationCreateSuccess'),
      t('stationCreateFailed'),
    );
  };

  const deleteStartggStation = async (stationId: string) => {
    const slug = ctx.startggTournamentSlug.value || ctx.attached.value.tournamentSlug;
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
      () => ctx.debouncedFetchChallongeMatches(slug),
    );

  return {
    stationAssignments,
    streamQueueLookup,
    getMatchStationAndStream,
    availableStationFilters,
    stationMenuPresets,
    setLocalStationOverride,
    applyRemoteStationToMatch,
    fetchTournamentStations,
    setMatchStation,
    createStartggStation,
    deleteStartggStation,
    createChallongeStation,
    deleteChallongeStation,
  };
}
