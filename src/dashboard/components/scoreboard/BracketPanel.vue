<script setup lang="ts">
import { computed, inject, onMounted, ref, watch } from 'vue';
import { installedPacksRevision } from '@/bridge/characters';
import { getGameFormatByGame } from '@/shared/characters';
import { LS_KEYS } from '@/shared/constants';
import { readStorage, writeStorage } from '@/shared/storage';
import { CHARACTER_GAME_KEY } from '../../composables/useCharacterGame';
import { useDashboardUi } from '../../composables/useDashboardUi';
import { t } from '../../i18n';
import { useScoreboardStore } from '../../stores/scoreboard';
import {
  composeBracketRound,
  parseBracketRound,
  type BracketSideValue,
} from '../../util/bracket-round';
import { detectGrandFinalStage } from '../../util/match-format';
import { formatSideSlotTag } from '../../util/scoreboard-banner';
import { TOUR_DEMO_BRACKET } from '../../util/tour-demo-data';

defineOptions({ name: 'BracketPanel' });

const scoreboardStore = useScoreboardStore();
const ux = useDashboardUi();
const characterGame = inject(CHARACTER_GAME_KEY, null);

const supportsDuo = computed(() => {
  if (characterGame) return characterGame.supportsDuo.value;
  void installedPacksRevision.value;
  return getGameFormatByGame(scoreboardStore.scoreboard.game).maxPlayersPerSide > 1;
});

const leftDuoActive = computed(
  () => supportsDuo.value && scoreboardStore.scoreboard.leftDuoEnabled,
);
const rightDuoActive = computed(
  () => supportsDuo.value && scoreboardStore.scoreboard.rightDuoEnabled,
);

const leftGfLabel = computed(
  () => `${formatSideSlotTag('left', leftDuoActive.value, rightDuoActive.value)} (W)`,
);
const rightGfLabel = computed(
  () => `${formatSideSlotTag('right', leftDuoActive.value, rightDuoActive.value)} (W)`,
);

const stageOptions = computed(() => [
  { label: t('bracketStageNone'), value: '' },
  { label: t('bracketStagePools'), value: 'Pools' },
  { label: t('bracketStageRound1'), value: 'Round 1' },
  { label: t('bracketStageRound2'), value: 'Round 2' },
  { label: t('bracketStageRound3'), value: 'Round 3' },
  { label: t('bracketStageRound4'), value: 'Round 4' },
  { label: t('bracketStageRound5'), value: 'Round 5' },
  { label: t('bracketStageRound6'), value: 'Round 6' },
  { label: t('bracketStageQuarterFinals'), value: 'Quarter-Finals' },
  { label: t('bracketStageSemiFinals'), value: 'Semi-Finals' },
  { label: t('bracketStageFinal'), value: 'Final' },
  { label: t('bracketStageGrandFinal'), value: 'Grand Final' },
  { label: t('bracketStageGrandFinalReset'), value: 'Grand Final Reset' },
]);

const bracketSideOptions = computed(() => [
  { label: t('bracketSideNone'), value: '' as BracketSideValue, tone: 'neutral' as const },
  {
    label: t('bracketSideWinners'),
    value: 'Winners' as BracketSideValue,
    tone: 'winners' as const,
  },
  { label: t('bracketSideLosers'), value: 'Losers' as BracketSideValue, tone: 'losers' as const },
]);

const quickStagePresets = computed(() => [
  { label: t('bracketStagePools'), value: 'Pools', clearSide: false },
  { label: t('bracketQuickQf'), value: 'Quarter-Finals', clearSide: false },
  { label: t('bracketQuickSf'), value: 'Semi-Finals', clearSide: false },
  { label: t('bracketStageFinal'), value: 'Final', clearSide: false },
  { label: t('bracketQuickGf'), value: 'Grand Final', clearSide: true },
  { label: t('bracketQuickGfReset'), value: 'Grand Final Reset', clearSide: true },
]);

const stage = ref('');
const bracketSide = ref<BracketSideValue>('');
const customText = ref(readStorage(LS_KEYS.BRACKET_PANEL_CUSTOM_TEXT) || '');
const hasChanges = ref(false);

const syncFromScoreboardRound = (rawRound: string) => {
  const parsed = parseBracketRound(rawRound);
  bracketSide.value = parsed.bracketSide;
  stage.value = parsed.stage;
  customText.value = parsed.customText;
};

const localRound = computed(() =>
  composeBracketRound(bracketSide.value, stage.value, customText.value),
);

const isTourDemo = computed(
  () =>
    ux.activeTourId.value === 'dashboard' &&
    !scoreboardStore.scoreboard.round.trim() &&
    !bracketSide.value &&
    !stage.value &&
    !customText.value.trim(),
);

const displayedBracketSide = computed<BracketSideValue>(() =>
  isTourDemo.value ? TOUR_DEMO_BRACKET.side : bracketSide.value,
);

const displayedStage = computed(() => (isTourDemo.value ? TOUR_DEMO_BRACKET.stage : stage.value));

const liveRoundLabel = computed(() =>
  isTourDemo.value ? TOUR_DEMO_BRACKET.round : scoreboardStore.scoreboard.round.trim(),
);

const applyRound = () => {
  if (!hasChanges.value) {
    return;
  }
  const next = localRound.value;
  if (scoreboardStore.scoreboard.round.trim() !== next) {
    scoreboardStore.updateRound(next);
  }
};

watch([stage, bracketSide, customText], applyRound);

watch(customText, (value) => {
  writeStorage(LS_KEYS.BRACKET_PANEL_CUSTOM_TEXT, value);
});

watch(
  () => scoreboardStore.scoreboard.round,
  (newRound) => {
    if (newRound.trim() !== localRound.value) {
      syncFromScoreboardRound(newRound);
    }
  },
);

onMounted(() => {
  syncFromScoreboardRound(scoreboardStore.scoreboard.round);
  hasChanges.value = true;
});

const isGrandFinals = computed(
  () => detectGrandFinalStage(scoreboardStore.scoreboard.round).isGrandFinal,
);

const canResetBracket = computed(() =>
  Boolean(
    customText.value.trim() ||
    bracketSide.value ||
    stage.value ||
    scoreboardStore.scoreboard.round.trim() ||
    scoreboardStore.scoreboard.leftBracketStatus ||
    scoreboardStore.scoreboard.rightBracketStatus,
  ),
);

const selectBracketSide = (value: BracketSideValue) => {
  customText.value = '';
  bracketSide.value = value;
};

const selectQuickStage = (preset: { value: string; clearSide: boolean }) => {
  customText.value = '';
  if (preset.clearSide) {
    bracketSide.value = '';
  }
  stage.value = stage.value === preset.value ? '' : preset.value;
};

const resetBracketRound = () => {
  customText.value = '';
  bracketSide.value = '';
  stage.value = '';
  scoreboardStore.updateRound('');
  scoreboardStore.clearBracketStatus();
};
</script>

<template>
  <div class="bracket-deck">
    <div class="bracket-deck__header">
      <span class="bracket-deck__title">{{ t('bracketPanelTitle') }}</span>

      <div class="bracket-deck__header-right">
        <span
          v-if="liveRoundLabel"
          class="app-chip app-chip--primary bracket-deck__preview ellipsis"
          :title="liveRoundLabel"
        >
          {{ liveRoundLabel }}
        </span>
        <QBtn
          v-if="canResetBracket"
          flat
          round
          dense
          size="xs"
          icon="restart_alt"
          color="grey-5"
          class="subtle-action-btn"
          :aria-label="t('bracketClearRound')"
          @click="resetBracketRound"
        >
          <QTooltip class="glass-tooltip">
            {{ t('bracketClearRound') }}
          </QTooltip>
        </QBtn>
      </div>
    </div>

    <div class="bracket-deck__body">
      <div class="bracket-side-segmented">
        <button
          v-for="opt in bracketSideOptions"
          :key="opt.value || 'none'"
          type="button"
          class="bracket-side-segmented__btn"
          :class="[
            `is-tone-${opt.tone}`,
            { 'is-active': !customText.trim() && displayedBracketSide === opt.value },
          ]"
          @click="selectBracketSide(opt.value)"
        >
          {{ opt.label }}
        </button>
      </div>

      <QSelect
        :model-value="displayedStage"
        :options="stageOptions"
        dense
        options-dense
        outlined
        emit-value
        map-options
        option-value="value"
        option-label="label"
        :placeholder="t('bracketStagePlaceholder')"
        color="primary"
        popup-content-class="glass-panel glass-dropdown"
        class="desk-field desk-field--compact"
        @update:model-value="
          stage = String($event ?? '');
          customText = '';
        "
      >
        <template #prepend>
          <QIcon name="account_tree" size="16px" />
        </template>
      </QSelect>

      <div class="bracket-quick-stages">
        <button
          v-for="preset in quickStagePresets"
          :key="preset.value"
          type="button"
          class="bracket-quick-chip"
          :class="{ 'is-active': !customText.trim() && displayedStage === preset.value }"
          @click="selectQuickStage(preset)"
        >
          {{ preset.label }}
        </button>
      </div>

      <Transition name="fade-slide">
        <div v-if="isGrandFinals" class="gf-advantage-strip">
          <span class="gf-advantage-strip__label">{{ t('bracketGfAdvantageLabel') }}</span>
          <div class="gf-advantage-strip__btns">
            <button
              type="button"
              class="gf-advantage-btn gf-advantage-btn--left"
              :class="{ 'is-active': scoreboardStore.scoreboard.leftBracketStatus === 'W' }"
              @click="scoreboardStore.setGrandFinalsAdvantage('left')"
            >
              <span>{{ leftGfLabel }}</span>
              <QTooltip class="glass-tooltip">
                {{ t('activeMatchLeft') }} · {{ t('bannerWinnersBadgeTooltip') }}
              </QTooltip>
            </button>
            <button
              type="button"
              class="gf-advantage-btn gf-advantage-btn--right"
              :class="{ 'is-active': scoreboardStore.scoreboard.rightBracketStatus === 'W' }"
              @click="scoreboardStore.setGrandFinalsAdvantage('right')"
            >
              <span>{{ rightGfLabel }}</span>
              <QTooltip class="glass-tooltip">
                {{ t('activeMatchRight') }} · {{ t('bannerWinnersBadgeTooltip') }}
              </QTooltip>
            </button>
          </div>
        </div>
      </Transition>

      <QInput
        v-model="customText"
        :placeholder="t('bracketCustomPlaceholder')"
        dense
        outlined
        clearable
        clear-value=""
        debounce="300"
        color="primary"
        class="desk-field desk-field--compact"
      >
        <template #prepend>
          <QIcon name="edit_note" size="17px" />
        </template>
      </QInput>
    </div>
  </div>
</template>

<style scoped lang="scss">
.bracket-deck {
  display: flex;
  flex-direction: column;
  gap: 12px;
  height: 100%;
}

.bracket-deck__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.bracket-deck__title {
  font-size: 0.88rem;
  font-weight: 600;
  color: var(--text-base);
  letter-spacing: 0.01em;
  flex-shrink: 0;
}

.bracket-deck__header-right {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.bracket-deck__preview {
  max-width: 170px;
  font-size: 0.68rem;
}

.bracket-deck__body {
  display: flex;
  flex-direction: column;
  gap: 9px;
  flex: 1;
}

.bracket-side-segmented {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 4px;
  padding: 4px;
  border-radius: 9px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
}

.bracket-side-segmented__btn {
  height: 28px;
  padding: 0 8px;
  border-radius: 6px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-muted);
  font-size: 0.74rem;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition:
    background-color 0.16s ease,
    color 0.16s ease,
    border-color 0.16s ease;

  &:hover:not(.is-active) {
    background: rgba(255, 255, 255, 0.05);
    color: var(--text-base);
  }

  &.is-active.is-tone-neutral {
    background: rgba(255, 255, 255, 0.09);
    color: var(--text-base);
    border-color: var(--border-medium);
  }

  &.is-active.is-tone-winners {
    background: rgba(76, 175, 80, 0.18);
    color: #81c784;
    border-color: rgba(76, 175, 80, 0.45);
  }

  &.is-active.is-tone-losers {
    background: rgba(255, 193, 7, 0.16);
    color: #ffd54f;
    border-color: rgba(255, 193, 7, 0.45);
  }
}

.bracket-quick-stages {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}

.bracket-quick-chip {
  height: 24px;
  padding: 0 8px;
  border-radius: 6px;
  border: 1px solid var(--border-subtle);
  background: rgba(255, 255, 255, 0.025);
  color: var(--text-muted);
  font-size: 0.7rem;
  font-weight: 600;
  cursor: pointer;
  transition:
    background-color 0.15s ease,
    border-color 0.15s ease,
    color 0.15s ease;

  &:hover:not(.is-active) {
    border-color: var(--border-medium);
    background: rgba(255, 255, 255, 0.06);
    color: var(--text-base);
  }

  &.is-active {
    background: var(--bg-primary-transparent);
    border-color: rgba(230, 107, 60, 0.48);
    color: var(--q-primary);
  }
}

.gf-advantage-strip {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 6px 8px;
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
}

.gf-advantage-strip__label {
  font-size: 0.7rem;
  font-weight: 600;
  color: var(--text-muted);
  white-space: nowrap;
}

.gf-advantage-strip__btns {
  display: flex;
  align-items: center;
  gap: 6px;
}

.gf-advantage-btn {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 26px;
  padding: 0 9px;
  border-radius: 6px;
  border: 1px solid var(--border-subtle);
  background: rgba(255, 255, 255, 0.03);
  color: var(--text-muted);
  font-family: var(--font-mono);
  font-size: 0.7rem;
  font-weight: 700;
  cursor: pointer;
  transition:
    background-color 0.18s ease,
    border-color 0.18s ease,
    color 0.18s ease;

  &--left {
    --gf-side-accent: var(--banner-accent-left, #e66b3c);
  }

  &--right {
    --gf-side-accent: var(--banner-accent-right, #38bdf8);
  }

  &:hover:not(.is-active) {
    border-color: var(--border-medium);
    color: var(--text-base);
  }

  &.is-active {
    background: color-mix(in srgb, var(--gf-side-accent) 20%, transparent);
    border-color: color-mix(in srgb, var(--gf-side-accent) 55%, transparent);
    color: #fff;
  }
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
</style>
