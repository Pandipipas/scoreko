<script setup lang="ts">
import { computed, inject, ref, watch } from 'vue';
import { CHARACTER_GAME_KEY } from '../../composables/useCharacterGame';
import { useDashboardUi } from '../../composables/useDashboardUi';
import { useNotify } from '../../composables/useNotify';
import { usePlayerSide } from '../../composables/usePlayerSide';
import { useTourDemoAssets } from '../../composables/useTourDemoAssets';
import { t } from '../../i18n';
import { useBracketStore } from '../../stores/bracket';
import { useScoreboardStore } from '../../stores/scoreboard';
import { useShortcutSettingsStore } from '../../stores/shortcut-settings';
import { getFlagSvgUrl } from '../../util/flags';
import { getSideMatchProgress, getBannerCountryCode } from '../../util/scoreboard-banner';
import { TOUR_DEMO_SCOREBOARD } from '../../util/tour-demo-data';
import challongeIcoUrl from '../../assets/challonge.ico';
import startggSvgUrl from '../../assets/startgg.svg';
import KeycapHint from '../common/KeycapHint.vue';

defineOptions({ name: 'PlayerSidePanel' });

interface Props {
  side: 'left' | 'right';
}

const props = defineProps<Props>();

const bracketStore = useBracketStore();
const scoreboardStore = useScoreboardStore();
const shortcutSettingsStore = useShortcutSettingsStore();
const ux = useDashboardUi();
const demoAssets = useTourDemoAssets();
const player = usePlayerSide(props.side);
const { notifySuccess } = useNotify();

const isLeft = computed(() => props.side === 'left');
const slotTag = computed(() => (isLeft.value ? 'P1' : 'P2'));

const decrementShortcut = computed(() => {
  if (!shortcutSettingsStore.shortcutsEnabled) return '';
  return isLeft.value
    ? shortcutSettingsStore.shortcuts.leftDecrement
    : shortcutSettingsStore.shortcuts.rightDecrement;
});

const incrementShortcut = computed(() => {
  if (!shortcutSettingsStore.shortcutsEnabled) return '';
  return isLeft.value
    ? shortcutSettingsStore.shortcuts.leftIncrement
    : shortcutSettingsStore.shortcuts.rightIncrement;
});

const {
  leftCharacterOptions,
  rightCharacterOptions,
  leftCharacterInput,
  rightCharacterInput,
  leftCharacterThumb,
  rightCharacterThumb,
  onLeftCharacterFilter,
  onLeftCharacterFocus,
  onLeftCharacterBlur,
  onRightCharacterFilter,
  onRightCharacterFocus,
  onRightCharacterBlur,
} = inject(CHARACTER_GAME_KEY)!;

const hasRealSideData = computed(() => {
  const sb = scoreboardStore.scoreboard;
  if (isLeft.value) {
    return Boolean(
      sb.leftPlayerId ||
      sb.leftNameOverride ||
      sb.leftTeamOverride ||
      sb.leftCountryOverride ||
      sb.leftCharacter ||
      sb.leftScore > 0 ||
      sb.leftBracketStatus,
    );
  }
  return Boolean(
    sb.rightPlayerId ||
    sb.rightNameOverride ||
    sb.rightTeamOverride ||
    sb.rightCountryOverride ||
    sb.rightCharacter ||
    sb.rightScore > 0 ||
    sb.rightBracketStatus,
  );
});

const isTourDemo = computed(() => ux.activeTourId.value === 'dashboard' && !hasRealSideData.value);

const characterOptions = computed(() =>
  isLeft.value ? leftCharacterOptions.value : rightCharacterOptions.value,
);

const characterInputValue = computed({
  get: () => {
    if (isTourDemo.value) {
      return isLeft.value
        ? demoAssets.leftCharacterLabel.value
        : demoAssets.rightCharacterLabel.value;
    }
    return isLeft.value ? leftCharacterInput.value : rightCharacterInput.value;
  },
  set: (v) => {
    if (isLeft.value) leftCharacterInput.value = v;
    else rightCharacterInput.value = v;
  },
});

const characterThumb = computed(() => {
  if (isTourDemo.value) {
    return isLeft.value
      ? demoAssets.leftCharacterThumb.value
      : demoAssets.rightCharacterThumb.value;
  }
  return isLeft.value ? leftCharacterThumb.value : rightCharacterThumb.value;
});

const portraitError = ref(false);
watch(characterThumb, () => {
  portraitError.value = false;
});

const onCharacterFilter = computed(() =>
  isLeft.value ? onLeftCharacterFilter : onRightCharacterFilter,
);

const onCharacterFocus = computed(() =>
  isLeft.value ? onLeftCharacterFocus : onRightCharacterFocus,
);

const onCharacterBlur = computed(() => (isLeft.value ? onLeftCharacterBlur : onRightCharacterBlur));

const character = computed({
  get: () =>
    isLeft.value
      ? scoreboardStore.scoreboard.leftCharacter
      : scoreboardStore.scoreboard.rightCharacter,
  set: (v) => scoreboardStore.updateCharacter(props.side, v),
});

const sideLabel = computed(() => t(isLeft.value ? 'scoreboardLeft' : 'scoreboardRight'));

const score = computed(() => {
  if (isTourDemo.value) {
    return isLeft.value ? TOUR_DEMO_SCOREBOARD.leftScore : TOUR_DEMO_SCOREBOARD.rightScore;
  }
  return isLeft.value
    ? scoreboardStore.scoreboard.leftScore
    : scoreboardStore.scoreboard.rightScore;
});

const opponentScore = computed(() => {
  if (isTourDemo.value) {
    return isLeft.value ? TOUR_DEMO_SCOREBOARD.rightScore : TOUR_DEMO_SCOREBOARD.leftScore;
  }
  return isLeft.value
    ? scoreboardStore.scoreboard.rightScore
    : scoreboardStore.scoreboard.leftScore;
});

const showFormatProgress = computed(
  () =>
    isTourDemo.value ||
    bracketStore.attached.provider !== null ||
    bracketStore.activeMatch !== null ||
    bracketStore.matchFormatPreference !== 'auto',
);

const matchProgress = computed(() =>
  getSideMatchProgress(
    score.value,
    opponentScore.value,
    isTourDemo.value
      ? TOUR_DEMO_SCOREBOARD.targetWins
      : showFormatProgress.value
        ? bracketStore.activeMatchFormat.targetWins
        : 0,
  ),
);

const bracketStatus = computed(() => {
  if (isTourDemo.value) {
    return isLeft.value
      ? TOUR_DEMO_SCOREBOARD.leftBracketStatus
      : TOUR_DEMO_SCOREBOARD.rightBracketStatus;
  }
  const raw = isLeft.value
    ? scoreboardStore.scoreboard.leftBracketStatus
    : scoreboardStore.scoreboard.rightBracketStatus;
  return raw === 'W' || raw === 'L' ? raw : '';
});

const resolvedCountryCode = computed(() =>
  isTourDemo.value
    ? isLeft.value
      ? TOUR_DEMO_SCOREBOARD.leftCountry
      : TOUR_DEMO_SCOREBOARD.rightCountry
    : getBannerCountryCode(player.countryOverride.value, player.selectedPlayer.value?.country),
);

const selectedFlagUrl = computed(() =>
  resolvedCountryCode.value ? getFlagSvgUrl(resolvedCountryCode.value) : null,
);

const hasUnsavedLocalChanges = computed(
  () => player.showsNameSave.value || player.teamChanged.value || player.countryChanged.value,
);

const hasSideData = computed(() => hasRealSideData.value);

const displayedPlayerModel = computed(() => {
  if (!isTourDemo.value) return player.playerId.value;
  return isLeft.value ? TOUR_DEMO_SCOREBOARD.leftPlayer : TOUR_DEMO_SCOREBOARD.rightPlayer;
});

const displayedCharacterModel = computed(() => {
  if (!isTourDemo.value) return character.value;
  return isLeft.value ? demoAssets.leftCharacterLabel.value : demoAssets.rightCharacterLabel.value;
});

const displayedPlayerInput = computed(() => {
  if (!isTourDemo.value) return player.inputValue.value;
  return isLeft.value ? TOUR_DEMO_SCOREBOARD.leftPlayer : TOUR_DEMO_SCOREBOARD.rightPlayer;
});

const displayedTeam = computed(() => {
  if (!isTourDemo.value) return player.teamOverride.value;
  return isLeft.value ? TOUR_DEMO_SCOREBOARD.leftTeam : TOUR_DEMO_SCOREBOARD.rightTeam;
});

const displayedCountry = computed(() => {
  if (!isTourDemo.value) return player.countryOverride.value;
  return isLeft.value ? TOUR_DEMO_SCOREBOARD.leftCountry : TOUR_DEMO_SCOREBOARD.rightCountry;
});

const adjustScore = (delta: number) => {
  if (isLeft.value) {
    if (delta > 0) scoreboardStore.incrementLeftScore();
    else scoreboardStore.decrementLeftScore();
  } else {
    if (delta > 0) scoreboardStore.incrementRightScore();
    else scoreboardStore.decrementRightScore();
  }
};

const handleSaveLocalChanges = () => {
  if (player.showsNameSave.value) {
    player.onNameSave();
  }
  if (player.teamChanged.value) {
    player.saveTeamChange();
  }
  if (player.countryChanged.value) {
    player.saveCountryChange();
  }
  notifySuccess(t('scoreboardSavedLocally'));
};
</script>

<template>
  <div class="player-deck" :class="`player-deck--${side}`">
    <div class="player-deck__header">
      <div class="player-deck__identity">
        <span class="player-deck__slot-badge">{{ slotTag }}</span>
        <span class="player-deck__title">{{ sideLabel }}</span>
        <button
          v-if="bracketStatus"
          type="button"
          class="player-deck__bracket-badge"
          :class="bracketStatus === 'W' ? 'is-winners' : 'is-losers'"
          @click="scoreboardStore.setGrandFinalsAdvantage(side)"
        >
          {{ bracketStatus }}
          <QTooltip class="glass-tooltip" anchor="top middle" self="bottom middle" :offset="[0, 6]">
            {{
              bracketStatus === 'W' ? t('bannerWinnersBadgeTooltip') : t('bannerLosersBadgeTooltip')
            }}
          </QTooltip>
        </button>
      </div>

      <QBtn
        v-if="hasSideData"
        flat
        round
        dense
        size="xs"
        icon="close"
        color="grey-5"
        class="subtle-action-btn player-deck__clear-btn"
        :aria-label="t('scoreboardClearSide')"
        @click="scoreboardStore.clearSide(side)"
      >
        <QTooltip class="glass-tooltip" anchor="top middle" self="bottom middle" :offset="[0, 6]">
          {{ t('tooltipClearSide') }}
        </QTooltip>
      </QBtn>
    </div>

    <div class="player-deck__fields">
      <QSelect
        :model-value="displayedPlayerModel"
        :input-value="displayedPlayerInput"
        :options="player.playerOptions.value"
        :label="t('scoreboardLabelPlayer')"
        outlined
        dense
        emit-value
        map-options
        use-input
        input-debounce="250"
        hide-selected
        fill-input
        options-dense
        color="primary"
        popup-content-class="glass-panel glass-dropdown"
        class="desk-field"
        @filter="player.onFilter"
        @focus="player.onFocus"
        @blur="player.onBlur"
        @update:input-value="player.inputValue.value = $event"
        @update:model-value="player.onSelect"
      >
        <template #prepend>
          <QIcon name="person" size="18px" />
        </template>
        <template #before-options>
          <div class="text-caption text-grey-5 q-pa-sm text-center">
            {{ t('scoreboardPlayerHint') }}
          </div>
        </template>
        <template #option="scope">
          <QItem v-bind="scope.itemProps">
            <QItemSection>
              <QItemLabel class="player-deck__player-option">
                <span class="ellipsis">{{ scope.opt.label }}</span>
                <span
                  v-if="scope.opt.tournamentName"
                  class="player-deck__tournament-pill"
                  :class="{
                    'player-deck__tournament-pill--active': scope.opt.isInActiveTournament,
                  }"
                >
                  <img
                    v-if="scope.opt.source === 'startgg'"
                    :src="startggSvgUrl"
                    alt="start.gg"
                    class="player-deck__source-icon"
                  />
                  <img
                    v-else-if="scope.opt.source === 'challonge'"
                    :src="challongeIcoUrl"
                    alt="Challonge"
                    class="player-deck__source-icon"
                  />
                  <QIcon v-else name="emoji_events" size="11px" />
                  <span class="player-deck__tournament-name">{{ scope.opt.tournamentName }}</span>
                  <QTooltip class="glass-tooltip">
                    {{ t('playersParticipatingIn', { tournament: scope.opt.tournamentName }) }}
                  </QTooltip>
                </span>
              </QItemLabel>
            </QItemSection>
          </QItem>
        </template>
      </QSelect>

      <div class="player-deck__meta-row">
        <QInput
          :model-value="displayedTeam"
          :label="t('scoreboardLabelTeam')"
          :placeholder="t('scoreboardTeamHint')"
          outlined
          dense
          debounce="300"
          color="primary"
          class="desk-field"
          @update:model-value="player.teamOverride.value = String($event ?? '')"
        >
          <template #prepend>
            <QIcon name="groups" size="17px" />
          </template>
        </QInput>

        <QSelect
          :model-value="displayedCountry"
          :input-value="player.countryInput.value"
          :options="player.filteredCountryOptions.value"
          option-value="value"
          option-label="label"
          emit-value
          map-options
          use-input
          input-debounce="250"
          hide-selected
          fill-input
          :label="t('scoreboardLabelCountry')"
          outlined
          dense
          options-dense
          color="primary"
          popup-content-class="glass-panel glass-dropdown"
          class="desk-field"
          @filter="player.onCountryFilter"
          @focus="player.onCountryFocus"
          @blur="player.onCountryBlur"
          @update:input-value="player.countryInput.value = $event"
          @update:model-value="player.countryOverride.value = String($event ?? '')"
        >
          <template #prepend>
            <img
              v-if="selectedFlagUrl"
              :src="selectedFlagUrl"
              :alt="resolvedCountryCode"
              decoding="async"
              class="player-deck__flag-thumb"
            />
            <QIcon v-else name="flag" size="17px" />
          </template>
          <template #option="scope">
            <QItem v-bind="scope.itemProps">
              <QItemSection>
                <QItemLabel class="player-deck__country-option">
                  <img
                    v-if="getFlagSvgUrl(scope.opt.value)"
                    :src="getFlagSvgUrl(scope.opt.value)!"
                    :alt="scope.opt.value"
                    loading="lazy"
                    decoding="async"
                    class="player-deck__flag-thumb"
                  />
                  <span>{{ scope.opt.label }}</span>
                </QItemLabel>
              </QItemSection>
            </QItem>
          </template>
          <template #before-options>
            <div class="text-caption text-grey-5 q-pa-sm text-center">
              {{ t('scoreboardCountryHint') }}
            </div>
          </template>
        </QSelect>
      </div>

      <div class="player-deck__character-row">
        <div
          class="player-deck__avatar"
          :class="{ 'player-deck__avatar--filled': Boolean(characterThumb && !portraitError) }"
        >
          <img
            v-if="characterThumb && !portraitError"
            :src="characterThumb"
            alt=""
            decoding="async"
            class="player-deck__avatar-img"
            @error="portraitError = true"
          />
          <QIcon v-else name="sports_martial_arts" size="18px" class="player-deck__avatar-empty" />
        </div>

        <QSelect
          :model-value="displayedCharacterModel"
          :input-value="characterInputValue"
          :options="characterOptions"
          option-value="value"
          option-label="label"
          emit-value
          map-options
          :label="t('scoreboardLabelCharacter')"
          outlined
          dense
          options-dense
          use-input
          input-debounce="250"
          hide-selected
          fill-input
          color="primary"
          popup-content-class="glass-panel glass-dropdown"
          class="desk-field player-deck__character-select"
          :disable="!scoreboardStore.scoreboard.game && !isTourDemo"
          @filter="onCharacterFilter"
          @focus="onCharacterFocus"
          @blur="onCharacterBlur"
          @update:input-value="characterInputValue = $event"
          @update:model-value="character = String($event ?? '')"
        >
          <template #before-options>
            <div class="text-caption text-grey-5 q-pa-sm text-center">
              {{ t('scoreboardCharacterHint') }}
            </div>
          </template>
          <template #option="scope">
            <QItem v-bind="scope.itemProps">
              <QItemSection>
                <QItemLabel class="player-deck__character-option">
                  <img
                    v-if="scope.opt.thumb"
                    :src="scope.opt.thumb"
                    alt=""
                    loading="lazy"
                    decoding="async"
                    class="player-deck__char-thumb"
                  />
                  <span class="ellipsis">{{ scope.opt.label }}</span>
                  <span v-if="scope.opt.dlc" class="player-deck__dlc-badge">DLC</span>
                </QItemLabel>
              </QItemSection>
            </QItem>
          </template>
        </QSelect>
      </div>

      <Transition name="fade-slide">
        <button
          v-if="hasUnsavedLocalChanges"
          type="button"
          class="player-deck__save-pill"
          @click="handleSaveLocalChanges"
        >
          <QIcon name="save" size="14px" />
          <span>{{ t('scoreboardSaveLocalChanges') }}</span>
          <QTooltip class="glass-tooltip" anchor="top middle" self="bottom middle" :offset="[0, 6]">
            {{ t('tooltipSaveLocalOverride') }}
          </QTooltip>
        </button>
      </Transition>
    </div>

    <div
      class="player-deck__score-dock"
      :class="{
        'is-leading': matchProgress.isLeading,
        'is-match-point': matchProgress.isMatchPoint,
        'is-winner': matchProgress.isSetWon,
      }"
    >
      <QBtn
        outline
        color="grey-4"
        class="score-dock__btn score-dock__btn--minus btn-active-scale"
        :disable="score <= 0"
        :aria-label="t('tooltipDecreaseScore')"
        @click="adjustScore(-1)"
      >
        <div class="score-dock__btn-inner">
          <QIcon name="remove" size="20px" />
          <KeycapHint :keys="decrementShortcut" />
        </div>
        <QTooltip class="glass-tooltip" anchor="top middle" self="bottom middle" :offset="[0, 8]">
          {{ t('tooltipDecreaseScore') }}
        </QTooltip>
      </QBtn>

      <div class="score-dock__readout">
        <span
          v-if="matchProgress.isSetWon || matchProgress.isMatchPoint"
          class="score-dock__state-tag"
          :class="matchProgress.isSetWon ? 'is-won' : 'is-mp'"
        >
          {{ matchProgress.isSetWon ? t('bannerSetWon') : t('bannerMatchPoint') }}
        </span>
        <div :key="score" class="score-dock__value pulse-pop">
          {{ score }}
        </div>
      </div>

      <QBtn
        unelevated
        class="score-dock__btn score-dock__btn--plus btn-active-scale"
        :disable="score >= 99"
        :aria-label="t('tooltipIncreaseScore')"
        @click="adjustScore(1)"
      >
        <div class="score-dock__btn-inner">
          <QIcon name="add" size="22px" />
          <KeycapHint :keys="incrementShortcut" tone="light" />
        </div>
        <QTooltip class="glass-tooltip" anchor="top middle" self="bottom middle" :offset="[0, 8]">
          {{ t('tooltipIncreaseScore') }}
        </QTooltip>
      </QBtn>
    </div>
  </div>
</template>

<style scoped lang="scss">
.player-deck {
  --side-accent: var(--banner-accent-left, #e66b3c);

  display: flex;
  flex-direction: column;
  gap: 14px;
  height: 100%;

  &--right {
    --side-accent: var(--banner-accent-right, #38bdf8);
  }
}

.player-deck__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.player-deck__identity {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.player-deck__slot-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 20px;
  padding: 0 7px;
  border-radius: 5px;
  font-family: var(--font-mono);
  font-size: 0.68rem;
  font-weight: 800;
  letter-spacing: 0.04em;
  color: var(--side-accent);
  background: color-mix(in srgb, var(--side-accent) 16%, transparent);
  border: 1px solid color-mix(in srgb, var(--side-accent) 42%, transparent);
  flex-shrink: 0;
}

.player-deck__title {
  font-size: 0.88rem;
  font-weight: 600;
  color: var(--text-base);
  letter-spacing: 0.01em;
}

.player-deck__bracket-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 20px;
  height: 18px;
  padding: 0 5px;
  border-radius: 4px;
  font-size: 0.65rem;
  font-weight: 800;
  cursor: pointer;
  border: 1px solid transparent;
  transition:
    transform 0.15s ease,
    filter 0.15s ease;

  &:hover {
    transform: translateY(-1px);
    filter: brightness(1.12);
  }

  &.is-winners {
    background: rgba(76, 175, 80, 0.22);
    color: #81c784;
    border-color: rgba(76, 175, 80, 0.5);
  }

  &.is-losers {
    background: rgba(255, 193, 7, 0.18);
    color: #ffd54f;
    border-color: rgba(255, 193, 7, 0.45);
  }
}

.player-deck__clear-btn {
  opacity: 0.65;

  &:hover {
    opacity: 1;
  }
}

.player-deck__fields {
  display: flex;
  flex-direction: column;
  gap: 10px;
  flex: 1;
}

.player-deck__meta-row {
  display: grid;
  grid-template-columns: minmax(0, 0.85fr) minmax(0, 1.15fr);
  gap: 8px;
}

.player-deck__character-row {
  display: flex;
  align-items: stretch;
  gap: 8px;
}

.player-deck__avatar {
  width: 40px;
  height: 40px;
  border-radius: 8px;
  background: rgba(255, 255, 255, 0.035);
  border: 1px solid var(--border-subtle);
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  flex-shrink: 0;
  transition:
    border-color 0.2s ease,
    box-shadow 0.2s ease;

  &--filled {
    border-color: color-mix(in srgb, var(--side-accent) 52%, transparent);
    background: color-mix(in srgb, var(--side-accent) 10%, rgba(0, 0, 0, 0.35));
    box-shadow: 0 0 12px color-mix(in srgb, var(--side-accent) 18%, transparent);
  }
}

.player-deck__avatar-img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  object-position: top center;
}

.player-deck__avatar-empty {
  color: var(--text-muted);
  opacity: 0.55;
}

.player-deck__character-select {
  flex: 1;
  min-width: 0;
}

.player-deck__save-pill {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  width: 100%;
  padding: 5px 10px;
  border-radius: 7px;
  font-size: 0.74rem;
  font-weight: 600;
  color: var(--q-primary);
  background: var(--bg-primary-transparent);
  border: 1px solid rgba(230, 107, 60, 0.38);
  cursor: pointer;
  transition:
    background-color 0.18s ease,
    border-color 0.18s ease,
    transform 0.12s ease;

  &:hover {
    background: rgba(230, 107, 60, 0.22);
    border-color: rgba(230, 107, 60, 0.62);
  }

  &:active {
    transform: scale(0.98);
  }
}

.player-deck__score-dock {
  display: grid;
  grid-template-columns: 56px minmax(0, 1fr) 76px;
  align-items: center;
  gap: 10px;
  padding: 8px;
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
  margin-top: auto;
  transition:
    border-color 0.25s ease,
    box-shadow 0.25s ease;

  &.is-leading {
    border-color: color-mix(in srgb, var(--side-accent) 34%, transparent);
  }

  &.is-match-point {
    border-color: color-mix(in srgb, var(--side-accent) 56%, transparent);
    box-shadow: inset 0 0 18px color-mix(in srgb, var(--side-accent) 10%, transparent);
  }

  &.is-winner {
    border-color: rgba(76, 175, 80, 0.55);
    box-shadow: inset 0 0 18px rgba(76, 175, 80, 0.12);
  }
}

.score-dock__btn {
  height: 48px;
  min-height: 48px;
  border-radius: 8px;
  padding: 0;
  transition:
    transform 0.1s ease,
    filter 0.15s ease,
    background-color 0.2s ease;

  &--minus {
    border-color: var(--border-medium);
    background: rgba(255, 255, 255, 0.03);

    &:hover:not(:disabled) {
      background: rgba(255, 255, 255, 0.08);
    }
  }

  &--plus {
    background: var(--side-accent);
    color: #0d0f14;
    font-weight: 700;
    box-shadow: 0 4px 14px color-mix(in srgb, var(--side-accent) 28%, transparent);

    &:hover:not(:disabled) {
      filter: brightness(1.08);
    }
  }
}

.score-dock__btn-inner {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 2px;
  line-height: 1;
}

.score-dock__readout {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  min-width: 0;
  user-select: none;
}

.score-dock__state-tag {
  font-size: 0.58rem;
  font-weight: 800;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  line-height: 1;
  padding: 2px 6px;
  border-radius: 4px;
  margin-bottom: 2px;

  &.is-mp {
    color: var(--side-accent);
    background: color-mix(in srgb, var(--side-accent) 16%, transparent);
  }

  &.is-won {
    color: #81c784;
    background: rgba(76, 175, 80, 0.18);
  }
}

.score-dock__value {
  font-family: var(--font-mono);
  font-size: 2.05rem;
  font-weight: 700;
  line-height: 1;
  color: var(--text-base);
  font-variant-numeric: tabular-nums;
}

.player-deck__character-option,
.player-deck__player-option,
.player-deck__country-option {
  display: flex;
  align-items: center;
  gap: 8px;
}

.player-deck__char-thumb {
  width: 26px;
  height: 26px;
  border-radius: 5px;
  object-fit: cover;
  object-position: top center;
  background: rgba(255, 255, 255, 0.05);
  border: 1px solid var(--border-subtle);
  flex-shrink: 0;
}

.player-deck__flag-thumb {
  width: 18px;
  height: 13px;
  border-radius: 2px;
  object-fit: cover;
  border: 1px solid rgba(255, 255, 255, 0.2);
  flex-shrink: 0;
}

.player-deck__source-icon {
  width: 11px;
  height: 11px;
  border-radius: 2px;
  flex-shrink: 0;
}

.player-deck__tournament-pill {
  margin-left: auto;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 1px 6px;
  border-radius: 999px;
  font-size: 0.68rem;
  font-weight: 500;
  color: var(--text-muted);
  background: var(--bg-subtle);
  border: 1px solid var(--border-subtle);
  flex-shrink: 0;
}

.player-deck__tournament-pill--active {
  color: #90caf9;
  background: rgba(33, 150, 243, 0.16);
  border-color: rgba(33, 150, 243, 0.42);
}

.player-deck__tournament-name {
  max-width: 120px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.player-deck__dlc-badge {
  margin-left: auto;
  display: inline-flex;
  align-items: center;
  padding: 1px 5px;
  border-radius: 3px;
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0.05em;
  line-height: 14px;
  background: rgba(139, 92, 246, 0.2);
  color: #a78bfa;
  border: 1px solid rgba(139, 92, 246, 0.45);
  flex-shrink: 0;
}

.fade-slide-enter-active,
.fade-slide-leave-active {
  transition:
    opacity 0.18s ease,
    transform 0.18s ease;
}

.fade-slide-enter-from,
.fade-slide-leave-to {
  opacity: 0;
  transform: translateY(-4px);
}

@media (max-width: 520px) {
  .player-deck__meta-row {
    grid-template-columns: 1fr;
  }
}
</style>
