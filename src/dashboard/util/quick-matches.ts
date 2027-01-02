import type { BracketSet, StreamQueueItem } from '@/types';
import { streamQueueSetToBracketSet } from '../composables/useMatchCoverage';
import {
  buildBusyPlayerIndex,
  getMatchAvailability,
  type MatchAvailabilityResult,
} from './player-availability';

export interface PrioritizedQuickMatch {
  match: BracketSet;
  streamName?: string;
  stationName?: string;
  availability: MatchAvailabilityResult;
}

export function buildStreamQueueMaps(streamQueue: StreamQueueItem[]): {
  streamMap: Map<string, string>;
  stationMap: Map<string, string>;
} {
  const streamMap = new Map<string, string>();
  const stationMap = new Map<string, string>();
  for (const item of streamQueue) {
    const streamName = item.stream?.streamName?.trim() || '';
    for (const set of item.sets ?? []) {
      if (!set.id) continue;
      if (!streamMap.has(set.id)) {
        streamMap.set(set.id, streamName);
      }
      if (set.stationName && !stationMap.has(set.id)) {
        stationMap.set(set.id, set.stationName);
      }
    }
  }
  return { streamMap, stationMap };
}

const getMatchPriority = (
  match: BracketSet,
  activeMatchId: string | null,
  streamMap: Map<string, string>,
  availability: MatchAvailabilityResult,
): number => {
  if (activeMatchId && match.id === activeMatchId) return 0;
  if (match.state === 'in_progress') return 1;
  if (match.state === 'called') return 2;
  const inStreamQueue = streamMap.has(match.id);
  if (inStreamQueue && availability.status !== 'busy') return 3;
  if (inStreamQueue) return 4;
  if (availability.status === 'ready') return 5;
  return 6;
};

export function prioritizeQuickMatches(
  matches: BracketSet[],
  activeMatchId: string | null,
  streamQueue: StreamQueueItem[] = [],
  manualStations: Record<string, string> = {},
): PrioritizedQuickMatch[] {
  const { streamMap, stationMap: queueStationMap } = buildStreamQueueMaps(streamQueue);
  const busyIndex = buildBusyPlayerIndex(matches, activeMatchId, manualStations);

  const playable = matches.filter(
    (m) =>
      (Boolean(m.player1?.id && m.player2?.id) && m.state !== 'completed') ||
      m.state === 'in_progress' ||
      m.state === 'called',
  );

  return playable
    .map((match, index) => {
      const availability = getMatchAvailability(match, busyIndex);
      return {
        match,
        index,
        availability,
        priority: getMatchPriority(match, activeMatchId, streamMap, availability),
        streamName: match.streamName || streamMap.get(match.id),
        stationName: manualStations[match.id] || match.stationName || queueStationMap.get(match.id),
      };
    })
    .sort((a, b) => (a.priority !== b.priority ? a.priority - b.priority : a.index - b.index))
    .map(({ match, streamName, stationName, availability }) => ({
      match,
      streamName,
      stationName,
      availability,
    }));
}

export function flattenStreamQueueSets(
  streamQueue: StreamQueueItem[],
  existingMatches: BracketSet[] = [],
  manualStations: Record<string, string> = {},
  activeMatchId: string | null = null,
): PrioritizedQuickMatch[] {
  const busyIndex = buildBusyPlayerIndex(existingMatches, activeMatchId, manualStations);
  const result: PrioritizedQuickMatch[] = [];
  for (const item of streamQueue) {
    const streamName = item.stream?.streamName || '';
    for (const set of item.sets ?? []) {
      const converted = streamQueueSetToBracketSet(set, existingMatches);
      result.push({
        match: converted,
        streamName: set.identifier ? `${streamName} • ${set.identifier}` : streamName,
        stationName: manualStations[converted.id] || converted.stationName || set.stationName,
        availability: getMatchAvailability(converted, busyIndex),
      });
    }
  }
  return result;
}

export function matchesStationFilter(
  filterValue: string,
  stationName?: string,
  streamName?: string,
): boolean {
  if (!filterValue || filterValue === 'all') return true;
  if (filterValue === '__stream__') {
    return Boolean(streamName?.trim());
  }
  const needle = filterValue.trim().toLowerCase();
  return (
    stationName?.trim().toLowerCase() === needle ||
    streamName?.trim().toLowerCase() === needle ||
    Boolean(streamName && streamName.toLowerCase().startsWith(`${needle} •`))
  );
}

export function matchesQuickSearch(
  match: BracketSet,
  rawQuery: string,
  extraLabel?: string,
  stationLabel?: string,
): boolean {
  const q = rawQuery.trim().toLowerCase();
  if (!q) return true;
  const fields = [
    match.player1?.gamertag ?? '',
    match.player1?.partner?.gamertag ?? '',
    match.player2?.gamertag ?? '',
    match.player2?.partner?.gamertag ?? '',
    match.fullRoundText ?? '',
    extraLabel ?? '',
    stationLabel ?? '',
  ];
  return fields.some((field) => field.toLowerCase().includes(q));
}
