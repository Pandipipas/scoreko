<script setup lang="ts">
import { computed, ref } from 'vue';
import type { BracketSet } from '@/types';
import { formatBracketPlayerName, useCoverMatch } from '../../composables/useMatchCoverage';
import { useBracketStore } from '../../stores/bracket';
import { getIncompleteScoreWarning, resolveMatchFormat } from '../../util/match-format';
import { t } from '../../i18n';

defineOptions({ name: 'MatchReportMenu' });

interface Props {
  match: BracketSet;
  modelValue?: boolean;
  anchor?: string;
  self?: string;
}

const props = withDefaults(defineProps<Props>(), {
  modelValue: undefined,
  anchor: 'top left',
  self: 'top left',
});

const emit = defineEmits<{
  'update:modelValue': [value: boolean];
  hide: [];
}>();

const bracketStore = useBracketStore();
const menuRef = ref<{ hide: () => void } | null>(null);
const matchRef = computed(() => props.match);

const {
  reportData,
  isSubmittingReport,
  openGridReport,
  setGridScore,
  stepGridScore,
  gridWinnerId,
  submitGridReport,
} = useCoverMatch(matchRef);

if (props.modelValue) {
  openGridReport();
}

const matchFormat = computed(() =>
  resolveMatchFormat(props.match, bracketStore.matchFormatPreference),
);

const incompleteWarning = computed(() =>
  getIncompleteScoreWarning(reportData.value.p1Score, reportData.value.p2Score, matchFormat.value),
);

const playerRows = [
  {
    index: 1 as const,
    slot: 'P1',
    getPlayer: () => props.match.player1,
    getScore: () => reportData.value.p1Score,
    fallback: 'P1',
  },
  {
    index: 2 as const,
    slot: 'P2',
    getPlayer: () => props.match.player2,
    getScore: () => reportData.value.p2Score,
    fallback: 'P2',
  },
];

const isDerivedWinner = (playerId?: string | null) =>
  Boolean(playerId && gridWinnerId.value === playerId);

const handleSubmit = () => {
  void submitGridReport(() => menuRef.value?.hide());
};
</script>

<template>
  <QMenu
    ref="menuRef"
    :model-value="modelValue"
    :no-parent-event="modelValue !== undefined"
    :anchor="anchor as never"
    :self="self as never"
    class="report-menu-surface glass-panel"
    @update:model-value="emit('update:modelValue', $event)"
    @before-show="openGridReport"
    @hide="emit('hide')"
  >
    <div class="report-popup">
      <div class="report-popup__accent" aria-hidden="true" />

      <div class="report-popup__header">
        <div class="report-popup__title-col">
          <span class="report-popup__title">{{ t('bracketReportResult') }}</span>
          <span v-if="match.fullRoundText" class="report-popup__round ellipsis">
            {{ match.fullRoundText }}
          </span>
        </div>

        <div class="report-popup__badges">
          <span v-if="matchFormat.isGrandFinal" class="format-chip format-chip--highlight">
            {{
              matchFormat.isGrandFinalReset
                ? t('matchFormatGrandFinalResetBadge')
                : t('matchFormatGrandFinalBadge')
            }}
          </span>
          <span class="format-chip" :class="{ 'format-chip--highlight': matchFormat.bestOf >= 5 }">
            Bo{{ matchFormat.bestOf }} ·
            {{ t('matchFormatFtLabel', { wins: matchFormat.targetWins }) }}
          </span>
        </div>
      </div>

      <div class="report-popup__body">
        <div
          v-for="row in playerRows"
          :key="row.index"
          class="report-player-card"
          :class="{ 'is-winner': isDerivedWinner(row.getPlayer()?.id) }"
        >
          <div class="report-player-card__top">
            <div class="report-player-card__identity">
              <span class="report-player-card__slot">{{ row.slot }}</span>
              <span class="report-player-card__name ellipsis">
                {{ formatBracketPlayerName(row.getPlayer(), row.fallback) }}
              </span>
            </div>

            <button
              type="button"
              class="report-dq-btn"
              :class="{ 'is-dq': row.getScore() === 'DQ' }"
              @click="setGridScore(row.index, row.getScore() === 'DQ' ? 0 : 'DQ')"
            >
              {{ t('activeMatchDq') }}
            </button>
          </div>

          <div class="report-player-card__controls">
            <div class="quick-score-segmented">
              <button
                v-for="s in [0, 1, 2, 3] as const"
                :key="`p${row.index}-${s}`"
                type="button"
                class="quick-score-segmented__btn"
                :class="{ 'is-selected': row.getScore() === s }"
                @click="setGridScore(row.index, s)"
              >
                {{ s }}
              </button>
            </div>

            <div class="score-stepper">
              <QBtn
                flat
                round
                dense
                size="xs"
                icon="remove"
                color="grey-4"
                @click="stepGridScore(row.index, -1)"
              />
              <span class="score-stepper__value" :class="{ 'is-dq': row.getScore() === 'DQ' }">
                {{
                  typeof row.getScore() === 'number'
                    ? row.getScore()
                    : row.getScore() === 'DQ'
                      ? 'DQ'
                      : '-'
                }}
              </span>
              <QBtn
                flat
                round
                dense
                size="xs"
                icon="add"
                color="grey-4"
                @click="stepGridScore(row.index, 1)"
              />
            </div>
          </div>
        </div>

        <div v-if="incompleteWarning" class="incomplete-warning-box">
          <QIcon name="warning_amber" size="15px" color="warning" />
          <span>
            {{
              t('matchFormatIncompleteWarning', {
                bestOf: incompleteWarning.expectedBestOf,
                wins: incompleteWarning.targetWins,
                score: incompleteWarning.reportedScore,
              })
            }}
          </span>
        </div>
      </div>

      <div class="report-popup__footer">
        <QBtn
          v-close-popup
          flat
          dense
          no-caps
          size="sm"
          color="grey-5"
          :label="t('settingsManualCancel')"
          class="subtle-action-btn report-popup__cancel-btn"
        />
        <QBtn
          unelevated
          dense
          no-caps
          size="sm"
          color="primary"
          :label="t('bracketSubmit')"
          class="report-popup__submit-btn"
          :loading="isSubmittingReport"
          :disable="!gridWinnerId || isSubmittingReport"
          @click="handleSubmit"
        />
      </div>
    </div>
  </QMenu>
</template>

<style scoped lang="scss">
.report-popup {
  position: relative;
  width: 340px;
  max-width: 90vw;
  display: flex;
  flex-direction: column;
}

.report-popup__accent {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  height: 2px;
  background: linear-gradient(
    90deg,
    var(--q-primary) 0%,
    rgba(230, 107, 60, 0.2) 70%,
    transparent 100%
  );
  pointer-events: none;
}

.report-popup__header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 10px;
  padding: 12px 14px 10px;
  border-bottom: 1px solid var(--border-subtle);
}

.report-popup__title-col {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.report-popup__title {
  font-size: 0.84rem;
  font-weight: 700;
  color: var(--text-base);
  line-height: 1.2;
}

.report-popup__round {
  font-size: 0.68rem;
  color: var(--text-muted);
}

.report-popup__badges {
  display: flex;
  align-items: center;
  gap: 4px;
  flex-shrink: 0;
}

.format-chip {
  font-family: var(--font-mono);
  font-size: 0.66rem;
  font-weight: 600;
  padding: 2px 6px;
  border-radius: 5px;
  background: rgba(255, 255, 255, 0.04);
  color: var(--text-muted);
  border: 1px solid var(--border-subtle);

  &--highlight {
    background: var(--bg-primary-transparent);
    color: var(--q-primary);
    border-color: rgba(230, 107, 60, 0.4);
  }
}

.report-popup__body {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 12px 14px;
}

.report-player-card {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 9px 10px;
  border-radius: 9px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
  transition: border-color 0.18s ease;

  &.is-winner {
    border-color: rgba(76, 175, 80, 0.48);
    background: rgba(76, 175, 80, 0.06);
  }
}

.report-player-card__top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.report-player-card__identity {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.report-player-card__slot {
  font-family: var(--font-mono);
  font-size: 0.64rem;
  font-weight: 800;
  padding: 1px 5px;
  border-radius: 4px;
  color: var(--text-muted);
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid var(--border-subtle);
  flex-shrink: 0;

  .is-winner & {
    color: #81c784;
    background: rgba(76, 175, 80, 0.16);
    border-color: rgba(76, 175, 80, 0.42);
  }
}

.report-player-card__name {
  font-size: 0.82rem;
  font-weight: 600;
  color: var(--text-base);
}

.report-dq-btn {
  height: 22px;
  padding: 0 7px;
  border-radius: 5px;
  border: 1px solid var(--border-subtle);
  background: rgba(255, 255, 255, 0.03);
  color: var(--text-muted);
  font-family: var(--font-mono);
  font-size: 0.66rem;
  font-weight: 700;
  cursor: pointer;
  flex-shrink: 0;
  transition:
    background-color 0.15s ease,
    border-color 0.15s ease,
    color 0.15s ease;

  &:hover:not(.is-dq) {
    border-color: var(--border-medium);
    color: var(--text-base);
  }

  &.is-dq {
    background: rgba(255, 82, 82, 0.16);
    border-color: rgba(255, 82, 82, 0.5);
    color: #ff8a80;
  }
}

.report-player-card__controls {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.quick-score-segmented {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 3px;
  padding: 3px;
  border-radius: 7px;
  background: rgba(255, 255, 255, 0.03);
  border: 1px solid var(--border-subtle);
  flex: 1;
}

.quick-score-segmented__btn {
  height: 26px;
  border-radius: 5px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-muted);
  font-family: var(--font-mono);
  font-size: 0.76rem;
  font-weight: 700;
  cursor: pointer;
  transition:
    background-color 0.14s ease,
    color 0.14s ease,
    border-color 0.14s ease;

  &:hover:not(.is-selected) {
    background: rgba(255, 255, 255, 0.06);
    color: var(--text-base);
  }

  &.is-selected {
    background: var(--bg-primary-transparent);
    border-color: rgba(230, 107, 60, 0.48);
    color: var(--q-primary);
  }
}

.score-stepper {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  height: 34px;
  padding: 0 3px;
  border-radius: 7px;
  background: rgba(255, 255, 255, 0.03);
  border: 1px solid var(--border-subtle);
  flex-shrink: 0;
}

.score-stepper__value {
  min-width: 24px;
  text-align: center;
  font-family: var(--font-mono);
  font-size: 0.8rem;
  font-weight: 700;
  color: var(--text-base);

  &.is-dq {
    color: #ff8a80;
    font-size: 0.7rem;
  }
}

.incomplete-warning-box {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  padding: 7px 9px;
  border-radius: 7px;
  background: rgba(255, 193, 7, 0.12);
  border: 1px solid rgba(255, 193, 7, 0.35);
  color: var(--q-warning);
  font-size: 0.72rem;
  line-height: 1.35;
}

.report-popup__footer {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 6px;
  padding: 9px 14px;
  background: rgba(0, 0, 0, 0.22);
  border-top: 1px solid var(--border-subtle);
}

.report-popup__cancel-btn {
  border-radius: 7px;
  padding: 3px 10px;
}

.report-popup__submit-btn {
  border-radius: 7px;
  padding: 3px 14px;
  font-weight: 600;
}
</style>
