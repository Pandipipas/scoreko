import { computed, ref, watch, type InjectionKey, type Ref } from 'vue';
import {
  getAssistLabelByGame,
  getAssistsByGame,
  getCharactersByGame,
  getDefaultCharactersByGame,
  getGameFormatByGame,
} from '@/shared/characters';
import { installedPacksRevision } from '@/bridge/characters';
import type { GameSelectOption, PackAssistLabel } from '@/types/packs';
import { useScoreboardStore } from '../stores/scoreboard';
import { usePacksStore } from '../stores/packs';
import { useSelectFilter } from './useSelectFilter';

export type CharacterOption = ReturnType<typeof getCharactersByGame>[number];
export type CharacterGameContext = ReturnType<typeof useCharacterGame>;
export const CHARACTER_GAME_KEY: InjectionKey<CharacterGameContext> = Symbol('characterGame');

const MAX_CHARACTER_SLOTS = 4;

interface SavedGameSelections {
  leftCharacter: string;
  rightCharacter: string;
  leftSecondaryCharacters: string[];
  rightSecondaryCharacters: string[];
  leftAssist: string;
  rightAssist: string;
  leftDuoEnabled: boolean;
  rightDuoEnabled: boolean;
}

export function useCharacterGame() {
  const scoreboardStore = useScoreboardStore();
  const packRegistry = usePacksStore();

  const gameInput = ref('');
  const fightingGameOptions = ref<GameSelectOption[]>([]);

  watch(
    () => packRegistry.allGameOptions,
    (options) => {
      fightingGameOptions.value = options.filter((o) => o.available);
    },
    { immediate: true },
  );

  const characterOptions = computed(() => {
    void installedPacksRevision.value;
    return getCharactersByGame(scoreboardStore.scoreboard.game);
  });
  const characterOptionsMap = computed(
    () => new Map(characterOptions.value.map((option) => [option.value, option])),
  );

  const assistOptions = computed(() => {
    void installedPacksRevision.value;
    return getAssistsByGame(scoreboardStore.scoreboard.game);
  });
  const assistOptionsMap = computed(
    () => new Map(assistOptions.value.map((option) => [option.value, option])),
  );
  const hasAssists = computed(() => assistOptions.value.length > 0);

  const assistLabel = computed<PackAssistLabel>(() => {
    void installedPacksRevision.value;
    return packRegistry.resolveLocalizedAssistLabel(
      getAssistLabelByGame(scoreboardStore.scoreboard.game),
    );
  });

  const gameFormat = computed(() => {
    void installedPacksRevision.value;
    return getGameFormatByGame(scoreboardStore.scoreboard.game);
  });
  const charactersPerSide = computed(() => gameFormat.value.charactersPerSide);
  const maxPlayersPerSide = computed(() => gameFormat.value.maxPlayersPerSide);
  const supportsDuo = computed(() => maxPlayersPerSide.value >= 2);

  const leftSlotOptions = Array.from({ length: MAX_CHARACTER_SLOTS }, () =>
    ref<CharacterOption[]>([]),
  );
  const rightSlotOptions = Array.from({ length: MAX_CHARACTER_SLOTS }, () =>
    ref<CharacterOption[]>([]),
  );
  const leftSlotInputs = Array.from({ length: MAX_CHARACTER_SLOTS }, () => ref(''));
  const rightSlotInputs = Array.from({ length: MAX_CHARACTER_SLOTS }, () => ref(''));

  const leftCharacterInput = leftSlotInputs[0]!;
  const rightCharacterInput = rightSlotInputs[0]!;

  const leftAssistOptions = ref<CharacterOption[]>([]);
  const rightAssistOptions = ref<CharacterOption[]>([]);
  const leftAssistInput = ref('');
  const rightAssistInput = ref('');

  const selectionsByGame = ref<Record<string, SavedGameSelections>>({});
  let pendingInitialLoad = false;

  const getSlotSlug = (side: 'left' | 'right', index: number): string => {
    const sb = scoreboardStore.scoreboard;
    if (index <= 0) {
      return side === 'left' ? sb.leftCharacter : sb.rightCharacter;
    }
    const list = side === 'left' ? sb.leftSecondaryCharacters : sb.rightSecondaryCharacters;
    return list[index - 1] ?? '';
  };

  const getSlotImage = (side: 'left' | 'right', index: number): string =>
    characterOptionsMap.value.get(getSlotSlug(side, index))?.image ?? '';

  const getSlotThumb = (side: 'left' | 'right', index: number): string =>
    characterOptionsMap.value.get(getSlotSlug(side, index))?.thumb ?? '';

  const leftCharacterImage = computed(() => getSlotImage('left', 0));
  const rightCharacterImage = computed(() => getSlotImage('right', 0));

  const leftAssistImage = computed(
    () => assistOptionsMap.value.get(scoreboardStore.scoreboard.leftAssist)?.image ?? '',
  );
  const rightAssistImage = computed(
    () => assistOptionsMap.value.get(scoreboardStore.scoreboard.rightAssist)?.image ?? '',
  );
  const leftAssistThumb = computed(
    () => assistOptionsMap.value.get(scoreboardStore.scoreboard.leftAssist)?.thumb ?? '',
  );
  const rightAssistThumb = computed(
    () => assistOptionsMap.value.get(scoreboardStore.scoreboard.rightAssist)?.thumb ?? '',
  );

  const baseGameFilter = (value: string, update: (fn: () => void) => void) => {
    update(() => {
      const needle = value.toLowerCase().trim();
      const availableOptions = packRegistry.allGameOptions.filter((g) => g.available);
      fightingGameOptions.value = needle
        ? availableOptions.filter((g) => g.label.toLowerCase().includes(needle))
        : availableOptions;
    });
  };

  const makeOptionFilter =
    (source: () => CharacterOption[], target: Ref<CharacterOption[]>) =>
    (value: string, update: (fn: () => void) => void) => {
      update(() => {
        const needle = value.toLowerCase().trim();
        const list = source();
        target.value = needle ? list.filter((c) => c.label.toLowerCase().includes(needle)) : list;
      });
    };

  const {
    onFocus: onGameFocus,
    onBlur: onGameBlur,
    onFilter: onGameFilter,
  } = useSelectFilter(baseGameFilter, () => scoreboardStore.updateGame(''));

  const leftSlotFilterControls = leftSlotOptions.map((target, index) =>
    useSelectFilter(
      makeOptionFilter(() => characterOptions.value, target),
      () => scoreboardStore.updateCharacterAt('left', index, ''),
    ),
  );
  const rightSlotFilterControls = rightSlotOptions.map((target, index) =>
    useSelectFilter(
      makeOptionFilter(() => characterOptions.value, target),
      () => scoreboardStore.updateCharacterAt('right', index, ''),
    ),
  );

  const {
    onFocus: onLeftAssistFocus,
    onBlur: onLeftAssistBlur,
    onFilter: onLeftAssistFilter,
  } = useSelectFilter(
    makeOptionFilter(() => assistOptions.value, leftAssistOptions),
    () => scoreboardStore.updateAssist('left', ''),
  );

  const {
    onFocus: onRightAssistFocus,
    onBlur: onRightAssistBlur,
    onFilter: onRightAssistFilter,
  } = useSelectFilter(
    makeOptionFilter(() => assistOptions.value, rightAssistOptions),
    () => scoreboardStore.updateAssist('right', ''),
  );

  const snapshotCurrentGameSelections = (game: string) => {
    if (!game) return;
    const sb = scoreboardStore.scoreboard;
    selectionsByGame.value[game] = {
      leftCharacter: sb.leftCharacter,
      rightCharacter: sb.rightCharacter,
      leftSecondaryCharacters: [...sb.leftSecondaryCharacters],
      rightSecondaryCharacters: [...sb.rightSecondaryCharacters],
      leftAssist: sb.leftAssist,
      rightAssist: sb.rightAssist,
      leftDuoEnabled: sb.leftDuoEnabled,
      rightDuoEnabled: sb.rightDuoEnabled,
    };
  };

  const syncSlotInputs = (
    bySlug: Map<string, CharacterOption>,
    leftPrimary: string,
    rightPrimary: string,
    leftSec: string[],
    rightSec: string[],
  ) => {
    leftSlotInputs[0]!.value = bySlug.get(leftPrimary)?.label ?? '';
    rightSlotInputs[0]!.value = bySlug.get(rightPrimary)?.label ?? '';
    for (let i = 1; i < MAX_CHARACTER_SLOTS; i++) {
      leftSlotInputs[i]!.value = bySlug.get(leftSec[i - 1] ?? '')?.label ?? '';
      rightSlotInputs[i]!.value = bySlug.get(rightSec[i - 1] ?? '')?.label ?? '';
    }
  };

  const applyCharactersForGame = (game: string, isGameSwitch = false) => {
    const options = characterOptions.value;
    const assists = assistOptions.value;
    for (let i = 0; i < MAX_CHARACTER_SLOTS; i++) {
      leftSlotOptions[i]!.value = options;
      rightSlotOptions[i]!.value = options;
    }
    leftAssistOptions.value = assists;
    rightAssistOptions.value = assists;

    const bySlug = characterOptionsMap.value;
    const assistBySlug = assistOptionsMap.value;
    const format = gameFormat.value;
    const extraCount = Math.max(0, format.charactersPerSide - 1);
    const saved = game ? selectionsByGame.value[game] : undefined;
    const sb = scoreboardStore.scoreboard;

    let nextLeft = saved?.leftCharacter ?? sb.leftCharacter;
    let nextRight = saved?.rightCharacter ?? sb.rightCharacter;
    if (!bySlug.has(nextLeft)) nextLeft = '';
    if (!bySlug.has(nextRight)) nextRight = '';

    const rawLeftSec = saved?.leftSecondaryCharacters ?? sb.leftSecondaryCharacters;
    const rawRightSec = saved?.rightSecondaryCharacters ?? sb.rightSecondaryCharacters;
    const nextLeftSec = Array.from({ length: extraCount }, (_, idx) => {
      const slug = rawLeftSec[idx] ?? '';
      return bySlug.has(slug) ? slug : '';
    });
    const nextRightSec = Array.from({ length: extraCount }, (_, idx) => {
      const slug = rawRightSec[idx] ?? '';
      return bySlug.has(slug) ? slug : '';
    });

    let nextLeftAssist = saved?.leftAssist ?? sb.leftAssist;
    let nextRightAssist = saved?.rightAssist ?? sb.rightAssist;
    if (!assistBySlug.has(nextLeftAssist)) nextLeftAssist = '';
    if (!assistBySlug.has(nextRightAssist)) nextRightAssist = '';

    const defaults = isGameSwitch || pendingInitialLoad ? getDefaultCharactersByGame(game) : null;
    pendingInitialLoad = false;
    if (defaults) {
      if (!nextLeft && bySlug.has(defaults.leftCharacter)) nextLeft = defaults.leftCharacter;
      if (!nextRight && bySlug.has(defaults.rightCharacter)) nextRight = defaults.rightCharacter;

      for (let i = 0; i < extraCount; i++) {
        const defLeft = defaults.leftTag[i] ?? '';
        const defRight = defaults.rightTag[i] ?? '';
        if (!nextLeftSec[i] && defLeft && bySlug.has(defLeft)) nextLeftSec[i] = defLeft;
        if (!nextRightSec[i] && defRight && bySlug.has(defRight)) nextRightSec[i] = defRight;
      }

      if (!nextLeftAssist && defaults.leftAssist && assistBySlug.has(defaults.leftAssist)) {
        nextLeftAssist = defaults.leftAssist;
      }
      if (!nextRightAssist && defaults.rightAssist && assistBySlug.has(defaults.rightAssist)) {
        nextRightAssist = defaults.rightAssist;
      }
    }

    let nextLeftDuo = false;
    let nextRightDuo = false;
    if (format.maxPlayersPerSide >= 2) {
      if (saved) {
        nextLeftDuo = saved.leftDuoEnabled;
        nextRightDuo = saved.rightDuoEnabled;
      } else if (!isGameSwitch) {
        nextLeftDuo = sb.leftDuoEnabled;
        nextRightDuo = sb.rightDuoEnabled;
      } else {
        const defaultDuo = format.defaultPlayersPerSide >= 2;
        nextLeftDuo = defaultDuo;
        nextRightDuo = defaultDuo;
      }
    }

    scoreboardStore.applyGameCharacterState({
      leftCharacter: nextLeft,
      rightCharacter: nextRight,
      leftSecondaryCharacters: nextLeftSec,
      rightSecondaryCharacters: nextRightSec,
      leftAssist: nextLeftAssist,
      rightAssist: nextRightAssist,
      leftDuoEnabled: nextLeftDuo,
      rightDuoEnabled: nextRightDuo,
    });
  };

  watch(
    () => scoreboardStore.scoreboard.game,
    (newGame, previousGame) => {
      const match = fightingGameOptions.value.find((o) => o.value === newGame);
      gameInput.value = match?.label ?? newGame;

      if (previousGame) {
        snapshotCurrentGameSelections(previousGame);
      }

      if (newGame && characterOptions.value.length === 0) {
        pendingInitialLoad = true;
        return;
      }

      applyCharactersForGame(newGame, previousGame !== undefined && previousGame !== newGame);
    },
    { immediate: true },
  );

  watch(
    () => [
      scoreboardStore.scoreboard.leftCharacter,
      scoreboardStore.scoreboard.rightCharacter,
      scoreboardStore.scoreboard.leftSecondaryCharacters,
      scoreboardStore.scoreboard.rightSecondaryCharacters,
      scoreboardStore.scoreboard.leftAssist,
      scoreboardStore.scoreboard.rightAssist,
      scoreboardStore.scoreboard.leftDuoEnabled,
      scoreboardStore.scoreboard.rightDuoEnabled,
      characterOptionsMap.value,
      assistOptionsMap.value,
    ],
    () => {
      const sb = scoreboardStore.scoreboard;
      syncSlotInputs(
        characterOptionsMap.value,
        sb.leftCharacter,
        sb.rightCharacter,
        sb.leftSecondaryCharacters,
        sb.rightSecondaryCharacters,
      );
      leftAssistInput.value = assistOptionsMap.value.get(sb.leftAssist)?.label ?? '';
      rightAssistInput.value = assistOptionsMap.value.get(sb.rightAssist)?.label ?? '';
      snapshotCurrentGameSelections(sb.game);
    },
    { immediate: true },
  );

  watch(installedPacksRevision, () => {
    const game = scoreboardStore.scoreboard.game;
    if (!game || characterOptions.value.length === 0) return;
    applyCharactersForGame(game);
  });

  return {
    gameInput,
    fightingGameOptions,
    onGameFilter,
    onGameFocus,
    onGameBlur,
    charactersPerSide,
    maxPlayersPerSide,
    supportsDuo,
    characterOptions,
    characterOptionsMap,
    leftCharacterInput,
    rightCharacterInput,
    leftCharacterImage,
    rightCharacterImage,
    leftSlotOptions,
    rightSlotOptions,
    leftSlotInputs,
    rightSlotInputs,
    leftSlotFilterControls,
    rightSlotFilterControls,
    getSlotSlug,
    getSlotImage,
    getSlotThumb,
    assistOptions,
    assistOptionsMap,
    hasAssists,
    assistLabel,
    leftAssistOptions,
    rightAssistOptions,
    leftAssistInput,
    rightAssistInput,
    leftAssistImage,
    rightAssistImage,
    leftAssistThumb,
    rightAssistThumb,
    onLeftAssistFilter,
    onLeftAssistFocus,
    onLeftAssistBlur,
    onRightAssistFilter,
    onRightAssistFocus,
    onRightAssistBlur,
  };
}
