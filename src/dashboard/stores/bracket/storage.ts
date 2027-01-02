import { LS_KEYS } from '@/shared/constants';
import { readJsonStorage, readStorage, removeStorage, writeStorage } from '@/shared/storage';
import type { BracketPartner, BracketSet, Schemas, StreamQueueItem } from '@/types';

export interface SavedTournamentEntry {
  key: string;
  provider: 'startgg' | 'challonge';
  slug: string;
  name: string;
  startggEventId?: string | null;
  startggEventName?: string | null;
  startggPhaseId?: string | null;
  startggGroupId?: string | null;
  isFavorite: boolean;
  lastUsedAt: number;
}

export interface ReportHistoryPlayer {
  id: string;
  gamertag: string;
  team?: string;
  partner?: BracketPartner;
}

export interface ReportHistoryEntry {
  id: string;
  tournamentSlug: string;
  provider: 'startgg' | 'challonge';
  matchId: string;
  fullRoundText: string;
  player1: ReportHistoryPlayer | null;
  player2: ReportHistoryPlayer | null;
  winnerId: string;
  scoresCsv: string;
  reportedAt: number;
  source?: 'local' | 'remote';
}

export const buildScoresCsvFromMatch = (match: Pick<BracketSet, 'player1' | 'player2'>): string => {
  const s1 = match.player1?.score;
  const s2 = match.player2?.score;
  if (
    s1 === null ||
    s1 === undefined ||
    s1 === '' ||
    s2 === null ||
    s2 === undefined ||
    s2 === ''
  ) {
    return '';
  }
  const n1 = typeof s1 === 'string' ? Number(s1) : s1;
  const n2 = typeof s2 === 'string' ? Number(s2) : s2;
  if (!Number.isFinite(n1) || !Number.isFinite(n2)) return '';
  return `${n1}-${n2}`;
};

export const formatReportHistoryScore = (
  entry: Pick<ReportHistoryEntry, 'scoresCsv' | 'winnerId' | 'player1' | 'player2'>,
): { text: string; isDq: boolean } => {
  const trimmed = entry.scoresCsv.trim();
  if (!trimmed) {
    return { text: '-', isDq: false };
  }
  const match = trimmed.match(/^(-?\d+)-(-?\d+)$/);
  if (!match) {
    return { text: trimmed, isDq: false };
  }
  const raw1 = Number(match[1]);
  const raw2 = Number(match[2]);
  if (raw1 === -1 || raw2 === -1) {
    const p1Label = raw1 === -1 ? 'DQ' : String(raw1);
    const p2Label = raw2 === -1 ? 'DQ' : String(raw2);
    return { text: `${p1Label}-${p2Label}`, isDq: true };
  }
  if (raw1 === 0 && raw2 === 0 && entry.winnerId) {
    if (entry.winnerId === entry.player1?.id) {
      return { text: '0-DQ', isDq: true };
    }
    if (entry.winnerId === entry.player2?.id) {
      return { text: 'DQ-0', isDq: true };
    }
  }
  return { text: `${raw1}-${raw2}`, isDq: false };
};

export interface RunActionOptions {
  loadingRef?: { value: boolean };
  setGlobalError?: boolean;
  silent?: boolean;
  errorFallback: string;
}

export const STATION_FILTER_ALL = 'all';
export const STATION_FILTER_STREAM = '__stream__';
const MAX_RECENT_TOURNAMENTS = 8;
export const MAX_REPORT_HISTORY_ENTRIES = 15;
export const AUTO_SYNC_INTERVAL_MS = 25_000;

export type AttachedBracket = Schemas.AttachedBracket;

export const normalizeAttachedBracket = (input: unknown): AttachedBracket => {
  const candidate =
    typeof input === 'object' && input !== null ? (input as Record<string, unknown>) : {};
  return {
    provider:
      candidate.provider === 'startgg' || candidate.provider === 'challonge'
        ? candidate.provider
        : null,
    tournamentSlug: typeof candidate.tournamentSlug === 'string' ? candidate.tournamentSlug : null,
    startggEventId: typeof candidate.startggEventId === 'string' ? candidate.startggEventId : null,
    startggPhaseId: typeof candidate.startggPhaseId === 'string' ? candidate.startggPhaseId : null,
    startggGroupId: typeof candidate.startggGroupId === 'string' ? candidate.startggGroupId : null,
    activeMatchId: typeof candidate.activeMatchId === 'string' ? candidate.activeMatchId : null,
  };
};

export const readNumberPreference = (key: string, defaultValue: number): number => {
  const raw = readStorage(key);
  if (raw === null) return defaultValue;
  const parsed = Number(raw);
  return Number.isFinite(parsed) && parsed >= 0 ? parsed : defaultValue;
};

export const readNullableNumber = (key: string): number | null => {
  const raw = readStorage(key);
  if (!raw) return null;
  const parsed = Number(raw);
  return Number.isFinite(parsed) && parsed > 0 ? parsed : null;
};

export const readStringPreference = (key: string, defaultValue: string): string =>
  readStorage(key) || defaultValue;

export const readObjectStorage = <T>(key: string, fallback: T): T => {
  const parsed = readJsonStorage<unknown>(key);
  return parsed && typeof parsed === 'object' ? (parsed as T) : fallback;
};

export const persistStorageValue = (key: string, value: string | null): void => {
  if (value === null) removeStorage(key);
  else writeStorage(key, value);
};

export const readSavedTournaments = (): SavedTournamentEntry[] => {
  const parsed = readJsonStorage<unknown>(LS_KEYS.PINNED_TOURNAMENTS_HISTORY);
  if (!Array.isArray(parsed)) return [];
  return parsed.filter((item): item is SavedTournamentEntry => {
    if (!item || typeof item !== 'object') return false;
    const c = item as Record<string, unknown>;
    return (
      (c.provider === 'startgg' || c.provider === 'challonge') &&
      typeof c.slug === 'string' &&
      c.slug.trim().length > 0
    );
  });
};

export const sortAndTrimSavedTournaments = (
  entries: SavedTournamentEntry[],
): SavedTournamentEntry[] => {
  const favorites = entries.filter((e) => e.isFavorite).sort((a, b) => b.lastUsedAt - a.lastUsedAt);
  const recents = entries
    .filter((e) => !e.isFavorite)
    .sort((a, b) => b.lastUsedAt - a.lastUsedAt)
    .slice(0, MAX_RECENT_TOURNAMENTS);
  return [...favorites, ...recents];
};

export const collectPlayableIds = (list: BracketSet[]): Set<string> => {
  const ids = new Set<string>();
  for (const m of list) {
    if (Boolean(m.player1?.id && m.player2?.id) && m.state !== 'completed') {
      ids.add(m.id);
    }
  }
  return ids;
};

export const collectStreamQueueIds = (queue: StreamQueueItem[]): Set<string> => {
  const ids = new Set<string>();
  for (const item of queue) {
    for (const s of item.sets ?? []) {
      if (s.id) ids.add(s.id);
    }
  }
  return ids;
};
