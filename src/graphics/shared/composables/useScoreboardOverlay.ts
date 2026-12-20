import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue';
import { useReplicant } from '@/bridge/client';
import { getSampleScoreboardOverride, type SamplePreviewFormat } from '@/shared/graphics';
import type { Schemas } from '@/types';
import { isSamplePreviewMode } from '../fit-text';
import { useFlagUrl } from './useFlagUrl';

export type ScoreChangeDirection = 'up' | 'down' | '';

export interface ScoreboardOverlayOptions {
  defaultLeftName?: string;
  defaultRightName?: string;
  defaultRound?: string;
  scoreAnimationMs?: number;
}

export interface OverlaySidePlayer {
  name: string;
  team: string;
  country: string;
  flagUrl: string;
  character: string;
}

const EMPTY_PARTNER: Schemas.ScoreboardPartner = {
  playerId: '',
  nameOverride: '',
  teamOverride: '',
  countryOverride: '',
};

const hasSharedTeam = (primaryTeam: string, partnerTeam: string): boolean => {
  const a = primaryTeam.trim().toLowerCase();
  const b = partnerTeam.trim().toLowerCase();
  return Boolean(a && b && a === b);
};

const resolvePartnerName = (
  duoEnabled: boolean,
  partner: Schemas.ScoreboardPartner,
  players: Schemas.Players,
): string => {
  if (!duoEnabled) return '';
  if (partner.nameOverride) return partner.nameOverride;
  return players[partner.playerId]?.gamertag || '';
};

const buildSidePlayers = (
  primary: OverlaySidePlayer,
  partner: OverlaySidePlayer | null,
): OverlaySidePlayer[] => (partner ? [primary, partner] : [primary]);

const DEFAULT_SCOREBOARD: Schemas.Scoreboard = {
  leftPlayerId: '',
  rightPlayerId: '',
  leftNameOverride: '',
  rightNameOverride: '',
  leftTeamOverride: '',
  rightTeamOverride: '',
  leftCountryOverride: '',
  rightCountryOverride: '',
  leftCharacter: '',
  rightCharacter: '',
  leftSecondaryCharacters: [],
  rightSecondaryCharacters: [],
  leftAssist: '',
  rightAssist: '',
  leftDuoEnabled: false,
  rightDuoEnabled: false,
  leftPartner: { ...EMPTY_PARTNER },
  rightPartner: { ...EMPTY_PARTNER },
  leftScore: 0,
  rightScore: 0,
  round: '',
  game: '',
  leftBracketStatus: '',
  rightBracketStatus: '',
};

export function useScoreboardOverlay(options: ScoreboardOverlayOptions = {}) {
  const defaultLeftName = options.defaultLeftName ?? 'Player 1';
  const defaultRightName = options.defaultRightName ?? 'Player 2';
  const defaultRound = options.defaultRound ?? 'Round';
  const scoreAnimationMs = options.scoreAnimationMs ?? 420;

  const samplePreview = isSamplePreviewMode();
  const playersReplicant = useReplicant<Schemas.Players>('players', { readOnly: true });
  const scoreboardReplicant = useReplicant<Schemas.Scoreboard>('scoreboard', { readOnly: true });
  const sampleMode: SamplePreviewFormat = (() => {
    if (!samplePreview || typeof window === 'undefined') return '1v1';
    const raw = new URLSearchParams(window.location.search).get('sampleMode');
    if (raw === '2v2' || raw === '1v2') return raw;
    return '1v1';
  })();
  const sampleOverride = samplePreview ? getSampleScoreboardOverride(sampleMode) : null;

  const players = computed<Schemas.Players>(() => playersReplicant?.data ?? {});
  const scoreboard = computed<Schemas.Scoreboard>(() => {
    const raw = scoreboardReplicant?.data;
    const base: Schemas.Scoreboard = raw
      ? {
          ...DEFAULT_SCOREBOARD,
          ...raw,
          leftSecondaryCharacters: Array.isArray(raw.leftSecondaryCharacters)
            ? raw.leftSecondaryCharacters
            : [],
          rightSecondaryCharacters: Array.isArray(raw.rightSecondaryCharacters)
            ? raw.rightSecondaryCharacters
            : [],
          leftPartner: { ...EMPTY_PARTNER, ...(raw.leftPartner ?? {}) },
          rightPartner: { ...EMPTY_PARTNER, ...(raw.rightPartner ?? {}) },
        }
      : DEFAULT_SCOREBOARD;
    return sampleOverride ? { ...base, ...sampleOverride } : base;
  });

  const leftName = computed(() => {
    if (scoreboard.value.leftNameOverride) {
      return scoreboard.value.leftNameOverride;
    }
    const player = players.value[scoreboard.value.leftPlayerId];
    return player?.gamertag || defaultLeftName;
  });

  const rightName = computed(() => {
    if (scoreboard.value.rightNameOverride) {
      return scoreboard.value.rightNameOverride;
    }
    const player = players.value[scoreboard.value.rightPlayerId];
    return player?.gamertag || defaultRightName;
  });

  const leftTeam = computed(() => scoreboard.value.leftTeamOverride || '');
  const rightTeam = computed(() => scoreboard.value.rightTeamOverride || '');
  const leftCountry = computed(() => scoreboard.value.leftCountryOverride || '');
  const rightCountry = computed(() => scoreboard.value.rightCountryOverride || '');

  const leftFlagUrl = useFlagUrl(() => scoreboard.value.leftCountryOverride);
  const rightFlagUrl = useFlagUrl(() => scoreboard.value.rightCountryOverride);

  const leftDuoEnabled = computed(() => Boolean(scoreboard.value.leftDuoEnabled));
  const rightDuoEnabled = computed(() => Boolean(scoreboard.value.rightDuoEnabled));

  const leftPartnerName = computed(() =>
    resolvePartnerName(leftDuoEnabled.value, scoreboard.value.leftPartner, players.value),
  );
  const rightPartnerName = computed(() =>
    resolvePartnerName(rightDuoEnabled.value, scoreboard.value.rightPartner, players.value),
  );

  const leftPartnerTeam = computed(() =>
    leftPartnerName.value ? scoreboard.value.leftPartner.teamOverride || '' : '',
  );
  const rightPartnerTeam = computed(() =>
    rightPartnerName.value ? scoreboard.value.rightPartner.teamOverride || '' : '',
  );
  const leftPartnerCountry = computed(() =>
    leftPartnerName.value ? scoreboard.value.leftPartner.countryOverride || '' : '',
  );
  const rightPartnerCountry = computed(() =>
    rightPartnerName.value ? scoreboard.value.rightPartner.countryOverride || '' : '',
  );

  const leftPartnerFlagUrl = useFlagUrl(() => leftPartnerCountry.value);
  const rightPartnerFlagUrl = useFlagUrl(() => rightPartnerCountry.value);

  const leftHasSharedTeam = computed(() => hasSharedTeam(leftTeam.value, leftPartnerTeam.value));
  const rightHasSharedTeam = computed(() => hasSharedTeam(rightTeam.value, rightPartnerTeam.value));

  const leftScore = computed(() => scoreboard.value.leftScore);
  const rightScore = computed(() => scoreboard.value.rightScore);
  const leftBracketStatus = computed(() => scoreboard.value.leftBracketStatus || '');
  const rightBracketStatus = computed(() => scoreboard.value.rightBracketStatus || '');
  const leftCharacter = computed(() => scoreboard.value.leftCharacter || '');
  const rightCharacter = computed(() => scoreboard.value.rightCharacter || '');
  const leftCharacters = computed(() =>
    [scoreboard.value.leftCharacter, ...scoreboard.value.leftSecondaryCharacters].filter(Boolean),
  );
  const rightCharacters = computed(() =>
    [scoreboard.value.rightCharacter, ...scoreboard.value.rightSecondaryCharacters].filter(Boolean),
  );
  const leftAssist = computed(() => scoreboard.value.leftAssist || '');
  const rightAssist = computed(() => scoreboard.value.rightAssist || '');
  const roundText = computed(() => scoreboard.value.round || defaultRound);
  const game = computed(() => scoreboard.value.game || '');

  const leftPlayers = computed<OverlaySidePlayer[]>(() =>
    buildSidePlayers(
      {
        name: leftName.value,
        team: leftTeam.value,
        country: leftCountry.value,
        flagUrl: leftFlagUrl.value,
        character: leftCharacter.value,
      },
      leftPartnerName.value
        ? {
            name: leftPartnerName.value,
            team: leftPartnerTeam.value,
            country: leftPartnerCountry.value,
            flagUrl: leftPartnerFlagUrl.value,
            character: scoreboard.value.leftSecondaryCharacters[0] || '',
          }
        : null,
    ),
  );

  const rightPlayers = computed<OverlaySidePlayer[]>(() =>
    buildSidePlayers(
      {
        name: rightName.value,
        team: rightTeam.value,
        country: rightCountry.value,
        flagUrl: rightFlagUrl.value,
        character: rightCharacter.value,
      },
      rightPartnerName.value
        ? {
            name: rightPartnerName.value,
            team: rightPartnerTeam.value,
            country: rightPartnerCountry.value,
            flagUrl: rightPartnerFlagUrl.value,
            character: scoreboard.value.rightSecondaryCharacters[0] || '',
          }
        : null,
    ),
  );

  const leftScoreChange = ref<ScoreChangeDirection>('');
  const rightScoreChange = ref<ScoreChangeDirection>('');
  let leftScoreTimer: ReturnType<typeof setTimeout> | undefined;
  let rightScoreTimer: ReturnType<typeof setTimeout> | undefined;

  const triggerScorePulse = (side: 'left' | 'right', direction: 'up' | 'down') => {
    if (side === 'left') {
      leftScoreChange.value = '';
      if (leftScoreTimer) clearTimeout(leftScoreTimer);
      void nextTick(() => {
        leftScoreChange.value = direction;
        leftScoreTimer = setTimeout(() => {
          leftScoreChange.value = '';
        }, scoreAnimationMs);
      });
      return;
    }

    rightScoreChange.value = '';
    if (rightScoreTimer) clearTimeout(rightScoreTimer);
    void nextTick(() => {
      rightScoreChange.value = direction;
      rightScoreTimer = setTimeout(() => {
        rightScoreChange.value = '';
      }, scoreAnimationMs);
    });
  };

  watch(leftScore, (nextScore, previousScore) => {
    if (previousScore === undefined || nextScore === previousScore) return;
    triggerScorePulse('left', nextScore > previousScore ? 'up' : 'down');
  });

  watch(rightScore, (nextScore, previousScore) => {
    if (previousScore === undefined || nextScore === previousScore) return;
    triggerScorePulse('right', nextScore > previousScore ? 'up' : 'down');
  });

  onBeforeUnmount(() => {
    if (leftScoreTimer) clearTimeout(leftScoreTimer);
    if (rightScoreTimer) clearTimeout(rightScoreTimer);
  });

  return {
    samplePreview,
    players,
    scoreboard,
    leftName,
    rightName,
    leftTeam,
    rightTeam,
    leftCountry,
    rightCountry,
    leftFlagUrl,
    rightFlagUrl,
    leftDuoEnabled,
    rightDuoEnabled,
    leftPartnerName,
    rightPartnerName,
    leftPartnerTeam,
    rightPartnerTeam,
    leftPartnerCountry,
    rightPartnerCountry,
    leftPartnerFlagUrl,
    rightPartnerFlagUrl,
    leftHasSharedTeam,
    rightHasSharedTeam,
    leftPlayers,
    rightPlayers,
    leftScore,
    rightScore,
    leftBracketStatus,
    rightBracketStatus,
    leftCharacter,
    rightCharacter,
    leftCharacters,
    rightCharacters,
    leftAssist,
    rightAssist,
    leftScoreChange,
    rightScoreChange,
    roundText,
    game,
  };
}
