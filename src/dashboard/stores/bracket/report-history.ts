import { computed, type ComputedRef, type Ref } from 'vue';
import { LS_KEYS } from '@/shared/constants';
import { writeJsonStorage } from '@/shared/storage';
import type { BracketSet } from '@/types';
import {
  MAX_REPORT_HISTORY_ENTRIES,
  buildScoresCsvFromMatch,
  type AttachedBracket,
  type ReportHistoryEntry,
} from './storage';

export interface ReportHistoryContext {
  allReportHistory: Ref<Record<string, ReportHistoryEntry[]>>;
  currentTournamentKey: ComputedRef<string>;
  currentTournamentSlug: ComputedRef<string>;
  provider: Ref<'startgg' | 'challonge' | null>;
  attached: Ref<AttachedBracket>;
  matches: Ref<BracketSet[]>;
}

export function createReportHistoryHelpers(ctx: ReportHistoryContext) {
  const reportHistory = computed<ReportHistoryEntry[]>(
    () => ctx.allReportHistory.value[ctx.currentTournamentKey.value] ?? [],
  );

  // include remote completed matches so TOs can undo/edit results reported outside Scoreko
  const combinedReportHistory = computed<ReportHistoryEntry[]>(() => {
    const prov = ctx.provider.value || ctx.attached.value.provider;
    const slug = ctx.currentTournamentSlug.value;
    const remoteById = new Map<string, BracketSet>();
    for (const m of ctx.matches.value) {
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
      for (const m of ctx.matches.value) {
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

  const recordReportHistory = (
    match: BracketSet | null,
    matchId: string,
    winnerId: string,
    scoresCsv?: string,
  ) => {
    const key = ctx.currentTournamentKey.value;
    const prov = ctx.provider.value || ctx.attached.value.provider || 'startgg';
    const existingList = ctx.allReportHistory.value[key] ?? [];
    const entry: ReportHistoryEntry = {
      id: `${matchId}:${Date.now()}`,
      tournamentSlug: ctx.currentTournamentSlug.value,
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
    ctx.allReportHistory.value = {
      ...ctx.allReportHistory.value,
      [key]: updated,
    };
    writeJsonStorage(LS_KEYS.REPORT_HISTORY_BY_TOURNAMENT, ctx.allReportHistory.value);
  };

  const removeReportHistoryEntry = (entryId: string, matchId?: string) => {
    const key = ctx.currentTournamentKey.value;
    const existingList = ctx.allReportHistory.value[key] ?? [];
    ctx.allReportHistory.value = {
      ...ctx.allReportHistory.value,
      [key]: existingList.filter(
        (item) => item.id !== entryId && (matchId ? item.matchId !== matchId : true),
      ),
    };
    writeJsonStorage(LS_KEYS.REPORT_HISTORY_BY_TOURNAMENT, ctx.allReportHistory.value);
  };

  return {
    reportHistory,
    combinedReportHistory,
    recordReportHistory,
    removeReportHistoryEntry,
  };
}
