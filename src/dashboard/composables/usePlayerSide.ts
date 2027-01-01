import { computed, ref, watch, watchEffect } from 'vue';
import { useBracketStore } from '../stores/bracket';
import { useScoreboardStore } from '../stores/scoreboard';
import { usePlayersStore } from '../stores/players';
import type { TournamentPlayersMap, TournamentSource } from '../stores/tournament-players';
import type { Schemas } from '@/types';
import { useCountryFilter } from './useCountryFilter';

export const CUSTOM_LEFT_PLAYER_ID = '__custom_left_player__';
export const CUSTOM_RIGHT_PLAYER_ID = '__custom_right_player__';

export interface PlayerSelectOption {
  value: string;
  label: string;
  source: TournamentSource | null;
  tournamentName: string | null;
  isInActiveTournament: boolean;
  isTournamentOnly: boolean;
  searchText: string;
}

const playerLabelCollator = new Intl.Collator(undefined, { sensitivity: 'base' });

export const buildPrioritizedPlayerOptions = (
  players: Schemas.Players,
  tournamentPlayers: TournamentPlayersMap,
  activeTournament?: { slug: string | null; provider: TournamentSource | null } | null,
): PlayerSelectOption[] => {
  const activeSlug = activeTournament?.slug || null;
  const activeProvider = activeTournament?.provider || null;

  const entries = Object.entries(players) as [string, Schemas.Players[string]][];
  const options: PlayerSelectOption[] = entries.map(([id, player]) => {
    const record = tournamentPlayers[id];
    const participations = record?.tournaments ?? [];
    const matchingActive = activeSlug
      ? participations.find(
          (entry) =>
            entry.tournamentSlug === activeSlug &&
            (!activeProvider || entry.source === activeProvider),
        )
      : undefined;
    const primary = matchingActive ?? participations[0] ?? null;
    const label = player.gamertag || id;
    const tournamentName = primary?.tournamentName ?? null;

    return {
      value: id,
      label,
      source: primary?.source ?? null,
      tournamentName,
      isInActiveTournament: Boolean(matchingActive),
      isTournamentOnly: Boolean(record?.tournamentOnly),
      searchText: tournamentName
        ? `${label}\0${tournamentName}`.toLowerCase()
        : label.toLowerCase(),
    };
  });

  const getRank = (opt: PlayerSelectOption): number => {
    if (opt.isInActiveTournament) return 0;
    if (opt.tournamentName) return 1;
    return 2;
  };

  return options.sort((a, b) => {
    const rankDiff = getRank(a) - getRank(b);
    if (rankDiff !== 0) return rankDiff;
    return playerLabelCollator.compare(a.label, b.label);
  });
};

// Share sorted options and gamertag lookup across left/right PlayerSidePanel instances.
let cachedOptionsKey: {
  players: Schemas.Players;
  tournamentPlayers: TournamentPlayersMap;
  slug: string | null;
  provider: TournamentSource | null;
  result: PlayerSelectOption[];
} | null = null;

let cachedGamertagsKey: {
  players: Schemas.Players;
  result: Set<string>;
} | null = null;

const getCachedPrioritizedPlayerOptions = (
  players: Schemas.Players,
  tournamentPlayers: TournamentPlayersMap,
  slug: string | null,
  provider: TournamentSource | null,
): PlayerSelectOption[] => {
  if (
    cachedOptionsKey &&
    cachedOptionsKey.players === players &&
    cachedOptionsKey.tournamentPlayers === tournamentPlayers &&
    cachedOptionsKey.slug === slug &&
    cachedOptionsKey.provider === provider
  ) {
    return cachedOptionsKey.result;
  }
  const result = buildPrioritizedPlayerOptions(players, tournamentPlayers, { slug, provider });
  cachedOptionsKey = { players, tournamentPlayers, slug, provider, result };
  return result;
};

const getCachedNormalizedGamertags = (players: Schemas.Players): Set<string> => {
  if (cachedGamertagsKey && cachedGamertagsKey.players === players) {
    return cachedGamertagsKey.result;
  }
  const result = new Set<string>();
  for (const player of Object.values(players)) {
    const normalized = normalizeName(player.gamertag || '');
    if (normalized) result.add(normalized);
  }
  cachedGamertagsKey = { players, result };
  return result;
};

const normalizeName = (value: string) => value.trim().toLowerCase();

const createPlayerId = (name: string, players: Schemas.Players): string => {
  const base =
    name
      .trim()
      .toLowerCase()
      .normalize('NFD')
      .replace(/[^\w\s-]/g, '')
      .replace(/\s+/g, '-') || 'player';

  let index = 1;
  let candidate = base;
  while (players[candidate]) {
    index += 1;
    candidate = `${base}-${index}`;
  }
  return candidate;
};

export function usePlayerSide(side: 'left' | 'right') {
  const bracketStore = useBracketStore();
  const scoreboardStore = useScoreboardStore();
  const playersStore = usePlayersStore();

  const isLeft = side === 'left';
  const CUSTOM_ID = isLeft ? CUSTOM_LEFT_PLAYER_ID : CUSTOM_RIGHT_PLAYER_ID;

  const playerId = computed({
    get: () =>
      isLeft ? scoreboardStore.scoreboard.leftPlayerId : scoreboardStore.scoreboard.rightPlayerId,
    set: (v) => scoreboardStore.updatePlayerField(side, 'PlayerId', v),
  });

  const nameOverride = computed({
    get: () =>
      isLeft
        ? scoreboardStore.scoreboard.leftNameOverride
        : scoreboardStore.scoreboard.rightNameOverride,
    set: (v) => scoreboardStore.updatePlayerField(side, 'NameOverride', v),
  });

  const teamOverride = computed({
    get: () =>
      isLeft
        ? scoreboardStore.scoreboard.leftTeamOverride
        : scoreboardStore.scoreboard.rightTeamOverride,
    set: (v) => scoreboardStore.updatePlayerField(side, 'TeamOverride', v),
  });

  const countryOverride = computed({
    get: () =>
      isLeft
        ? scoreboardStore.scoreboard.leftCountryOverride
        : scoreboardStore.scoreboard.rightCountryOverride,
    set: (v) => scoreboardStore.updatePlayerField(side, 'CountryOverride', v),
  });

  const filter = ref('');
  const inputValue = ref('');
  const focused = ref(false);
  const justFocused = ref(false);
  const userManuallyCleared = ref(false);

  const {
    countryInput,
    filteredOptions: filteredCountryOptions,
    onFilter: onCountryFilter,
    onFocus: onCountryFocus,
    onBlur: onCountryBlur,
  } = useCountryFilter(
    () => countryOverride.value,
    () => {
      countryOverride.value = '';
    },
  );

  const allPlayerOptions = computed<PlayerSelectOption[]>(() =>
    getCachedPrioritizedPlayerOptions(
      playersStore.players,
      playersStore.tournamentPlayers,
      bracketStore.attached.tournamentSlug,
      bracketStore.attached.provider,
    ),
  );

  const playerOptions = computed<PlayerSelectOption[]>(() => {
    const needle = filter.value.toLowerCase();
    const options = needle
      ? allPlayerOptions.value.filter((o) => o.searchText.includes(needle))
      : allPlayerOptions.value;

    if (playerId.value === CUSTOM_ID && nameOverride.value.trim()) {
      return [
        {
          value: CUSTOM_ID,
          label: nameOverride.value,
          source: null,
          tournamentName: null,
          isInActiveTournament: false,
          isTournamentOnly: false,
          searchText: nameOverride.value.toLowerCase(),
        },
        ...options,
      ];
    }
    return options;
  });

  const selectedPlayer = computed(() => playersStore.players[playerId.value]);

  const normalizedGamertags = computed(() => getCachedNormalizedGamertags(playersStore.players));

  const getPlayerLabel = (id: string): string => {
    if (!id) return '';
    if (id === CUSTOM_ID) return nameOverride.value;
    const player = playersStore.players[id];
    return player ? player.gamertag || id : '';
  };

  const playerExistsByGamertag = (name: string): boolean => {
    const normalized = normalizeName(name);
    return Boolean(normalized) && normalizedGamertags.value.has(normalized);
  };

  const displayName = computed(() => nameOverride.value || getPlayerLabel(playerId.value));

  const canSave = computed(
    () => Boolean(nameOverride.value.trim()) && !playerExistsByGamertag(nameOverride.value),
  );

  const teamChanged = computed(() => {
    const player = selectedPlayer.value;
    if (!player) return false;
    return player.team !== teamOverride.value;
  });

  const countryChanged = computed(() => {
    const player = selectedPlayer.value;
    if (!player) return false;
    return player.country !== countryOverride.value;
  });

  const pendingGamertag = computed(
    () => (nameOverride.value.trim() || selectedPlayer.value?.gamertag) ?? '',
  );

  const nameChanged = computed(() => {
    const player = selectedPlayer.value;
    if (!player) return false;
    return player.gamertag !== pendingGamertag.value;
  });

  const canSaveNameChange = computed(
    () => nameChanged.value && !playerExistsByGamertag(pendingGamertag.value),
  );

  const showsNameSave = computed(() => canSave.value || canSaveNameChange.value);

  const startCustomPlayer = () => {
    const wasCustom = playerId.value === CUSTOM_ID;
    playerId.value = CUSTOM_ID;
    if (!wasCustom) {
      teamOverride.value = '';
      countryOverride.value = '';
    }
  };

  const applyPlayerData = (id: string, options?: { preserveNonEmpty?: boolean }) => {
    const player = playersStore.players[id];
    if (!player) return;
    const nextTeam = player.team ?? '';
    const nextCountry = player.country ?? '';
    if ((!options?.preserveNonEmpty || !teamOverride.value) && teamOverride.value !== nextTeam) {
      teamOverride.value = nextTeam;
    }
    if (
      (!options?.preserveNonEmpty || !countryOverride.value) &&
      countryOverride.value !== nextCountry
    ) {
      countryOverride.value = nextCountry;
    }
  };

  const onFilter = (val: string, update: (fn: () => void) => void) => {
    update(() => {
      filter.value = val;
      if (!focused.value) return;

      if (justFocused.value) {
        justFocused.value = false;
        if (val === '') {
          if (playerId.value === CUSTOM_ID) {
            inputValue.value = nameOverride.value;
            return;
          }
          inputValue.value = '';
          return;
        }
      }

      userManuallyCleared.value = val === '';

      inputValue.value = val;
      nameOverride.value = val;
      if (val.trim()) startCustomPlayer();
    });
  };

  const onFocus = () => {
    focused.value = true;
    justFocused.value = true;
    userManuallyCleared.value = false;
    inputValue.value = displayName.value;
  };

  const onBlur = () => {
    focused.value = false;
    filter.value = '';

    if (userManuallyCleared.value) {
      playerId.value = '';
      nameOverride.value = '';
      teamOverride.value = '';
      countryOverride.value = '';
      userManuallyCleared.value = false;
    }

    inputValue.value = displayName.value;
  };

  const onSelect = (id: string) => {
    focused.value = false;
    filter.value = '';
    userManuallyCleared.value = false;

    if (!id) {
      playerId.value = '';
      nameOverride.value = '';
      teamOverride.value = '';
      countryOverride.value = '';
      inputValue.value = '';
      return;
    }

    if (!playersStore.players[id]) return;

    playerId.value = id;
    nameOverride.value = '';
    inputValue.value = getPlayerLabel(id);
    applyPlayerData(id);
  };

  const savePlayer = () => {
    const gamertag = nameOverride.value.trim();
    if (!gamertag || playerExistsByGamertag(gamertag)) return;
    const id = createPlayerId(gamertag, playersStore.players);
    playersStore.upsertPlayer(id, {
      gamertag,
      name: '',
      team: teamOverride.value,
      country: countryOverride.value,
      twitter: '',
    });
    playerId.value = id;
    nameOverride.value = '';
    inputValue.value = gamertag;
  };

  const saveNameChange = () => {
    const player = selectedPlayer.value;
    if (!player || !canSaveNameChange.value) return;
    playersStore.upsertPlayer(playerId.value, { ...player, gamertag: pendingGamertag.value });
    nameOverride.value = '';
  };

  const saveTeamChange = () => {
    const player = selectedPlayer.value;
    if (!player) return;
    playersStore.upsertPlayer(playerId.value, { ...player, team: teamOverride.value });
  };

  const saveCountryChange = () => {
    const player = selectedPlayer.value;
    if (!player) return;
    playersStore.upsertPlayer(playerId.value, { ...player, country: countryOverride.value });
  };

  const onNameSave = () => {
    if (canSave.value) {
      savePlayer();
      return;
    }
    saveNameChange();
  };

  watch(playerId, (id) => applyPlayerData(id, { preserveNonEmpty: true }), { immediate: true });

  watch(
    selectedPlayer,
    (player) => {
      // avoid wiping persisted player IDs on fresh clients before the players map finishes syncing
      if (Object.keys(playersStore.players).length === 0) {
        return;
      }
      if (!player && playerId.value && playerId.value !== CUSTOM_ID) {
        playerId.value = '';
        onSelect('');
      }
    },
    { immediate: true },
  );

  watchEffect(() => {
    if (!focused.value) {
      inputValue.value = displayName.value;
    }
  });

  return {
    playerId,
    selectedPlayer,
    teamOverride,
    countryOverride,
    inputValue,
    countryInput,
    filteredCountryOptions,
    playerOptions,
    displayName,
    teamChanged,
    countryChanged,
    showsNameSave,
    onFilter,
    onFocus,
    onBlur,
    onSelect,
    onNameSave,
    saveTeamChange,
    saveCountryChange,
    onCountryFilter,
    onCountryFocus,
    onCountryBlur,
  };
}
