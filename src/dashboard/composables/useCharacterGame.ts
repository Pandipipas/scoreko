import { computed, ref, watch, type InjectionKey, type Ref } from 'vue';
import { getCharactersByGame, getDefaultCharactersByGame } from '@/shared/characters';
import { installedPacksRevision } from '@/bridge/characters';
import type { GameSelectOption } from '@/types/pack-types';
import { useScoreboardStore } from '../stores/scoreboard';
import { usePacksStore } from '../stores/packs';
import { useClearableSelectFilter } from './useClearableSelectFilter';

export type CharacterOption = ReturnType<typeof getCharactersByGame>[number];
export type CharacterGameContext = ReturnType<typeof useCharacterGame>;
export const CHARACTER_GAME_KEY: InjectionKey<CharacterGameContext> = Symbol('characterGame');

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
  const leftCharacterOptions = ref<CharacterOption[]>([]);
  const rightCharacterOptions = ref<CharacterOption[]>([]);
  const leftCharacterInput = ref('');
  const rightCharacterInput = ref('');

  const charactersByGame = ref<Record<string, { leftCharacter: string; rightCharacter: string }>>(
    {},
  );

  const leftCharacterImage = computed(
    () => characterOptionsMap.value.get(scoreboardStore.scoreboard.leftCharacter)?.image ?? '',
  );

  const rightCharacterImage = computed(
    () => characterOptionsMap.value.get(scoreboardStore.scoreboard.rightCharacter)?.image ?? '',
  );

  const leftCharacterThumb = computed(
    () => characterOptionsMap.value.get(scoreboardStore.scoreboard.leftCharacter)?.thumb ?? '',
  );

  const rightCharacterThumb = computed(
    () => characterOptionsMap.value.get(scoreboardStore.scoreboard.rightCharacter)?.thumb ?? '',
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

  const makeCharacterFilter =
    (target: Ref<CharacterOption[]>) => (value: string, update: (fn: () => void) => void) => {
      update(() => {
        const needle = value.toLowerCase().trim();
        target.value = needle
          ? characterOptions.value.filter((c) => c.label.toLowerCase().includes(needle))
          : characterOptions.value;
      });
    };

  const {
    onFocus: onGameFocus,
    onBlur: onGameBlur,
    onFilter: onGameFilter,
  } = useClearableSelectFilter(baseGameFilter, () => scoreboardStore.updateGame(''));

  const {
    onFocus: onLeftCharacterFocus,
    onBlur: onLeftCharacterBlur,
    onFilter: onLeftCharacterFilter,
  } = useClearableSelectFilter(makeCharacterFilter(leftCharacterOptions), () =>
    scoreboardStore.updateCharacter('left', ''),
  );

  const {
    onFocus: onRightCharacterFocus,
    onBlur: onRightCharacterBlur,
    onFilter: onRightCharacterFilter,
  } = useClearableSelectFilter(makeCharacterFilter(rightCharacterOptions), () =>
    scoreboardStore.updateCharacter('right', ''),
  );

  const applyCharactersForGame = (game: string, options: CharacterOption[]) => {
    leftCharacterOptions.value = options;
    rightCharacterOptions.value = options;

    const bySlug = new Map(options.map((o) => [o.value, o]));
    const saved = game ? charactersByGame.value[game] : undefined;
    const { leftCharacter: curLeft, rightCharacter: curRight } = scoreboardStore.scoreboard;

    let nextLeft = saved?.leftCharacter ?? curLeft;
    let nextRight = saved?.rightCharacter ?? curRight;

    if (!bySlug.has(nextLeft)) nextLeft = '';
    if (!bySlug.has(nextRight)) nextRight = '';

    const defaults = getDefaultCharactersByGame(game);
    if (defaults) {
      if (!nextLeft && bySlug.has(defaults.leftCharacter)) nextLeft = defaults.leftCharacter;
      if (!nextRight && bySlug.has(defaults.rightCharacter)) nextRight = defaults.rightCharacter;
    }

    scoreboardStore.updateCharacters(nextLeft, nextRight);
    leftCharacterInput.value = bySlug.get(nextLeft)?.label ?? '';
    rightCharacterInput.value = bySlug.get(nextRight)?.label ?? '';
  };

  watch(
    () => scoreboardStore.scoreboard.game,
    (newGame, previousGame) => {
      const match = fightingGameOptions.value.find((o) => o.value === newGame);
      gameInput.value = match?.label ?? newGame;

      if (previousGame) {
        charactersByGame.value[previousGame] = {
          leftCharacter: scoreboardStore.scoreboard.leftCharacter,
          rightCharacter: scoreboardStore.scoreboard.rightCharacter,
        };
      }

      const options = getCharactersByGame(newGame);
      if (newGame && options.length === 0) return;

      applyCharactersForGame(newGame, options);
    },
    { immediate: true },
  );

  watch(
    () => scoreboardStore.scoreboard.leftCharacter,
    (value) => {
      leftCharacterInput.value = characterOptionsMap.value.get(value)?.label ?? '';
      const game = scoreboardStore.scoreboard.game;
      if (game) {
        charactersByGame.value[game] = {
          leftCharacter: value,
          rightCharacter: scoreboardStore.scoreboard.rightCharacter,
        };
      }
    },
    { immediate: true },
  );

  watch(
    () => scoreboardStore.scoreboard.rightCharacter,
    (value) => {
      rightCharacterInput.value = characterOptionsMap.value.get(value)?.label ?? '';
      const game = scoreboardStore.scoreboard.game;
      if (game) {
        charactersByGame.value[game] = {
          leftCharacter: scoreboardStore.scoreboard.leftCharacter,
          rightCharacter: value,
        };
      }
    },
    { immediate: true },
  );

  watch(installedPacksRevision, () => {
    const game = scoreboardStore.scoreboard.game;
    if (!game) return;

    const options = getCharactersByGame(game);
    if (options.length === 0) return;

    applyCharactersForGame(game, options);
  });

  return {
    gameInput,
    fightingGameOptions,
    onGameFilter,
    onGameFocus,
    onGameBlur,
    leftCharacterOptions,
    rightCharacterOptions,
    characterOptions,
    characterOptionsMap,
    leftCharacterInput,
    rightCharacterInput,
    leftCharacterImage,
    rightCharacterImage,
    leftCharacterThumb,
    rightCharacterThumb,
    onLeftCharacterFilter,
    onLeftCharacterFocus,
    onLeftCharacterBlur,
    onRightCharacterFilter,
    onRightCharacterFocus,
    onRightCharacterBlur,
  };
}
