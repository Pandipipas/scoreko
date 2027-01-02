import type { BracketPlayer, BracketSet } from '@/types';
import { getCoreTag } from '@/shared/players';
import { t } from '../i18n';

export type MatchAvailabilityStatus = 'ready' | 'busy' | 'in_progress' | 'completed' | 'incomplete';

export interface BusySetEntry {
  conflictingSetId: string;
  conflictingRoundText: string;
  conflictingStation?: string;
}

export interface BusyConflictInfo extends BusySetEntry {
  playerId: string;
  gamertag: string;
}

export interface MatchAvailabilityResult {
  status: MatchAvailabilityStatus;
  conflicts: BusyConflictInfo[];
}

export interface BusyPlayerIndex {
  byId: Map<string, BusySetEntry[]>;
  byTag: Map<string, BusySetEntry[]>;
}

const pushEntry = (map: Map<string, BusySetEntry[]>, key: string, entry: BusySetEntry) => {
  if (!key) return;
  const list = map.get(key);
  if (list) {
    if (!list.some((item) => item.conflictingSetId === entry.conflictingSetId)) {
      list.push(entry);
    }
  } else {
    map.set(key, [entry]);
  }
};

export function buildBusyPlayerIndex(
  matches: BracketSet[],
  activeMatchId: string | null = null,
  manualStations: Record<string, string> = {},
): BusyPlayerIndex {
  const byId = new Map<string, BusySetEntry[]>();
  const byTag = new Map<string, BusySetEntry[]>();

  for (const m of matches) {
    const isOngoing =
      m.state === 'in_progress' ||
      m.state === 'called' ||
      (Boolean(activeMatchId) && m.id === activeMatchId && m.state !== 'completed');
    if (!isOngoing) continue;

    const entry: BusySetEntry = {
      conflictingSetId: m.id,
      conflictingRoundText: m.fullRoundText || m.identifier || '',
      conflictingStation: manualStations[m.id] || m.stationName,
    };

    const registerPlayer = (player: BracketPlayer | null) => {
      if (!player) return;
      const entries = player.partner ? [player, player.partner] : [player];
      for (const member of entries) {
        if (member.id) {
          pushEntry(byId, member.id, entry);
        }
        if (member.gamertag) {
          pushEntry(byTag, getCoreTag(member.gamertag), entry);
        }
      }
    };

    registerPlayer(m.player1);
    registerPlayer(m.player2);
  }

  return { byId, byTag };
}

const findConflictForPlayer = (
  player: BracketPlayer | null,
  currentSetId: string,
  busyIndex: BusyPlayerIndex,
): BusyConflictInfo | null => {
  if (!player) return null;

  const entries = player.partner ? [player, player.partner] : [player];
  for (const member of entries) {
    const byIdMatches = member.id ? busyIndex.byId.get(member.id) : undefined;
    const conflictById = byIdMatches?.find((e) => e.conflictingSetId !== currentSetId);
    if (conflictById) {
      return {
        playerId: member.id,
        gamertag: member.gamertag,
        ...conflictById,
      };
    }

    const coreTag = member.gamertag ? getCoreTag(member.gamertag) : '';
    const byTagMatches = coreTag ? busyIndex.byTag.get(coreTag) : undefined;
    const conflictByTag = byTagMatches?.find((e) => e.conflictingSetId !== currentSetId);
    if (conflictByTag) {
      return {
        playerId: member.id,
        gamertag: member.gamertag,
        ...conflictByTag,
      };
    }
  }

  return null;
};

export function getMatchAvailability(
  match: BracketSet,
  busyIndex: BusyPlayerIndex,
): MatchAvailabilityResult {
  if (match.state === 'completed') {
    return { status: 'completed', conflicts: [] };
  }

  if (!match.player1?.id || !match.player2?.id) {
    return { status: 'incomplete', conflicts: [] };
  }

  const conflicts: BusyConflictInfo[] = [];
  const p1Conflict = findConflictForPlayer(match.player1, match.id, busyIndex);
  if (p1Conflict) conflicts.push(p1Conflict);
  const p2Conflict = findConflictForPlayer(match.player2, match.id, busyIndex);
  if (p2Conflict) conflicts.push(p2Conflict);

  if (match.state === 'in_progress' || match.state === 'called') {
    return { status: 'in_progress', conflicts };
  }

  if (conflicts.length > 0) {
    return { status: 'busy', conflicts };
  }

  return { status: 'ready', conflicts: [] };
}

export function getBusyTooltipParts(
  availability?: MatchAvailabilityResult,
): { players: string; round: string; station: string } | null {
  if (!availability || availability.status !== 'busy' || availability.conflicts.length === 0) {
    return null;
  }
  const first = availability.conflicts[0]!;
  return {
    players: availability.conflicts.map((c) => c.gamertag).join(', '),
    round: first.conflictingRoundText || t('availabilityMatchFallback'),
    station: first.conflictingStation ? ` (${first.conflictingStation})` : '',
  };
}
