import { defineStore } from 'pinia';
import { computed, ref } from 'vue';
import { scoreboardReplicant } from '@/bridge/replicants';
import type { Schemas } from '@/types';
import { readStorageSnapshot, syncStateWithReplicant } from './store-sync';
import {
  CUSTOM_LEFT_PARTNER_ID,
  CUSTOM_LEFT_PLAYER_ID,
  CUSTOM_RIGHT_PARTNER_ID,
  CUSTOM_RIGHT_PLAYER_ID,
  LS_KEYS,
} from '@/shared/constants';

type Scoreboard = Schemas.Scoreboard;
type ScoreboardPartner = Schemas.ScoreboardPartner;

const STORAGE_KEY = LS_KEYS.SCOREBOARD;

export const createEmptyPartner = (): ScoreboardPartner => ({
  playerId: '',
  nameOverride: '',
  teamOverride: '',
  countryOverride: '',
});

const normalizePartner = (input: unknown): ScoreboardPartner => {
  const candidate =
    typeof input === 'object' && input !== null ? (input as Record<string, unknown>) : {};
  return {
    playerId: typeof candidate.playerId === 'string' ? candidate.playerId : '',
    nameOverride: typeof candidate.nameOverride === 'string' ? candidate.nameOverride : '',
    teamOverride: typeof candidate.teamOverride === 'string' ? candidate.teamOverride : '',
    countryOverride: typeof candidate.countryOverride === 'string' ? candidate.countryOverride : '',
  };
};

const normalizeStringArray = (input: unknown): string[] => {
  if (!Array.isArray(input)) return [];
  return input.slice(0, 3).map((item) => (typeof item === 'string' ? item : ''));
};

const defaultScoreboard: Scoreboard = {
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
  leftPartner: createEmptyPartner(),
  rightPartner: createEmptyPartner(),
  leftScore: 0,
  rightScore: 0,
  round: '',
  game: '',
  leftBracketStatus: '',
  rightBracketStatus: '',
};

const normalizeScoreboard = (input: unknown): Scoreboard => {
  const candidate =
    typeof input === 'object' && input !== null ? (input as Record<string, unknown>) : {};
  return {
    leftPlayerId: typeof candidate.leftPlayerId === 'string' ? candidate.leftPlayerId : '',
    rightPlayerId: typeof candidate.rightPlayerId === 'string' ? candidate.rightPlayerId : '',
    leftNameOverride:
      typeof candidate.leftNameOverride === 'string' ? candidate.leftNameOverride : '',
    rightNameOverride:
      typeof candidate.rightNameOverride === 'string' ? candidate.rightNameOverride : '',
    leftTeamOverride:
      typeof candidate.leftTeamOverride === 'string' ? candidate.leftTeamOverride : '',
    rightTeamOverride:
      typeof candidate.rightTeamOverride === 'string' ? candidate.rightTeamOverride : '',
    leftCountryOverride:
      typeof candidate.leftCountryOverride === 'string' ? candidate.leftCountryOverride : '',
    rightCountryOverride:
      typeof candidate.rightCountryOverride === 'string' ? candidate.rightCountryOverride : '',
    leftCharacter: typeof candidate.leftCharacter === 'string' ? candidate.leftCharacter : '',
    rightCharacter: typeof candidate.rightCharacter === 'string' ? candidate.rightCharacter : '',
    leftSecondaryCharacters: normalizeStringArray(candidate.leftSecondaryCharacters),
    rightSecondaryCharacters: normalizeStringArray(candidate.rightSecondaryCharacters),
    leftAssist: typeof candidate.leftAssist === 'string' ? candidate.leftAssist : '',
    rightAssist: typeof candidate.rightAssist === 'string' ? candidate.rightAssist : '',
    leftDuoEnabled: Boolean(candidate.leftDuoEnabled),
    rightDuoEnabled: Boolean(candidate.rightDuoEnabled),
    leftPartner: normalizePartner(candidate.leftPartner),
    rightPartner: normalizePartner(candidate.rightPartner),
    leftScore:
      typeof candidate.leftScore === 'number'
        ? Math.min(99, Math.max(0, Math.floor(candidate.leftScore)))
        : 0,
    rightScore:
      typeof candidate.rightScore === 'number'
        ? Math.min(99, Math.max(0, Math.floor(candidate.rightScore)))
        : 0,
    round: typeof candidate.round === 'string' ? candidate.round : '',
    game: typeof candidate.game === 'string' ? candidate.game : '',
    leftBracketStatus:
      typeof candidate.leftBracketStatus === 'string' ? candidate.leftBracketStatus : '',
    rightBracketStatus:
      typeof candidate.rightBracketStatus === 'string' ? candidate.rightBracketStatus : '',
  };
};

const arraysEqual = (a: readonly string[], b: readonly string[]): boolean =>
  a.length === b.length && a.every((item, index) => item === b[index]);

export const useScoreboardStore = defineStore('scoreboard', () => {
  const scoreboard = ref<Scoreboard>(normalizeScoreboard(defaultScoreboard));
  const replicant = scoreboardReplicant;
  const storageSnapshot = readStorageSnapshot(STORAGE_KEY, normalizeScoreboard);
  if (storageSnapshot) {
    scoreboard.value = storageSnapshot;
  }

  syncStateWithReplicant(scoreboard, replicant, normalizeScoreboard, STORAGE_KEY);

  const setScoreboard = (value: Partial<Scoreboard>) => {
    scoreboard.value = normalizeScoreboard(value);
  };

  const swapPlayers = () => {
    let newLeftId = scoreboard.value.rightPlayerId;
    let newRightId = scoreboard.value.leftPlayerId;

    if (newLeftId === CUSTOM_RIGHT_PLAYER_ID) newLeftId = CUSTOM_LEFT_PLAYER_ID;
    if (newRightId === CUSTOM_LEFT_PLAYER_ID) newRightId = CUSTOM_RIGHT_PLAYER_ID;

    const nextLeftPartner: ScoreboardPartner = { ...scoreboard.value.rightPartner };
    const nextRightPartner: ScoreboardPartner = { ...scoreboard.value.leftPartner };
    if (nextLeftPartner.playerId === CUSTOM_RIGHT_PARTNER_ID) {
      nextLeftPartner.playerId = CUSTOM_LEFT_PARTNER_ID;
    }
    if (nextRightPartner.playerId === CUSTOM_LEFT_PARTNER_ID) {
      nextRightPartner.playerId = CUSTOM_RIGHT_PARTNER_ID;
    }

    scoreboard.value = {
      ...scoreboard.value,
      leftPlayerId: newLeftId,
      rightPlayerId: newRightId,
      leftNameOverride: scoreboard.value.rightNameOverride,
      rightNameOverride: scoreboard.value.leftNameOverride,
      leftTeamOverride: scoreboard.value.rightTeamOverride,
      rightTeamOverride: scoreboard.value.leftTeamOverride,
      leftCountryOverride: scoreboard.value.rightCountryOverride,
      rightCountryOverride: scoreboard.value.leftCountryOverride,
      leftCharacter: scoreboard.value.rightCharacter,
      rightCharacter: scoreboard.value.leftCharacter,
      leftSecondaryCharacters: [...scoreboard.value.rightSecondaryCharacters],
      rightSecondaryCharacters: [...scoreboard.value.leftSecondaryCharacters],
      leftAssist: scoreboard.value.rightAssist,
      rightAssist: scoreboard.value.leftAssist,
      leftDuoEnabled: scoreboard.value.rightDuoEnabled,
      rightDuoEnabled: scoreboard.value.leftDuoEnabled,
      leftPartner: nextLeftPartner,
      rightPartner: nextRightPartner,
      leftScore: scoreboard.value.rightScore,
      rightScore: scoreboard.value.leftScore,
      leftBracketStatus: scoreboard.value.rightBracketStatus,
      rightBracketStatus: scoreboard.value.leftBracketStatus,
    };
  };

  const buildEmptySidePatch = (side: 'left' | 'right'): Partial<Scoreboard> =>
    side === 'left'
      ? {
          leftPlayerId: '',
          leftNameOverride: '',
          leftTeamOverride: '',
          leftCountryOverride: '',
          leftCharacter: '',
          leftSecondaryCharacters: [],
          leftAssist: '',
          leftPartner: createEmptyPartner(),
          leftScore: 0,
          leftBracketStatus: '',
        }
      : {
          rightPlayerId: '',
          rightNameOverride: '',
          rightTeamOverride: '',
          rightCountryOverride: '',
          rightCharacter: '',
          rightSecondaryCharacters: [],
          rightAssist: '',
          rightPartner: createEmptyPartner(),
          rightScore: 0,
          rightBracketStatus: '',
        };

  const clearAll = () => {
    scoreboard.value = {
      ...scoreboard.value,
      ...buildEmptySidePatch('left'),
      ...buildEmptySidePatch('right'),
    };
  };

  const clearSide = (side: 'left' | 'right') => {
    scoreboard.value = {
      ...scoreboard.value,
      ...buildEmptySidePatch(side),
    };
  };

  const updateRound = (round: string) => {
    scoreboard.value = { ...scoreboard.value, round };
  };

  const adjustScore = (side: 'left' | 'right', delta: number) => {
    const key = side === 'left' ? 'leftScore' : 'rightScore';
    const next = Math.min(99, Math.max(0, scoreboard.value[key] + delta));
    scoreboard.value = { ...scoreboard.value, [key]: next };
  };

  const incrementLeftScore = () => adjustScore('left', 1);
  const decrementLeftScore = () => adjustScore('left', -1);
  const incrementRightScore = () => adjustScore('right', 1);
  const decrementRightScore = () => adjustScore('right', -1);

  const updateGame = (game: string) => {
    scoreboard.value = { ...scoreboard.value, game };
  };

  const updateCharacter = (side: 'left' | 'right', character: string) => {
    if (side === 'left') {
      scoreboard.value = { ...scoreboard.value, leftCharacter: character };
    } else {
      scoreboard.value = { ...scoreboard.value, rightCharacter: character };
    }
  };

  const updateCharacterAt = (side: 'left' | 'right', index: number, character: string) => {
    if (index <= 0) {
      updateCharacter(side, character);
      return;
    }

    const secIndex = index - 1;
    if (secIndex >= 3) return;

    const key = side === 'left' ? 'leftSecondaryCharacters' : 'rightSecondaryCharacters';
    const next = [...scoreboard.value[key]];
    while (next.length <= secIndex) {
      next.push('');
    }
    if (next[secIndex] === character) return;
    next[secIndex] = character;
    scoreboard.value = { ...scoreboard.value, [key]: next };
  };

  const updateCharacters = (leftCharacter: string, rightCharacter: string) => {
    if (
      scoreboard.value.leftCharacter === leftCharacter &&
      scoreboard.value.rightCharacter === rightCharacter
    ) {
      return;
    }
    scoreboard.value = { ...scoreboard.value, leftCharacter, rightCharacter };
  };

  const updateSecondaryCharacters = (
    leftSecondaryCharacters: string[],
    rightSecondaryCharacters: string[],
  ) => {
    const nextLeft = normalizeStringArray(leftSecondaryCharacters);
    const nextRight = normalizeStringArray(rightSecondaryCharacters);
    if (
      arraysEqual(scoreboard.value.leftSecondaryCharacters, nextLeft) &&
      arraysEqual(scoreboard.value.rightSecondaryCharacters, nextRight)
    ) {
      return;
    }
    scoreboard.value = {
      ...scoreboard.value,
      leftSecondaryCharacters: nextLeft,
      rightSecondaryCharacters: nextRight,
    };
  };

  const updateAssist = (side: 'left' | 'right', assist: string) => {
    if (side === 'left') {
      if (scoreboard.value.leftAssist === assist) return;
      scoreboard.value = { ...scoreboard.value, leftAssist: assist };
    } else {
      if (scoreboard.value.rightAssist === assist) return;
      scoreboard.value = { ...scoreboard.value, rightAssist: assist };
    }
  };

  const updateAssists = (leftAssist: string, rightAssist: string) => {
    if (
      scoreboard.value.leftAssist === leftAssist &&
      scoreboard.value.rightAssist === rightAssist
    ) {
      return;
    }
    scoreboard.value = { ...scoreboard.value, leftAssist, rightAssist };
  };

  const setSideDuoEnabled = (side: 'left' | 'right', enabled: boolean) => {
    const key = side === 'left' ? 'leftDuoEnabled' : 'rightDuoEnabled';
    if (scoreboard.value[key] === enabled) return;
    scoreboard.value = { ...scoreboard.value, [key]: enabled };
  };

  const applyGameCharacterState = (patch: {
    leftCharacter: string;
    rightCharacter: string;
    leftSecondaryCharacters: string[];
    rightSecondaryCharacters: string[];
    leftAssist: string;
    rightAssist: string;
    leftDuoEnabled: boolean;
    rightDuoEnabled: boolean;
  }) => {
    const nextLeftSecondary = normalizeStringArray(patch.leftSecondaryCharacters);
    const nextRightSecondary = normalizeStringArray(patch.rightSecondaryCharacters);
    const cur = scoreboard.value;
    if (
      cur.leftCharacter === patch.leftCharacter &&
      cur.rightCharacter === patch.rightCharacter &&
      arraysEqual(cur.leftSecondaryCharacters, nextLeftSecondary) &&
      arraysEqual(cur.rightSecondaryCharacters, nextRightSecondary) &&
      cur.leftAssist === patch.leftAssist &&
      cur.rightAssist === patch.rightAssist &&
      cur.leftDuoEnabled === patch.leftDuoEnabled &&
      cur.rightDuoEnabled === patch.rightDuoEnabled
    ) {
      return;
    }
    scoreboard.value = {
      ...cur,
      leftCharacter: patch.leftCharacter,
      rightCharacter: patch.rightCharacter,
      leftSecondaryCharacters: nextLeftSecondary,
      rightSecondaryCharacters: nextRightSecondary,
      leftAssist: patch.leftAssist,
      rightAssist: patch.rightAssist,
      leftDuoEnabled: patch.leftDuoEnabled,
      rightDuoEnabled: patch.rightDuoEnabled,
    };
  };

  const updatePlayerField = <
    K extends 'PlayerId' | 'NameOverride' | 'TeamOverride' | 'CountryOverride',
  >(
    side: 'left' | 'right',
    field: K,
    value: string,
  ) => {
    const key = (side === 'left' ? `left${field}` : `right${field}`) as keyof Scoreboard;
    scoreboard.value = { ...scoreboard.value, [key]: value };
  };

  const updatePartnerField = <K extends keyof ScoreboardPartner>(
    side: 'left' | 'right',
    field: K,
    value: string,
  ) => {
    const key = side === 'left' ? 'leftPartner' : 'rightPartner';
    const current = scoreboard.value[key];
    if (current[field] === value) return;
    scoreboard.value = {
      ...scoreboard.value,
      [key]: { ...current, [field]: value },
    };
  };

  const swapSideSlots = (side: 'left' | 'right') => {
    const isLeft = side === 'left';
    const primaryChar = isLeft ? scoreboard.value.leftCharacter : scoreboard.value.rightCharacter;
    const secondaryChars = [
      ...(isLeft
        ? scoreboard.value.leftSecondaryCharacters
        : scoreboard.value.rightSecondaryCharacters),
    ];

    const duoEnabled = isLeft ? scoreboard.value.leftDuoEnabled : scoreboard.value.rightDuoEnabled;
    if (!duoEnabled) {
      // For 3v3/4v4 tag teams, rotate the active lineup so any slot can be cycled to point.
      if (secondaryChars.length >= 2) {
        const rotated = [...secondaryChars, primaryChar];
        const nextPrimary = rotated[0] ?? '';
        const nextSecondary = rotated.slice(1);
        scoreboard.value = isLeft
          ? {
              ...scoreboard.value,
              leftCharacter: nextPrimary,
              leftSecondaryCharacters: nextSecondary,
            }
          : {
              ...scoreboard.value,
              rightCharacter: nextPrimary,
              rightSecondaryCharacters: nextSecondary,
            };
        return;
      }

      const secondChar = secondaryChars[0] ?? '';
      secondaryChars[0] = primaryChar;
      scoreboard.value = isLeft
        ? {
            ...scoreboard.value,
            leftCharacter: secondChar,
            leftSecondaryCharacters: secondaryChars,
          }
        : {
            ...scoreboard.value,
            rightCharacter: secondChar,
            rightSecondaryCharacters: secondaryChars,
          };
      return;
    }

    const secondChar = secondaryChars[0] ?? '';
    secondaryChars[0] = primaryChar;

    const customPrimary = isLeft ? CUSTOM_LEFT_PLAYER_ID : CUSTOM_RIGHT_PLAYER_ID;
    const customPartner = isLeft ? CUSTOM_LEFT_PARTNER_ID : CUSTOM_RIGHT_PARTNER_ID;
    const curPrimaryId = isLeft ? scoreboard.value.leftPlayerId : scoreboard.value.rightPlayerId;
    const curPartner = isLeft ? scoreboard.value.leftPartner : scoreboard.value.rightPartner;

    const nextPrimaryId =
      curPartner.playerId === customPartner ? customPrimary : curPartner.playerId;
    const nextPartnerId = curPrimaryId === customPrimary ? customPartner : curPrimaryId;

    const nextPartner: ScoreboardPartner = {
      playerId: nextPartnerId,
      nameOverride: isLeft ? scoreboard.value.leftNameOverride : scoreboard.value.rightNameOverride,
      teamOverride: isLeft ? scoreboard.value.leftTeamOverride : scoreboard.value.rightTeamOverride,
      countryOverride: isLeft
        ? scoreboard.value.leftCountryOverride
        : scoreboard.value.rightCountryOverride,
    };

    scoreboard.value = isLeft
      ? {
          ...scoreboard.value,
          leftPlayerId: nextPrimaryId,
          leftNameOverride: curPartner.nameOverride,
          leftTeamOverride: curPartner.teamOverride,
          leftCountryOverride: curPartner.countryOverride,
          leftPartner: nextPartner,
          leftCharacter: secondChar,
          leftSecondaryCharacters: secondaryChars,
        }
      : {
          ...scoreboard.value,
          rightPlayerId: nextPrimaryId,
          rightNameOverride: curPartner.nameOverride,
          rightTeamOverride: curPartner.teamOverride,
          rightCountryOverride: curPartner.countryOverride,
          rightPartner: nextPartner,
          rightCharacter: secondChar,
          rightSecondaryCharacters: secondaryChars,
        };
  };

  const setGrandFinalsAdvantage = (side: 'left' | 'right') => {
    const isAlreadyWinners =
      side === 'left'
        ? scoreboard.value.leftBracketStatus === 'W'
        : scoreboard.value.rightBracketStatus === 'W';
    if (isAlreadyWinners) {
      clearBracketStatus();
      return;
    }
    scoreboard.value = {
      ...scoreboard.value,
      leftBracketStatus: side === 'left' ? 'W' : 'L',
      rightBracketStatus: side === 'right' ? 'W' : 'L',
    };
  };

  const clearBracketStatus = () => {
    scoreboard.value = {
      ...scoreboard.value,
      leftBracketStatus: '',
      rightBracketStatus: '',
    };
  };

  const resetScores = () => {
    scoreboard.value = {
      ...scoreboard.value,
      leftScore: 0,
      rightScore: 0,
    };
  };

  const prepareGrandFinalReset = () => {
    scoreboard.value = {
      ...scoreboard.value,
      leftScore: 0,
      rightScore: 0,
      round: 'Grand Final Reset',
      leftBracketStatus: 'L',
      rightBracketStatus: 'L',
    };
  };

  const createScoreComputed = (key: 'leftScore' | 'rightScore') =>
    computed({
      get: () => scoreboard.value[key],
      set: (value: number) => {
        scoreboard.value = {
          ...scoreboard.value,
          [key]: Math.min(99, Math.max(0, Math.floor(value))),
        };
      },
    });

  const leftScore = createScoreComputed('leftScore');
  const rightScore = createScoreComputed('rightScore');

  return {
    scoreboard,
    leftScore,
    rightScore,
    setScoreboard,
    swapPlayers,
    clearAll,
    clearSide,
    updateRound,
    incrementLeftScore,
    decrementLeftScore,
    incrementRightScore,
    decrementRightScore,
    updateGame,
    updateCharacter,
    updateCharacterAt,
    updateCharacters,
    updateSecondaryCharacters,
    updateAssist,
    updateAssists,
    setSideDuoEnabled,
    applyGameCharacterState,
    updatePlayerField,
    updatePartnerField,
    swapSideSlots,
    setGrandFinalsAdvantage,
    clearBracketStatus,
    resetScores,
    prepareGrandFinalReset,
  };
});
