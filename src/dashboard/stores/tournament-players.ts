import { ref } from 'vue';
import { LS_KEYS } from '@/shared/constants';
import { readJsonStorage, writeJsonStorage } from '@/shared/storage';

export type TournamentSource = 'startgg' | 'challonge';

export interface TournamentParticipation {
  source: TournamentSource;
  tournamentSlug: string;
  tournamentName: string;
  expiresAt: number;
}

export interface TournamentPlayerRecord {
  tournamentOnly: boolean;
  tournaments: TournamentParticipation[];
}

export type TournamentPlayersMap = Record<string, TournamentPlayerRecord>;

export interface TournamentParticipationInput {
  playerId: string;
  tournamentOnly: boolean;
  participation: TournamentParticipation;
}

export const getTournamentKey = (source: TournamentSource, slug: string): string =>
  `${source}:${slug}`;

export const formatTournamentSlugFallback = (slug: string): string => {
  const cleaned = slug
    .trim()
    .replace(/^tournament\//i, '')
    .replace(/[-_]+/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
  if (!cleaned) return slug.trim();
  return cleaned.replace(/\b\w/g, (char) => char.toUpperCase());
};

const normalizeParticipation = (input: unknown): TournamentParticipation | null => {
  if (typeof input !== 'object' || input === null) return null;
  const candidate = input as Record<string, unknown>;
  const source = candidate.source;
  if (source !== 'startgg' && source !== 'challonge') return null;

  const tournamentSlug = String(candidate.tournamentSlug ?? '').trim();
  const expiresAt = Number(candidate.expiresAt);
  if (!tournamentSlug || !Number.isFinite(expiresAt) || expiresAt <= 0) return null;

  const rawName = String(candidate.tournamentName ?? '').trim();
  const tournamentName = rawName || formatTournamentSlugFallback(tournamentSlug);

  return {
    source,
    tournamentSlug,
    tournamentName,
    expiresAt,
  };
};

const dedupeParticipations = (items: TournamentParticipation[]): TournamentParticipation[] => {
  const byKey = new Map<string, TournamentParticipation>();
  for (const item of items) {
    const key = getTournamentKey(item.source, item.tournamentSlug);
    const prev = byKey.get(key);
    if (!prev) {
      byKey.set(key, item);
      continue;
    }
    byKey.set(key, {
      source: item.source,
      tournamentSlug: item.tournamentSlug,
      tournamentName: item.tournamentName || prev.tournamentName,
      expiresAt: Math.max(prev.expiresAt, item.expiresAt),
    });
  }
  return Array.from(byKey.values());
};

const readTournamentPlayersFromStorage = (): TournamentPlayersMap => {
  const parsed = readJsonStorage<unknown>(LS_KEYS.TOURNAMENT_PLAYERS);
  if (typeof parsed !== 'object' || parsed === null) return {};

  const result: TournamentPlayersMap = {};
  Object.entries(parsed as Record<string, unknown>).forEach(([playerId, value]) => {
    if (!playerId || typeof value !== 'object' || value === null) return;
    const candidate = value as Record<string, unknown>;
    if (!Array.isArray(candidate.tournaments)) return;

    const tournaments = dedupeParticipations(
      candidate.tournaments
        .map((entry) => normalizeParticipation(entry))
        .filter((entry): entry is TournamentParticipation => entry !== null),
    );
    if (tournaments.length === 0) return;

    result[playerId] = {
      tournamentOnly: Boolean(candidate.tournamentOnly),
      tournaments,
    };
  });

  return result;
};

export const tournamentPlayersRef = ref<TournamentPlayersMap>(readTournamentPlayersFromStorage());

const persistTournamentPlayers = (next: TournamentPlayersMap): void => {
  tournamentPlayersRef.value = next;
  writeJsonStorage(LS_KEYS.TOURNAMENT_PLAYERS, next);
};

export const setTournamentPlayersMap = (next: TournamentPlayersMap): void => {
  persistTournamentPlayers({ ...next });
};

export const reloadTournamentPlayersFromStorage = (): void => {
  tournamentPlayersRef.value = readTournamentPlayersFromStorage();
};

const upsertParticipation = (
  existing: TournamentParticipation[],
  incoming: TournamentParticipation,
): TournamentParticipation[] => {
  const targetKey = getTournamentKey(incoming.source, incoming.tournamentSlug);
  let replaced = false;
  const updated = existing.map((entry) => {
    if (getTournamentKey(entry.source, entry.tournamentSlug) !== targetKey) {
      return entry;
    }
    replaced = true;
    return {
      source: incoming.source,
      tournamentSlug: incoming.tournamentSlug,
      tournamentName: incoming.tournamentName || entry.tournamentName,
      expiresAt: incoming.expiresAt,
    };
  });
  return replaced ? updated : [...updated, incoming];
};

export const recordTournamentParticipationsBatch = (
  entries: TournamentParticipationInput[],
): void => {
  if (entries.length === 0) return;

  const next: TournamentPlayersMap = { ...tournamentPlayersRef.value };
  let changed = false;

  for (const entry of entries) {
    const normalized = normalizeParticipation(entry.participation);
    if (!entry.playerId || !normalized) continue;

    const current = next[entry.playerId];
    if (current) {
      next[entry.playerId] = {
        tournamentOnly: entry.tournamentOnly ? current.tournamentOnly : false,
        tournaments: upsertParticipation(current.tournaments, normalized),
      };
    } else {
      next[entry.playerId] = {
        tournamentOnly: entry.tournamentOnly,
        tournaments: [normalized],
      };
    }
    changed = true;
  }

  if (changed) {
    persistTournamentPlayers(next);
  }
};

export const saveTournamentPlayersToRoster = (ids: string[]): void => {
  if (ids.length === 0) return;
  const next: TournamentPlayersMap = { ...tournamentPlayersRef.value };
  let changed = false;

  for (const id of ids) {
    const current = next[id];
    if (!current || !current.tournamentOnly) continue;
    if (current.tournaments.length > 0) {
      next[id] = { ...current, tournamentOnly: false };
    } else {
      delete next[id];
    }
    changed = true;
  }

  if (changed) {
    persistTournamentPlayers(next);
  }
};

export const removeTournamentPlayers = (ids: string[]): void => {
  if (ids.length === 0) return;
  const next: TournamentPlayersMap = { ...tournamentPlayersRef.value };
  let changed = false;

  for (const id of ids) {
    if (id in next) {
      delete next[id];
      changed = true;
    }
  }

  if (changed) {
    persistTournamentPlayers(next);
  }
};

export const removeTournamentPlayer = (id: string): void => {
  removeTournamentPlayers([id]);
};

export const mergeTournamentPlayers = (targetId: string, sourceIds: string[]): void => {
  if (!targetId || sourceIds.length === 0) return;

  const next: TournamentPlayersMap = { ...tournamentPlayersRef.value };
  const targetRecord = next[targetId];
  const collected: TournamentParticipation[] = [...(targetRecord?.tournaments ?? [])];
  let changed = false;

  for (const srcId of sourceIds) {
    if (srcId === targetId) continue;
    const srcRecord = next[srcId];
    if (srcRecord) {
      collected.push(...srcRecord.tournaments);
      delete next[srcId];
      changed = true;
    }
  }

  const mergedTournaments = dedupeParticipations(collected);
  if (mergedTournaments.length > 0) {
    next[targetId] = {
      tournamentOnly: targetRecord?.tournamentOnly ?? false,
      tournaments: mergedTournaments,
    };
    changed = true;
  } else if (targetRecord) {
    delete next[targetId];
    changed = true;
  }

  if (changed) {
    persistTournamentPlayers(next);
  }
};

export const isTournamentOnlyPlayer = (id: string): boolean =>
  Boolean(tournamentPlayersRef.value[id]?.tournamentOnly);

export const getPlayerTournaments = (id: string): TournamentParticipation[] =>
  tournamentPlayersRef.value[id]?.tournaments ?? [];

export const cleanupExpiredTournamentPlayers = (
  nowEpochSeconds: number,
  protectedTournamentKeys?: ReadonlySet<string>,
): string[] => {
  const expiredTournamentOnlyIds: string[] = [];
  const next: TournamentPlayersMap = { ...tournamentPlayersRef.value };
  let changed = false;

  for (const [id, record] of Object.entries(next)) {
    const remaining = record.tournaments.filter(
      (entry) =>
        entry.expiresAt > nowEpochSeconds ||
        Boolean(protectedTournamentKeys?.has(getTournamentKey(entry.source, entry.tournamentSlug))),
    );
    if (remaining.length === 0) {
      delete next[id];
      changed = true;
      if (record.tournamentOnly) {
        expiredTournamentOnlyIds.push(id);
      }
    } else if (remaining.length !== record.tournaments.length) {
      next[id] = { ...record, tournaments: remaining };
      changed = true;
    }
  }

  if (changed) {
    persistTournamentPlayers(next);
  }

  return expiredTournamentOnlyIds;
};
