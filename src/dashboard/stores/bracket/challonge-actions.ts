import type { Ref } from 'vue';
import { appBridge } from '@/bridge/client';
import type {
  BulkParticipantInput,
  ChallongeTournamentDetails,
  CreateTournamentParams,
  ImportedPlayer,
  RecentTournament,
  TournamentStateAction,
  UpdateTournamentParams,
} from '@/types';
import { t } from '../../i18n';
import type { AttachedBracket, RunActionOptions } from './storage';

export interface ChallongeEditForm {
  name: string;
  tournamentType: 'double elimination' | 'single elimination' | 'round robin' | 'swiss';
  gameName: string;
  description: string;
  openSignup: boolean;
  checkInDuration: number | null;
  holdThirdPlaceMatch: boolean;
  grandFinalsModifier: '' | 'single match' | 'skip';
}

export function buildChallongeEditForm(d: ChallongeTournamentDetails): ChallongeEditForm {
  const normalizedType = (d.tournamentType || 'double elimination').toLowerCase();
  const validType =
    normalizedType === 'single elimination' ||
    normalizedType === 'round robin' ||
    normalizedType === 'swiss'
      ? normalizedType
      : 'double elimination';

  const gfm =
    d.grandFinalsModifier === 'single match' || d.grandFinalsModifier === 'skip'
      ? d.grandFinalsModifier
      : '';

  return {
    name: d.name || '',
    tournamentType: validType,
    gameName: d.gameName || '',
    description: d.description || '',
    openSignup: Boolean(d.openSignup),
    checkInDuration: d.checkInDuration ?? null,
    holdThirdPlaceMatch: Boolean(d.holdThirdPlaceMatch),
    grandFinalsModifier: gfm,
  };
}

const normalizeCheckIn = (val: number | string | null | undefined): number | null => {
  if (val === null || val === undefined || val === '') return null;
  const num = Number(val);
  return Number.isFinite(num) ? num : null;
};

export function areChallongeEditFormsEqual(a: ChallongeEditForm, b: ChallongeEditForm): boolean {
  return (
    a.name === b.name &&
    a.tournamentType === b.tournamentType &&
    a.gameName === b.gameName &&
    a.description === b.description &&
    a.openSignup === b.openSignup &&
    normalizeCheckIn(a.checkInDuration) === normalizeCheckIn(b.checkInDuration) &&
    a.holdThirdPlaceMatch === b.holdThirdPlaceMatch &&
    a.grandFinalsModifier === b.grandFinalsModifier
  );
}

export interface ChallongeActionsContext {
  provider: Ref<'startgg' | 'challonge' | null>;
  challongeTournamentSlug: Ref<string>;
  challongeDetails: Ref<ChallongeTournamentDetails | null>;
  challongeParticipants: Ref<ImportedPlayer[]>;
  attached: Ref<AttachedBracket>;
  loading: Ref<boolean>;
  loadingDetails: Ref<boolean>;
  loadingParticipants: Ref<boolean>;
  runBracketAction: <T>(task: () => Promise<T>, options: RunActionOptions) => Promise<T | null>;
  notifySuccess: (msg: string) => void;
  fetchChallongeMatches: (slug: string, options?: { silent?: boolean }) => Promise<void>;
  debouncedFetchChallongeMatches: (slug: string) => void;
  fetchChallongeTournamentDetails: (
    slug?: string,
    options?: { silent?: boolean },
  ) => Promise<ChallongeTournamentDetails | null>;
  syncCurrentPresetMetadata: (tournamentName?: string) => void;
  removeSavedTournament: (key: string) => void;
  detachTournament: () => void;
  getContextGen: () => number;
  nextParticipantsSeq: () => number;
  getParticipantsSeq: () => number;
}

export function createChallongeBracketActions(ctx: ChallongeActionsContext) {
  const createChallongeTournament = (
    params: CreateTournamentParams,
  ): Promise<RecentTournament | null> =>
    ctx.runBracketAction(
      async () => {
        const created: RecentTournament = await appBridge.sendMessage(
          'challonge:createTournament',
          params,
        );
        ctx.notifySuccess(t('challongeCreateSuccess'));
        return created;
      },
      {
        loadingRef: ctx.loading,
        setGlobalError: true,
        errorFallback: t('challongeCreateFailed'),
      },
    );

  const changeChallongeTournamentState = async (
    slug: string,
    action: TournamentStateAction,
  ): Promise<boolean> => {
    const ok = await ctx.runBracketAction(
      async () => {
        await appBridge.sendMessage('challonge:changeTournamentState', { slug, action });
        await Promise.all([
          ctx.fetchChallongeMatches(slug),
          ctx.fetchChallongeTournamentDetails(slug, { silent: true }),
        ]);
        ctx.notifySuccess(t('challongeStateChangeSuccess'));
        return true;
      },
      {
        loadingRef: ctx.loading,
        setGlobalError: true,
        errorFallback: t('challongeStateChangeFailed'),
      },
    );
    return ok === true;
  };

  const updateChallongeTournament = (slug: string, params: UpdateTournamentParams) => {
    const gen = ctx.getContextGen();
    return ctx.runBracketAction(
      async () => {
        const updated: ChallongeTournamentDetails = await appBridge.sendMessage(
          'challonge:updateTournament',
          {
            slug,
            ...params,
          },
        );
        if (gen !== ctx.getContextGen()) return updated;
        ctx.challongeDetails.value = updated;
        if (updated.name) {
          ctx.syncCurrentPresetMetadata(updated.name);
        }
        ctx.notifySuccess(t('challongeUpdateSuccess'));
        return updated;
      },
      {
        loadingRef: ctx.loadingDetails,
        setGlobalError: true,
        errorFallback: t('challongeUpdateFailed'),
      },
    );
  };

  const deleteChallongeTournament = async (slug: string): Promise<boolean> => {
    const ok = await ctx.runBracketAction(
      async () => {
        await appBridge.sendMessage('challonge:deleteTournament', { slug });
        ctx.removeSavedTournament(`challonge:${slug}`);
        if (
          ctx.attached.value.provider === 'challonge' &&
          ctx.attached.value.tournamentSlug === slug
        ) {
          ctx.detachTournament();
        }
        ctx.notifySuccess(t('challongeDeleteTournamentSuccess'));
        return true;
      },
      {
        loadingRef: ctx.loading,
        setGlobalError: true,
        errorFallback: t('challongeDeleteTournamentFailed'),
      },
    );
    return ok === true;
  };

  const runChallongeParticipantsAction = (
    method: string,
    payload: Record<string, unknown>,
    errorFallback: string,
    options?: { successMsg?: string; afterSuccess?: () => void },
  ): Promise<ImportedPlayer[] | null> => {
    const gen = ctx.getContextGen();
    const seq = ctx.nextParticipantsSeq();
    return ctx.runBracketAction(
      async () => {
        const players: ImportedPlayer[] = await appBridge.sendMessage(method, payload);
        if (gen !== ctx.getContextGen() || seq !== ctx.getParticipantsSeq()) {
          return ctx.challongeParticipants.value;
        }
        ctx.challongeParticipants.value = Array.isArray(players) ? players : [];
        if (options?.successMsg) ctx.notifySuccess(options.successMsg);
        options?.afterSuccess?.();
        return ctx.challongeParticipants.value;
      },
      { loadingRef: ctx.loadingParticipants, setGlobalError: true, errorFallback },
    );
  };

  const fetchChallongeParticipants = (slug: string) =>
    runChallongeParticipantsAction(
      'challonge:fetchTournamentPlayers',
      { slug },
      t('challongeFetchParticipantsFailed'),
    );

  const createChallongeParticipant = (
    slug: string,
    data: { name: string; seed?: number; misc?: string },
  ) =>
    runChallongeParticipantsAction(
      'challonge:createParticipant',
      { slug, ...data },
      t('challongeAddParticipantFailed'),
      { successMsg: t('challongeAddParticipantSuccess') },
    );

  const bulkCreateChallongeParticipants = (slug: string, participants: BulkParticipantInput[]) =>
    runChallongeParticipantsAction(
      'challonge:bulkCreateParticipants',
      { slug, participants },
      t('challongeBulkAddFailed'),
      { successMsg: t('challongeBulkAddSuccess') },
    );

  const updateChallongeParticipant = (
    slug: string,
    participantId: string,
    data: { name?: string; seed?: number; misc?: string },
  ) =>
    runChallongeParticipantsAction(
      'challonge:updateParticipant',
      { slug, participantId, ...data },
      t('challongeUpdateParticipantFailed'),
      {
        successMsg: t('challongeUpdateParticipantSuccess'),
        afterSuccess: () => ctx.debouncedFetchChallongeMatches(slug),
      },
    );

  const checkInChallongeParticipant = (slug: string, participantId: string, undo = false) =>
    runChallongeParticipantsAction(
      undo ? 'challonge:undoCheckInParticipant' : 'challonge:checkInParticipant',
      { slug, participantId },
      t('challongeCheckInFailed'),
      { successMsg: undo ? t('challongeUndoCheckInSuccess') : t('challongeCheckInSuccess') },
    );

  const clearChallongeParticipants = (slug: string) =>
    runChallongeParticipantsAction(
      'challonge:clearParticipants',
      { slug },
      t('challongeClearParticipantsFailed'),
      {
        successMsg: t('challongeClearParticipantsSuccess'),
        afterSuccess: () => void ctx.fetchChallongeTournamentDetails(slug, { silent: true }),
      },
    );

  const randomizeChallongeSeeds = (slug: string) =>
    runChallongeParticipantsAction(
      'challonge:randomizeParticipants',
      { slug },
      t('challongeRandomizeFailed'),
      { successMsg: t('challongeRandomizeSuccess') },
    );

  const deleteChallongeParticipant = (slug: string, participantId: string) =>
    runChallongeParticipantsAction(
      'challonge:deleteParticipant',
      { slug, participantId },
      t('challongeDeleteParticipantFailed'),
      { successMsg: t('challongeDeleteParticipantSuccess') },
    );

  return {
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
  };
}
