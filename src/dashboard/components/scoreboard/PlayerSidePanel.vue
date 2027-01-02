<script setup lang="ts">
import { computed, inject, ref, watch } from 'vue';
import { CHARACTER_GAME_KEY } from '../../composables/useCharacterGame';
import { useDashboardUi } from '../../composables/useDashboardUi';
import { useTourDemoAssets } from '../../composables/useTourDemoAssets';
import { t } from '../../i18n';
import { useBracketStore } from '../../stores/bracket';
import { usePlayersStore } from '../../stores/players';
import { useScoreboardStore } from '../../stores/scoreboard';
import { useShortcutSettingsStore } from '../../stores/shortcut-settings';
import {
  formatSideSlotTag,
  getSideMatchProgress,
  getSidePlayerNumbers,
} from '../../util/scoreboard-banner';
import { TOUR_DEMO_SCOREBOARD } from '../../util/tour-demo-data';
import KeycapHint from '../common/KeycapHint.vue';
import CharacterSlotSelect from './CharacterSlotSelect.vue';
import PlayerIdentityFields from './PlayerIdentityFields.vue';

defineOptions({ name: 'PlayerSidePanel' });

interface Props {
  side: 'left' | 'right';
}

const props = defineProps<Props>();

const bracketStore = useBracketStore();
const playersStore = usePlayersStore();
const scoreboardStore = useScoreboardStore();
const shortcutSettingsStore = useShortcutSettingsStore();
const ux = useDashboardUi();
const demoAssets = useTourDemoAssets();

const isLeft = computed(() => props.side === 'left');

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
  charactersPerSide,
  supportsDuo,
  hasAssists,
  assistLabel,
  leftSlotOptions,
  rightSlotOptions,
  leftSlotInputs,
  rightSlotInputs,
  leftSlotFilterControls,
  rightSlotFilterControls,
  getSlotSlug,
  getSlotThumb,
  leftAssistOptions,
  rightAssistOptions,
  leftAssistInput,
  rightAssistInput,
  leftAssistThumb,
  rightAssistThumb,
  onLeftAssistFilter,
  onLeftAssistFocus,
  onLeftAssistBlur,
  onRightAssistFilter,
  onRightAssistFocus,
  onRightAssistBlur,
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
      sb.leftSecondaryCharacters.some(Boolean) ||
      sb.leftAssist ||
      sb.leftPartner.playerId ||
      sb.leftPartner.nameOverride ||
      sb.leftPartner.teamOverride ||
      sb.leftPartner.countryOverride ||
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
    sb.rightSecondaryCharacters.some(Boolean) ||
    sb.rightAssist ||
    sb.rightPartner.playerId ||
    sb.rightPartner.nameOverride ||
    sb.rightPartner.teamOverride ||
    sb.rightPartner.countryOverride ||
    sb.rightScore > 0 ||
    sb.rightBracketStatus,
  );
});

const isTourDemo = computed(() => ux.activeTourId.value === 'dashboard' && !hasRealSideData.value);

const isLeftDuoActive = computed(
  () => supportsDuo.value && !isTourDemo.value && scoreboardStore.scoreboard.leftDuoEnabled,
);
const isRightDuoActive = computed(
  () => supportsDuo.value && !isTourDemo.value && scoreboardStore.scoreboard.rightDuoEnabled,
);
const isDuoActive = computed(() => (isLeft.value ? isLeftDuoActive.value : isRightDuoActive.value));

const playerNumbers = computed(() => getSidePlayerNumbers(props.side, isLeftDuoActive.value));
const slotTag = computed(() =>
  formatSideSlotTag(props.side, isLeftDuoActive.value, isRightDuoActive.value),
);

const setDuoMode = (enabled: boolean) => {
  scoreboardStore.setSideDuoEnabled(props.side, enabled);
};

const activeDuoSlot = ref<'primary' | 'partner'>('primary');

watch(isDuoActive, (active) => {
  if (!active) activeDuoSlot.value = 'primary';
});

const primaryTabLabel = computed(() => {
  const sb = scoreboardStore.scoreboard;
  const id = isLeft.value ? sb.leftPlayerId : sb.rightPlayerId;
  const override = isLeft.value ? sb.leftNameOverride : sb.rightNameOverride;
  return (
    override.trim() ||
    playersStore.players[id]?.gamertag ||
    t('scoreboardPlayerSlotLabel', { slot: String(playerNumbers.value.primary) })
  );
});

const partnerTabLabel = computed(() => {
  const sb = scoreboardStore.scoreboard;
  const partner = isLeft.value ? sb.leftPartner : sb.rightPartner;
  return (
    partner.nameOverride.trim() ||
    playersStore.players[partner.playerId]?.gamertag ||
    t('scoreboardPlayerSlotLabel', { slot: String(playerNumbers.value.secondary) })
  );
});

const activeDuoCharIndex = computed(() => (activeDuoSlot.value === 'primary' ? 0 : 1));
const showActiveDuoCharacter = computed(
  () => activeDuoSlot.value === 'primary' || characterSlotCount.value >= 2,
);

const characterSlotCount = computed(() => (isTourDemo.value ? 1 : charactersPerSide.value));

const characterSlotIndices = computed(() =>
  Array.from({ length: characterSlotCount.value }, (_, index) => index),
);

const extraDuoCharacterIndices = computed(() =>
  characterSlotCount.value > 2
    ? Array.from({ length: characterSlotCount.value - 2 }, (_, idx) => idx + 2)
    : [],
);

const slotOptionsList = computed(() => (isLeft.value ? leftSlotOptions : rightSlotOptions));
const slotInputsList = computed(() => (isLeft.value ? leftSlotInputs : rightSlotInputs));
const slotFilterControls = computed(() =>
  isLeft.value ? leftSlotFilterControls : rightSlotFilterControls,
);

const getCharacterModel = (index: number): string => {
  if (isTourDemo.value && index === 0) {
    return isLeft.value
      ? demoAssets.leftCharacterLabel.value
      : demoAssets.rightCharacterLabel.value;
  }
  return getSlotSlug(props.side, index);
};

const getCharacterInput = (index: number): string => {
  if (isTourDemo.value && index === 0) {
    return isLeft.value
      ? demoAssets.leftCharacterLabel.value
      : demoAssets.rightCharacterLabel.value;
  }
  return slotInputsList.value[index]?.value ?? '';
};

const setCharacterInput = (index: number, val: string) => {
  const target = slotInputsList.value[index];
  if (target) target.value = val;
};

const setCharacterModel = (index: number, val: string) => {
  scoreboardStore.updateCharacterAt(props.side, index, val);
};

const getCharacterThumb = (index: number): string => {
  if (isTourDemo.value && index === 0) {
    return isLeft.value
      ? demoAssets.leftCharacterThumb.value
      : demoAssets.rightCharacterThumb.value;
  }
  return getSlotThumb(props.side, index);
};

const getCharacterFieldLabel = (index: number): string =>
  characterSlotCount.value > 1
    ? t('scoreboardCharacterSlotLabel', { index: index + 1 })
    : t('scoreboardLabelCharacter');

const assistOptions = computed(() =>
  isLeft.value ? leftAssistOptions.value : rightAssistOptions.value,
);

const assistInputValue = computed({
  get: () => (isLeft.value ? leftAssistInput.value : rightAssistInput.value),
  set: (v) => {
    if (isLeft.value) leftAssistInput.value = v;
    else rightAssistInput.value = v;
  },
});

const assistThumb = computed(() => (isLeft.value ? leftAssistThumb.value : rightAssistThumb.value));
const onAssistFilter = computed(() => (isLeft.value ? onLeftAssistFilter : onRightAssistFilter));
const onAssistFocus = computed(() => (isLeft.value ? onLeftAssistFocus : onRightAssistFocus));
const onAssistBlur = computed(() => (isLeft.value ? onLeftAssistBlur : onRightAssistBlur));

const assistModel = computed({
  get: () =>
    isLeft.value ? scoreboardStore.scoreboard.leftAssist : scoreboardStore.scoreboard.rightAssist,
  set: (v) => scoreboardStore.updateAssist(props.side, v),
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

const adjustScore = (delta: number) => {
  if (isLeft.value) {
    if (delta > 0) scoreboardStore.incrementLeftScore();
    else scoreboardStore.decrementLeftScore();
  } else {
    if (delta > 0) scoreboardStore.incrementRightScore();
    else scoreboardStore.decrementRightScore();
  }
};
</script>

<template>
  <div class="player-deck" :class="`player-deck--${side}`">
    <div class="player-deck__header">
      <div class="player-deck__identity">
        <span class="player-deck__slot-badge">{{ slotTag }}</span>
        <span class="player-deck__title">{{ sideLabel }}</span>
      </div>

      <div class="player-deck__header-actions">
        <div
          v-if="supportsDuo && !isTourDemo"
          class="player-deck__duo-toggle"
          role="group"
          :aria-label="t('scoreboardDuoModeTooltip')"
        >
          <button
            type="button"
            class="player-deck__duo-btn"
            :class="{ 'is-active': !isDuoActive }"
            :aria-pressed="!isDuoActive"
            @click="setDuoMode(false)"
          >
            1P
          </button>
          <button
            type="button"
            class="player-deck__duo-btn"
            :class="{ 'is-active': isDuoActive }"
            :aria-pressed="isDuoActive"
            @click="setDuoMode(true)"
          >
            2P
          </button>
          <QTooltip class="glass-tooltip" anchor="top middle" self="bottom middle" :offset="[0, 6]">
            {{ t('scoreboardDuoModeTooltip') }}
          </QTooltip>
        </div>

        <QBtn
          v-if="characterSlotCount >= 2 && !isTourDemo"
          flat
          round
          dense
          size="xs"
          icon="swap_vert"
          color="grey-5"
          class="subtle-action-btn player-deck__clear-btn"
          :aria-label="t('scoreboardSwapOrderTooltip')"
          @click="scoreboardStore.swapSideSlots(side)"
        >
          <QTooltip class="glass-tooltip" anchor="top middle" self="bottom middle" :offset="[0, 6]">
            {{ t('scoreboardSwapOrderTooltip') }}
          </QTooltip>
        </QBtn>

        <QBtn
          v-if="hasRealSideData"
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
    </div>

    <div class="player-deck__fields">
      <PlayerIdentityFields
        v-if="!isDuoActive"
        :side="side"
        player-slot="primary"
        :is-tour-demo="isTourDemo"
      >
        <template #after-fields>
          <CharacterSlotSelect
            v-for="slotIdx in characterSlotIndices"
            :key="`char-slot-${slotIdx}`"
            :side="side"
            :label="getCharacterFieldLabel(slotIdx)"
            :hint="t('scoreboardCharacterHint')"
            :model-value="getCharacterModel(slotIdx)"
            :input-value="getCharacterInput(slotIdx)"
            :options="slotOptionsList[slotIdx]?.value ?? []"
            :thumb="getCharacterThumb(slotIdx)"
            :disable="!scoreboardStore.scoreboard.game && !isTourDemo"
            @filter="slotFilterControls[slotIdx]!.onFilter"
            @focus="slotFilterControls[slotIdx]!.onFocus"
            @blur="slotFilterControls[slotIdx]!.onBlur"
            @update:input-value="setCharacterInput(slotIdx, $event)"
            @update:model-value="setCharacterModel(slotIdx, $event)"
          />
        </template>
      </PlayerIdentityFields>

      <template v-else>
        <div class="player-deck__duo-tabs" role="tablist">
          <button
            type="button"
            role="tab"
            class="player-deck__duo-tab"
            :class="{ 'is-active': activeDuoSlot === 'primary' }"
            :aria-selected="activeDuoSlot === 'primary'"
            @click="activeDuoSlot = 'primary'"
          >
            <span class="player-deck__duo-tag">P{{ playerNumbers.primary }}</span>
            <img
              v-if="getCharacterThumb(0)"
              :src="getCharacterThumb(0)"
              alt=""
              decoding="async"
              class="player-deck__duo-thumb"
            />
            <span class="player-deck__duo-tab-name ellipsis">{{ primaryTabLabel }}</span>
          </button>

          <button
            type="button"
            role="tab"
            class="player-deck__duo-tab"
            :class="{ 'is-active': activeDuoSlot === 'partner' }"
            :aria-selected="activeDuoSlot === 'partner'"
            @click="activeDuoSlot = 'partner'"
          >
            <span class="player-deck__duo-tag">P{{ playerNumbers.secondary }}</span>
            <img
              v-if="characterSlotCount >= 2 && getCharacterThumb(1)"
              :src="getCharacterThumb(1)"
              alt=""
              decoding="async"
              class="player-deck__duo-thumb"
            />
            <span class="player-deck__duo-tab-name ellipsis">{{ partnerTabLabel }}</span>
          </button>
        </div>

        <PlayerIdentityFields :key="activeDuoSlot" :side="side" :player-slot="activeDuoSlot">
          <template #after-fields>
            <CharacterSlotSelect
              v-if="showActiveDuoCharacter"
              :side="side"
              :label="getCharacterFieldLabel(activeDuoCharIndex)"
              :hint="t('scoreboardCharacterHint')"
              :model-value="getCharacterModel(activeDuoCharIndex)"
              :input-value="getCharacterInput(activeDuoCharIndex)"
              :options="slotOptionsList[activeDuoCharIndex]?.value ?? []"
              :thumb="getCharacterThumb(activeDuoCharIndex)"
              :disable="!scoreboardStore.scoreboard.game"
              @filter="slotFilterControls[activeDuoCharIndex]!.onFilter"
              @focus="slotFilterControls[activeDuoCharIndex]!.onFocus"
              @blur="slotFilterControls[activeDuoCharIndex]!.onBlur"
              @update:input-value="setCharacterInput(activeDuoCharIndex, $event)"
              @update:model-value="setCharacterModel(activeDuoCharIndex, $event)"
            />
          </template>
        </PlayerIdentityFields>

        <CharacterSlotSelect
          v-for="slotIdx in extraDuoCharacterIndices"
          :key="`extra-char-slot-${slotIdx}`"
          :side="side"
          :label="getCharacterFieldLabel(slotIdx)"
          :hint="t('scoreboardCharacterHint')"
          :model-value="getCharacterModel(slotIdx)"
          :input-value="getCharacterInput(slotIdx)"
          :options="slotOptionsList[slotIdx]?.value ?? []"
          :thumb="getCharacterThumb(slotIdx)"
          :disable="!scoreboardStore.scoreboard.game"
          @filter="slotFilterControls[slotIdx]!.onFilter"
          @focus="slotFilterControls[slotIdx]!.onFocus"
          @blur="slotFilterControls[slotIdx]!.onBlur"
          @update:input-value="setCharacterInput(slotIdx, $event)"
          @update:model-value="setCharacterModel(slotIdx, $event)"
        />
      </template>

      <CharacterSlotSelect
        v-if="hasAssists && !isTourDemo"
        :side="side"
        :label="assistLabel.singular"
        :hint="t('scoreboardAssistHint', { role: assistLabel.singular })"
        :model-value="assistModel"
        :input-value="assistInputValue"
        :options="assistOptions"
        :thumb="assistThumb"
        :disable="!scoreboardStore.scoreboard.game"
        variant="assist"
        empty-icon="group_add"
        @filter="onAssistFilter"
        @focus="onAssistFocus"
        @blur="onAssistBlur"
        @update:input-value="assistInputValue = $event"
        @update:model-value="assistModel = $event"
      />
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
          <QIcon name="add" size="20px" />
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

    .player-deck__header,
    .player-deck__identity,
    .player-deck__header-actions {
      flex-direction: row-reverse;
    }

    .player-deck__title {
      text-align: right;
    }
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

.player-deck__header-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}

.player-deck__duo-toggle {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 2px;
  border-radius: 6px;
  background: rgba(0, 0, 0, 0.28);
  border: 1px solid var(--border-subtle);
}

.player-deck__duo-btn {
  height: 20px;
  padding: 0 7px;
  border-radius: 4px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-muted);
  font-family: var(--font-mono);
  font-size: 0.65rem;
  font-weight: 700;
  cursor: pointer;
  transition:
    background-color 0.14s ease,
    color 0.14s ease,
    border-color 0.14s ease;

  &:hover:not(.is-active) {
    color: var(--text-base);
    background: rgba(255, 255, 255, 0.05);
  }

  &.is-active {
    color: var(--side-accent);
    background: color-mix(in srgb, var(--side-accent) 18%, transparent);
    border-color: color-mix(in srgb, var(--side-accent) 44%, transparent);
  }
}

.player-deck__duo-tabs {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 6px;
  padding: 3px;
  border-radius: 9px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
}

.player-deck__duo-tab {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  height: 32px;
  padding: 0 8px;
  border-radius: 6px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-muted);
  cursor: pointer;
  transition:
    background-color 0.14s ease,
    border-color 0.14s ease,
    color 0.14s ease;

  &:hover:not(.is-active) {
    color: var(--text-base);
    background: rgba(255, 255, 255, 0.05);
  }

  &.is-active {
    color: var(--text-base);
    background: color-mix(in srgb, var(--side-accent) 16%, rgba(255, 255, 255, 0.04));
    border-color: color-mix(in srgb, var(--side-accent) 44%, transparent);
  }
}

.player-deck__duo-tag {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 17px;
  padding: 0 5px;
  border-radius: 4px;
  font-family: var(--font-mono);
  font-size: 0.62rem;
  font-weight: 800;
  color: var(--side-accent);
  background: color-mix(in srgb, var(--side-accent) 14%, transparent);
  border: 1px solid color-mix(in srgb, var(--side-accent) 36%, transparent);
  flex-shrink: 0;
}

.player-deck__duo-thumb {
  width: 20px;
  height: 20px;
  border-radius: 4px;
  object-fit: cover;
  object-position: top center;
  border: 1px solid var(--border-subtle);
  flex-shrink: 0;
}

.player-deck__duo-tab-name {
  font-size: 0.78rem;
  font-weight: 600;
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

.player-deck__score-dock {
  display: grid;
  grid-template-columns: 72px minmax(0, 1fr) 72px;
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
</style>
