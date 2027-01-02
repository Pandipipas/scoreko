import { ref, computed, type Ref } from 'vue';
import { getGameFormatByGame } from '@/shared/characters';
import { resolveCountryCode } from '@/shared/countries';
import type { BracketPlayer, BracketSet, ImportedPlayer, Schemas, StreamQueueSet } from '@/types';
import { useBracketStore } from '../stores/bracket';
import { usePlayersStore } from '../stores/players';
import { createEmptyPartner, useScoreboardStore } from '../stores/scoreboard';
import { t } from '../i18n';
import { detectGrandFinalStage } from '../util/match-format';
import { useNotify } from './useNotify';
import {
  CUSTOM_LEFT_PARTNER_ID,
  CUSTOM_LEFT_PLAYER_ID,
  CUSTOM_RIGHT_PARTNER_ID,
  CUSTOM_RIGHT_PLAYER_ID,
} from './usePlayerSide';

export type ReportScoreValue = number | 'DQ' | null;

export interface MatchReportPayload {
  winnerId: string | null;
  scoresCsv: string;
  isDq: boolean;
}

export function formatBracketPlayerName(
  player:
    { gamertag?: string | null; partner?: { gamertag?: string | null } | null } | null | undefined,
  fallback = 'TBD',
): string {
  const primary = player?.gamertag?.trim() || '';
  const partner = player?.partner?.gamertag?.trim() || '';
  if (primary && partner) return `${primary} / ${partner}`;
  return primary || partner || fallback;
}

export function buildMatchReport(
  match: Pick<BracketSet, 'player1' | 'player2'>,
  p1Score: ReportScoreValue,
  p2Score: ReportScoreValue,
  provider: 'startgg' | 'challonge' | null,
): MatchReportPayload {
  let winnerId: string | null = null;

  if (p2Score === 'DQ' && p1Score !== 'DQ') {
    winnerId = match.player1?.id ?? null;
  } else if (p1Score === 'DQ' && p2Score !== 'DQ') {
    winnerId = match.player2?.id ?? null;
  } else if (typeof p1Score === 'number' && typeof p2Score === 'number') {
    if (p1Score > p2Score) winnerId = match.player1?.id ?? null;
    else if (p2Score > p1Score) winnerId = match.player2?.id ?? null;
  }

  const isDq = p1Score === 'DQ' || p2Score === 'DQ';
  let scoresCsv = '';
  if (isDq) {
    // challonge uses -1 in scores_csv for a DQ; start.gg uses 0-0 + the isDq flag
    if (provider === 'challonge') {
      const p1Str = p1Score === 'DQ' ? '-1' : '0';
      const p2Str = p2Score === 'DQ' ? '-1' : '0';
      scoresCsv = `${p1Str}-${p2Str}`;
    } else {
      scoresCsv = '0-0';
    }
  } else if (typeof p1Score === 'number' && typeof p2Score === 'number') {
    scoresCsv = `${p1Score}-${p2Score}`;
  }

  return { winnerId, scoresCsv, isDq };
}

export function isPlayer1OnLeft(
  match: Pick<BracketSet, 'player1' | 'player2'>,
  scoreboard: Pick<
    Schemas.Scoreboard,
    'leftPlayerId' | 'rightPlayerId' | 'leftNameOverride' | 'rightNameOverride'
  >,
  players: Schemas.Players,
  provider: 'startgg' | 'challonge' | null,
): boolean {
  const { leftPlayerId, rightPlayerId, leftNameOverride, rightNameOverride } = scoreboard;

  const matchesBracketSide = (
    bracketPlayer: BracketPlayer | null,
    localId: string,
    overrideName: string,
  ): boolean => {
    if (!bracketPlayer) return false;
    const entries = bracketPlayer.partner
      ? [bracketPlayer, bracketPlayer.partner]
      : [bracketPlayer];
    return entries.some((entry) => {
      if (localId && entry.id === localId) return true;
      const record = localId ? players[localId] : undefined;
      if (record) {
        if (provider === 'startgg' && record.startggId && record.startggId === entry.id) {
          return true;
        }
        if (provider === 'challonge' && record.challongeId && record.challongeId === entry.id) {
          return true;
        }
        if (
          entry.gamertag &&
          record.gamertag.trim().toLowerCase() === entry.gamertag.trim().toLowerCase()
        ) {
          return true;
        }
      }
      const display = (overrideName || record?.gamertag || '').trim().toLowerCase();
      return Boolean(entry.gamertag && display && display === entry.gamertag.trim().toLowerCase());
    });
  };

  if (matchesBracketSide(match.player1, rightPlayerId, rightNameOverride)) return false;
  if (matchesBracketSide(match.player2, leftPlayerId, leftNameOverride)) return false;
  if (matchesBracketSide(match.player1, leftPlayerId, leftNameOverride)) return true;
  if (matchesBracketSide(match.player2, rightPlayerId, rightNameOverride)) return true;

  return true;
}

export function streamQueueSetToBracketSet(
  set: StreamQueueSet,
  existingMatches: BracketSet[] = [],
  streamName?: string,
): BracketSet {
  const existing = existingMatches.find((m) => m.id === set.id);
  if (existing) {
    return existing;
  }
  return {
    id: set.id,
    fullRoundText: set.fullRoundText,
    round: 0,
    player1: set.player1,
    player2: set.player2,
    state: set.state ?? 'pending',
    identifier: set.identifier,
    stationName: set.stationName,
    ...(streamName ? { streamName } : {}),
  };
}

export function findBracketPlayerId(
  player: Pick<BracketPlayer, 'id' | 'gamertag'> | null | undefined,
  playersStore: {
    players: Record<string, unknown>;
    findExistingPlayer: (
      imported: Pick<ImportedPlayer, 'startggId' | 'challongeId' | 'gamertag'>,
    ) => string | null;
  },
  provider: 'startgg' | 'challonge' | null,
): string | null {
  if (!player) return null;
  if (player.id && playersStore.players[player.id]) {
    return player.id;
  }
  return playersStore.findExistingPlayer({
    gamertag: player.gamertag,
    startggId: provider === 'startgg' ? player.id : undefined,
    challongeId: provider === 'challonge' ? player.id : undefined,
  });
}

export function useMatchCoverage() {
  const bracketStore = useBracketStore();
  const playersStore = usePlayersStore();
  const scoreboardStore = useScoreboardStore();
  const { notifyInfo, notifySuccess } = useNotify();

  const resolveBracketIdentity = (
    entry: Pick<BracketPlayer, 'id' | 'gamertag' | 'team'>,
    customId: string,
  ) => {
    const resolvedId = findBracketPlayerId(entry, playersStore, bracketStore.provider);
    const existing = resolvedId ? playersStore.players[resolvedId] : undefined;
    if (resolvedId) {
      const missingTeam = !existing?.team?.trim() && Boolean(entry.team?.trim());
      const missingPlatformId =
        (bracketStore.provider === 'startgg' && !existing?.startggId && Boolean(entry.id)) ||
        (bracketStore.provider === 'challonge' && !existing?.challongeId && Boolean(entry.id));

      if (missingTeam || missingPlatformId) {
        playersStore.mergeIncomingPlayer(resolvedId, {
          id: entry.id,
          gamertag: entry.gamertag,
          name: existing?.name || '',
          team: entry.team ?? '',
          country: '',
          twitter: '',
          startggId: bracketStore.provider === 'startgg' ? entry.id : undefined,
          challongeId: bracketStore.provider === 'challonge' ? entry.id : undefined,
        });
      }
    }

    return {
      playerId: resolvedId || customId,
      nameOverride: resolvedId ? '' : entry.gamertag,
      teamOverride: resolvedId ? '' : (entry.team ?? ''),
      countryOverride: resolveCountryCode(existing?.country),
    };
  };

  const applyPlayerToSide = (
    side: 'left' | 'right',
    player: BracketPlayer | null,
    newScoreboard: Schemas.Scoreboard,
    supportsDuo: boolean,
    hasDuoEntrant: boolean,
  ) => {
    if (!player) return;

    const isLeft = side === 'left';
    const primary = resolveBracketIdentity(
      player,
      isLeft ? CUSTOM_LEFT_PLAYER_ID : CUSTOM_RIGHT_PLAYER_ID,
    );
    const partner =
      supportsDuo && player.partner
        ? resolveBracketIdentity(
            player.partner,
            isLeft ? CUSTOM_LEFT_PARTNER_ID : CUSTOM_RIGHT_PARTNER_ID,
          )
        : null;

    if (isLeft) {
      newScoreboard.leftPlayerId = primary.playerId;
      newScoreboard.leftNameOverride = primary.nameOverride;
      newScoreboard.leftTeamOverride = primary.teamOverride;
      newScoreboard.leftCountryOverride = primary.countryOverride;
      newScoreboard.leftScore = 0;
      if (partner) {
        newScoreboard.leftPartner = { ...partner };
        newScoreboard.leftDuoEnabled = true;
      } else if (hasDuoEntrant) {
        newScoreboard.leftDuoEnabled = false;
      }
    } else {
      newScoreboard.rightPlayerId = primary.playerId;
      newScoreboard.rightNameOverride = primary.nameOverride;
      newScoreboard.rightTeamOverride = primary.teamOverride;
      newScoreboard.rightCountryOverride = primary.countryOverride;
      newScoreboard.rightScore = 0;
      if (partner) {
        newScoreboard.rightPartner = { ...partner };
        newScoreboard.rightDuoEnabled = true;
      } else if (hasDuoEntrant) {
        newScoreboard.rightDuoEnabled = false;
      }
    }
  };

  const coverMatchSet = (match: BracketSet) => {
    if (bracketStore.activeMatchId === match.id) {
      bracketStore.setActiveMatch(null);
      notifyInfo(t('bracketMatchUncovered'));
      return;
    }

    bracketStore.setActiveMatch(match);

    const newScoreboard = {
      ...scoreboardStore.scoreboard,
      leftPartner: createEmptyPartner(),
      rightPartner: createEmptyPartner(),
    };
    const supportsDuo = getGameFormatByGame(newScoreboard.game).maxPlayersPerSide >= 2;
    const hasDuoEntrant = Boolean(match.player1?.partner || match.player2?.partner);
    applyPlayerToSide('left', match.player1, newScoreboard, supportsDuo, hasDuoEntrant);
    applyPlayerToSide('right', match.player2, newScoreboard, supportsDuo, hasDuoEntrant);

    const { isGrandFinal, isGrandFinalReset } = detectGrandFinalStage(match.fullRoundText);
    if (isGrandFinal && !isGrandFinalReset) {
      const matches = bracketStore.matches;
      const wfMatch = matches.find((m: BracketSet) => m.fullRoundText === 'Winners Final');
      const lfMatch = matches.find((m: BracketSet) => m.fullRoundText === 'Losers Final');

      let p1Status = '';
      let p2Status = '';

      if (wfMatch?.winnerId) {
        if (match.player1?.id === wfMatch.winnerId) p1Status = 'W';
        else if (match.player2?.id === wfMatch.winnerId) p2Status = 'W';
      }
      if (lfMatch?.winnerId) {
        if (match.player1?.id === lfMatch.winnerId) p1Status = 'L';
        else if (match.player2?.id === lfMatch.winnerId) p2Status = 'L';
      }

      if (p1Status === 'W' && !p2Status) p2Status = 'L';
      else if (p2Status === 'W' && !p1Status) p1Status = 'L';
      else if (p1Status === 'L' && !p2Status) p2Status = 'W';
      else if (p2Status === 'L' && !p1Status) p1Status = 'W';
      else if (!p1Status && !p2Status) {
        p1Status = 'W';
        p2Status = 'L';
      }

      newScoreboard.leftBracketStatus = p1Status;
      newScoreboard.rightBracketStatus = p2Status;
    } else {
      newScoreboard.leftBracketStatus = '';
      newScoreboard.rightBracketStatus = '';
    }

    newScoreboard.round = match.fullRoundText;
    scoreboardStore.setScoreboard(newScoreboard);

    notifySuccess(t('bracketMatchCovered'));

    if (
      bracketStore.autoMarkInProgress &&
      (match.state === 'pending' || match.state === 'called') &&
      match.player1?.id &&
      match.player2?.id
    ) {
      void bracketStore.markMatchInProgress(match.id, { silent: true });
    }
  };

  return { coverMatchSet };
}

export function useCoverMatch(matchRef: Ref<BracketSet>) {
  const bracketStore = useBracketStore();
  const { notifyWarning } = useNotify();
  const { coverMatchSet } = useMatchCoverage();

  const isSubmittingReport = ref(false);
  const reportData = ref<{
    p1Score: ReportScoreValue;
    p2Score: ReportScoreValue;
  }>({
    p1Score: null,
    p2Score: null,
  });

  const mapScoreForReport = (score: number | string | null | undefined): ReportScoreValue => {
    if (score === null || score === undefined || score === '') return null;
    if (score === 'DQ') return 'DQ';
    const num = typeof score === 'string' ? parseInt(score, 10) : score;
    if (isNaN(num)) return null;
    if (num === -1) return 'DQ';
    return num;
  };

  const openGridReport = () => {
    reportData.value = {
      p1Score: mapScoreForReport(matchRef.value?.player1?.score),
      p2Score: mapScoreForReport(matchRef.value?.player2?.score),
    };
  };

  const setGridScore = (playerIndex: 1 | 2, score: number | 'DQ') => {
    if (playerIndex === 1) {
      reportData.value.p1Score = score;
    } else {
      reportData.value.p2Score = score;
    }
  };

  const stepGridScore = (playerIndex: 1 | 2, delta: -1 | 1) => {
    const current = playerIndex === 1 ? reportData.value.p1Score : reportData.value.p2Score;
    const base = typeof current === 'number' ? current : 0;
    const next = Math.min(99, Math.max(0, base + delta));
    setGridScore(playerIndex, next);
  };

  const reportPayload = computed(() =>
    buildMatchReport(
      matchRef.value,
      reportData.value.p1Score,
      reportData.value.p2Score,
      bracketStore.provider,
    ),
  );

  const gridWinnerId = computed(() => reportPayload.value.winnerId);

  const submitGridReport = async (closeFn: () => void) => {
    const { winnerId, scoresCsv, isDq } = reportPayload.value;
    if (!winnerId) {
      notifyWarning(t('bracketWinnerUndetermined'));
      return;
    }

    isSubmittingReport.value = true;
    try {
      const ok = await bracketStore.reportMatch(winnerId, scoresCsv, matchRef.value.id, { isDq });
      if (ok) {
        if (bracketStore.activeMatchId === matchRef.value.id) {
          bracketStore.setActiveMatch(null);
        }
        closeFn();
      }
    } finally {
      isSubmittingReport.value = false;
    }
  };

  const coverMatch = () => {
    coverMatchSet(matchRef.value);
  };

  return {
    reportData,
    isSubmittingReport,
    openGridReport,
    setGridScore,
    stepGridScore,
    gridWinnerId,
    submitGridReport,
    coverMatch,
  };
}
