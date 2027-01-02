import { defineStore } from 'pinia';
import { computed, onScopeDispose, ref, watch } from 'vue';
import { wsInitialized } from '@/bridge/client';
import { attachedBracketReplicant, playersReplicant } from '@/bridge/replicants';
import type { Schemas, ImportedPlayer } from '@/types';
import { readStorageSnapshot, syncStateWithReplicant } from './store-sync';
import { LS_KEYS } from '@/shared/constants';
import { readJsonStorage } from '@/shared/storage';
import { computeMergedPlayerPreview, getCoreTag, normalizePlayerRecord } from '@/shared/players';
import { useScoreboardStore } from './scoreboard';
import {
  pruneExpiredTournamentPlayers,
  getPlayerTournaments,
  getTournamentKey,
  isTournamentOnlyPlayer,
  mergeTournamentPlayers,
  reloadTournamentPlayers,
  removeTournamentPlayer,
  removeTournamentPlayers,
  promotePlayersToRoster,
  tournamentPlayersRef,
  type TournamentParticipation,
  type TournamentSource,
} from './tournament-players';

export interface ActiveTournamentSummary {
  key: string;
  source: TournamentSource;
  slug: string;
  name: string;
  playerCount: number;
  tournamentOnlyCount: number;
  expiresAt: number;
}

type PlayersMap = Schemas.Players;
type Player = PlayersMap[string];

const STORAGE_KEY = LS_KEYS.PLAYERS;

interface PlayerLookupIndex {
  byStartggId: Map<string, string>;
  byChallongeId: Map<string, string>;
  byCoreTag: Map<string, string>;
}

const indexPlayerRecord = (index: PlayerLookupIndex, id: string, player: Player): void => {
  if (player.startggId && !index.byStartggId.has(player.startggId)) {
    index.byStartggId.set(player.startggId, id);
  }
  if (player.challongeId && !index.byChallongeId.has(player.challongeId)) {
    index.byChallongeId.set(player.challongeId, id);
  }
  const coreTag = getCoreTag(player.gamertag);
  if (coreTag && !index.byCoreTag.has(coreTag)) {
    index.byCoreTag.set(coreTag, id);
  }
};

const buildPlayerLookupIndex = (map: PlayersMap): PlayerLookupIndex => {
  const index: PlayerLookupIndex = {
    byStartggId: new Map(),
    byChallongeId: new Map(),
    byCoreTag: new Map(),
  };
  for (const [id, player] of Object.entries(map)) {
    indexPlayerRecord(index, id, player);
  }
  return index;
};

const lookupPlayerInIndex = (
  index: PlayerLookupIndex,
  imported: Pick<ImportedPlayer, 'startggId' | 'challongeId' | 'gamertag'>,
): string | null => {
  if (imported.startggId) {
    const found = index.byStartggId.get(imported.startggId);
    if (found) return found;
  }
  if (imported.challongeId) {
    const found = index.byChallongeId.get(imported.challongeId);
    if (found) return found;
  }
  const normalizedTag = getCoreTag(imported.gamertag);
  if (!normalizedTag) return null;
  return index.byCoreTag.get(normalizedTag) ?? null;
};

const mergePlayerWithIncoming = (existing: Player, incoming: ImportedPlayer): Player =>
  normalizePlayerRecord({
    gamertag: existing.gamertag || incoming.gamertag,
    name: existing.name || incoming.name || incoming.gamertag,
    team: existing.team || incoming.team || '',
    country: existing.country || incoming.country || '',
    twitter: existing.twitter || incoming.twitter || '',
    twitch: existing.twitch || incoming.twitch || '',
    avatarUrl: existing.avatarUrl || incoming.avatarUrl || '',
    startggId: incoming.startggId || existing.startggId,
    challongeId: incoming.challongeId || existing.challongeId,
  });

const willEnrichExistingPlayer = (existing: Player, incoming: ImportedPlayer): boolean =>
  Boolean(
    (!existing.team && incoming.team) ||
    (!existing.country && incoming.country) ||
    (!existing.twitter && incoming.twitter) ||
    (!existing.twitch && incoming.twitch) ||
    (!existing.avatarUrl && incoming.avatarUrl) ||
    (incoming.startggId && existing.startggId !== incoming.startggId) ||
    (incoming.challongeId && existing.challongeId !== incoming.challongeId),
  );

export interface BatchImportedPlayerResult {
  playerId: string;
  existed: boolean;
  enriched: boolean;
}

const normalizePlayers = (input: unknown): PlayersMap => {
  if (typeof input !== 'object' || input === null) {
    return {};
  }
  const result: PlayersMap = {};
  Object.entries(input as Record<string, unknown>).forEach(([id, value]) => {
    if (!id) {
      return;
    }
    result[id] = normalizePlayerRecord(value);
  });
  return result;
};

export const usePlayersStore = defineStore('players', () => {
  const players = ref<PlayersMap>({});

  const tournamentPlayers = computed(() => tournamentPlayersRef.value);

  const isTournamentOnly = (id: string): boolean => isTournamentOnlyPlayer(id);

  const playerTournaments = (id: string): TournamentParticipation[] => getPlayerTournaments(id);

  const activeTournaments = computed<ActiveTournamentSummary[]>(() => {
    const byKey = new Map<string, ActiveTournamentSummary>();
    const metaMap = tournamentPlayersRef.value;

    for (const id of Object.keys(players.value)) {
      const record = metaMap[id];
      if (!record || record.tournaments.length === 0) continue;

      for (const entry of record.tournaments) {
        const key = getTournamentKey(entry.source, entry.tournamentSlug);
        const existing = byKey.get(key);
        if (existing) {
          existing.playerCount += 1;
          if (record.tournamentOnly) existing.tournamentOnlyCount += 1;
          if (entry.expiresAt > existing.expiresAt) existing.expiresAt = entry.expiresAt;
        } else {
          byKey.set(key, {
            key,
            source: entry.source,
            slug: entry.tournamentSlug,
            name: entry.tournamentName,
            playerCount: 1,
            tournamentOnlyCount: record.tournamentOnly ? 1 : 0,
            expiresAt: entry.expiresAt,
          });
        }
      }
    }

    return Array.from(byKey.values()).sort((a, b) => a.name.localeCompare(b.name));
  });

  const replicant = playersReplicant;
  const storageSnapshot = readStorageSnapshot(STORAGE_KEY, normalizePlayers);
  if (storageSnapshot) {
    players.value = storageSnapshot;
  }

  syncStateWithReplicant(players, replicant, normalizePlayers, STORAGE_KEY);
  reloadTournamentPlayers();

  if (typeof window !== 'undefined') {
    const handleStorageChange = (e: StorageEvent) => {
      if (e.key === LS_KEYS.TOURNAMENT_PLAYERS) {
        reloadTournamentPlayers();
      }
    };
    window.addEventListener('storage', handleStorageChange);
    onScopeDispose(() => {
      window.removeEventListener('storage', handleStorageChange);
    });
  }

  const upsertPlayer = (id: string, player: Partial<Player> & { gamertag: string }) => {
    players.value = {
      ...players.value,
      [id]: normalizePlayerRecord(player),
    };
  };

  const removePlayer = (id: string) => {
    const next = { ...players.value };
    delete next[id];
    players.value = next;
    removeTournamentPlayer(id);
  };

  const bulkRemovePlayers = (ids: string[]) => {
    const next = { ...players.value };
    ids.forEach((id) => {
      delete next[id];
    });
    players.value = next;
    removeTournamentPlayers(ids);
  };

  const bulkSetField = (ids: string[], field: 'team' | 'country', value: string) => {
    const trimmed = value.trim();
    const next = { ...players.value };
    ids.forEach((id) => {
      if (next[id]) {
        next[id] = { ...next[id], [field]: trimmed };
      }
    });
    players.value = next;
  };

  const bulkSetTeam = (ids: string[], teamName: string) => bulkSetField(ids, 'team', teamName);
  const bulkSetCountry = (ids: string[], countryCode: string) =>
    bulkSetField(ids, 'country', countryCode);

  const saveToRoster = (ids: string[]) => promotePlayersToRoster(ids);

  const mergePlayers = (targetId: string, sourceIds: string[]) => {
    bulkMergePlayers([{ targetId, sourceIds }]);
  };

  const bulkMergePlayers = (groups: { targetId: string; sourceIds: string[] }[]) => {
    if (groups.length === 0) return;

    const next = { ...players.value };
    const tournamentMerges: { targetId: string; validSourceIds: string[] }[] = [];
    let changed = false;

    for (const group of groups) {
      const currentTarget = next[group.targetId];
      if (!currentTarget) continue;

      const validSourceIds = group.sourceIds.filter(
        (id) => id !== group.targetId && Boolean(next[id]),
      );
      if (validSourceIds.length === 0) continue;

      const sources = validSourceIds.map((id) => next[id]!);
      next[group.targetId] = computeMergedPlayerPreview(currentTarget, sources);
      for (const srcId of validSourceIds) {
        delete next[srcId];
      }
      tournamentMerges.push({ targetId: group.targetId, validSourceIds });
      changed = true;
    }

    if (!changed) return;

    players.value = next;
    const scoreboardStore = useScoreboardStore();
    const curSb = scoreboardStore.scoreboard;
    let nextSb = curSb;
    let sbChanged = false;

    for (const { targetId, validSourceIds } of tournamentMerges) {
      mergeTournamentPlayers(targetId, validSourceIds);
      const sourceSet = new Set(validSourceIds);
      if (sourceSet.has(nextSb.leftPlayerId)) {
        nextSb = { ...nextSb, leftPlayerId: targetId };
        sbChanged = true;
      }
      if (sourceSet.has(nextSb.rightPlayerId)) {
        nextSb = { ...nextSb, rightPlayerId: targetId };
        sbChanged = true;
      }
      if (sourceSet.has(nextSb.leftPartner.playerId)) {
        nextSb = { ...nextSb, leftPartner: { ...nextSb.leftPartner, playerId: targetId } };
        sbChanged = true;
      }
      if (sourceSet.has(nextSb.rightPartner.playerId)) {
        nextSb = { ...nextSb, rightPartner: { ...nextSb.rightPartner, playerId: targetId } };
        sbChanged = true;
      }
    }
    if (sbChanged) {
      scoreboardStore.setScoreboard(nextSb);
    }
  };

  const playerLookupIndex = computed(() => buildPlayerLookupIndex(players.value));

  const findExistingPlayer = (
    imported: Pick<ImportedPlayer, 'startggId' | 'challongeId' | 'gamertag'>,
  ): string | null => lookupPlayerInIndex(playerLookupIndex.value, imported);

  const mergeIncomingPlayer = (existingId: string, incoming: ImportedPlayer): void => {
    const existing = players.value[existingId];
    if (!existing) return;
    players.value = {
      ...players.value,
      [existingId]: mergePlayerWithIncoming(existing, incoming),
    };
  };

  const applyImportedPlayersBatch = (
    incomingPlayers: ImportedPlayer[],
  ): BatchImportedPlayerResult[] => {
    if (incomingPlayers.length === 0) return [];

    const next: PlayersMap = { ...players.value };
    const index = buildPlayerLookupIndex(next);
    const results: BatchImportedPlayerResult[] = [];

    for (const incoming of incomingPlayers) {
      const existingId = lookupPlayerInIndex(index, incoming);
      if (existingId && next[existingId]) {
        const existing = next[existingId]!;
        const enriched = willEnrichExistingPlayer(existing, incoming);
        const merged = mergePlayerWithIncoming(existing, incoming);
        next[existingId] = merged;
        indexPlayerRecord(index, existingId, merged);
        results.push({ playerId: existingId, existed: true, enriched });
      } else {
        const normalized = normalizePlayerRecord(incoming);
        next[incoming.id] = normalized;
        indexPlayerRecord(index, incoming.id, normalized);
        results.push({ playerId: incoming.id, existed: false, enriched: false });
      }
    }

    players.value = next;
    return results;
  };

  const importPlayersBatch = (
    incomingMap: PlayersMap,
    mode: 'merge' | 'replace',
  ): { added: number; updated: number; total: number } => {
    const normalizedIncoming = normalizePlayers(incomingMap);
    const incomingEntries = Object.entries(normalizedIncoming);

    if (mode === 'replace') {
      const existingIds = Object.keys(players.value);
      players.value = normalizedIncoming;
      const incomingIdSet = new Set(Object.keys(normalizedIncoming));
      const removedIds = existingIds.filter((id) => !incomingIdSet.has(id));
      removeTournamentPlayers(removedIds);
      return {
        added: incomingEntries.length,
        updated: 0,
        total: incomingEntries.length,
      };
    }

    const next = { ...players.value };
    const index = buildPlayerLookupIndex(next);
    let added = 0;
    let updated = 0;

    for (const [incomingId, incomingPlayer] of incomingEntries) {
      if (!incomingPlayer.gamertag) continue;
      const existingId = next[incomingId] ? incomingId : lookupPlayerInIndex(index, incomingPlayer);

      if (existingId && next[existingId]) {
        const merged = computeMergedPlayerPreview(next[existingId]!, [incomingPlayer]);
        next[existingId] = merged;
        indexPlayerRecord(index, existingId, merged);
        updated++;
      } else {
        next[incomingId] = incomingPlayer;
        indexPlayerRecord(index, incomingId, incomingPlayer);
        added++;
      }
    }

    players.value = next;
    return { added, updated, total: added + updated };
  };

  const rows = computed(() =>
    Object.entries(players.value).map(([id, player]) => ({
      id,
      ...player,
    })),
  );

  const normalizedGamertags = computed(() => {
    const tags = new Set<string>();
    for (const player of Object.values(players.value)) {
      const normalized = player.gamertag.trim().toLowerCase();
      if (normalized) tags.add(normalized);
    }
    return tags;
  });

  const getPinnedTournamentKeys = (): Set<string> => {
    const keys = new Set<string>();
    const candidate =
      attachedBracketReplicant.data !== undefined
        ? attachedBracketReplicant.data
        : readJsonStorage<Schemas.AttachedBracket>(LS_KEYS.ATTACHED_BRACKET);
    if (
      candidate &&
      (candidate.provider === 'startgg' || candidate.provider === 'challonge') &&
      typeof candidate.tournamentSlug === 'string' &&
      candidate.tournamentSlug.trim()
    ) {
      keys.add(getTournamentKey(candidate.provider, candidate.tournamentSlug.trim()));
    }
    return keys;
  };

  const runExpiredCleanup = () => {
    // Wait until server init has hydrated players so stale/empty localStorage never wipes the roster.
    if (!wsInitialized.value || replicant.data === undefined) {
      return;
    }
    const now = Math.floor(Date.now() / 1000);
    const expiredIds = pruneExpiredTournamentPlayers(now, getPinnedTournamentKeys());
    if (expiredIds.length > 0) {
      const next = { ...players.value };
      let removedAny = false;
      expiredIds.forEach((id) => {
        if (id in next) {
          delete next[id];
          removedAny = true;
        }
      });
      if (removedAny) {
        players.value = next;
      }
    }
  };

  watch(
    wsInitialized,
    (ready) => {
      if (ready) {
        runExpiredCleanup();
      }
    },
    { immediate: true },
  );
  const cleanupInterval = setInterval(runExpiredCleanup, 60 * 1000);

  onScopeDispose(() => clearInterval(cleanupInterval));

  return {
    players,
    tournamentPlayers,
    activeTournaments,
    isTournamentOnly,
    getPlayerTournaments: playerTournaments,
    rows,
    normalizedGamertags,
    upsertPlayer,
    removePlayer,
    bulkRemovePlayers,
    bulkSetTeam,
    bulkSetCountry,
    saveToRoster,
    mergePlayers,
    bulkMergePlayers,
    findExistingPlayer,
    mergeIncomingPlayer,
    applyImportedPlayersBatch,
    importPlayersBatch,
  };
});
