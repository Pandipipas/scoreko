import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue';
import { useReplicant } from '@/bridge/client';
import { SAMPLE_SCOREBOARD_OVERRIDE } from '@/shared/graphics';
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
  leftPartner: {
    playerId: '',
    nameOverride: '',
    teamOverride: '',
    countryOverride: '',
  },
  rightPartner: {
    playerId: '',
    nameOverride: '',
    teamOverride: '',
    countryOverride: '',
  },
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

  const players = computed<Schemas.Players>(() => playersReplicant?.data ?? {});
  const scoreboard = computed<Schemas.Scoreboard>(() => {
    const base = scoreboardReplicant?.data ?? DEFAULT_SCOREBOARD;
    return samplePreview ? { ...base, ...SAMPLE_SCOREBOARD_OVERRIDE } : base;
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

  const leftScore = computed(() => scoreboard.value.leftScore);
  const rightScore = computed(() => scoreboard.value.rightScore);
  const leftBracketStatus = computed(() => scoreboard.value.leftBracketStatus || '');
  const rightBracketStatus = computed(() => scoreboard.value.rightBracketStatus || '');
  const leftCharacter = computed(() => scoreboard.value.leftCharacter || '');
  const rightCharacter = computed(() => scoreboard.value.rightCharacter || '');
  const roundText = computed(() => scoreboard.value.round || defaultRound);
  const game = computed(() => scoreboard.value.game || '');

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
    leftScore,
    rightScore,
    leftBracketStatus,
    rightBracketStatus,
    leftCharacter,
    rightCharacter,
    leftScoreChange,
    rightScoreChange,
    roundText,
    game,
  };
}
