<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from 'vue';
import { useBracketStore } from '../../stores/bracket';
import { usePlayersStore } from '../../stores/players';
import { useScoreboardStore } from '../../stores/scoreboard';
import { useShortcutSettingsStore } from '../../stores/shortcut-settings';
import { useNotify } from '../../composables/useNotify';
import {
  buildMatchReport,
  formatBracketPlayerName,
  isPlayer1OnLeft as checkPlayer1OnLeft,
  streamQueueSetToBracketSet,
  useMatchCoverage,
  type ReportScoreValue,
} from '../../composables/useMatchCoverage';
import { getIncompleteScoreWarning } from '../../util/match-format';
import { resolveSidePartnerIdentity } from '../../util/scoreboard-banner';
import { t } from '../../i18n';
import KeycapHint from '../common/KeycapHint.vue';

defineOptions({ name: 'ActiveMatchBanner' });

const bracketStore = useBracketStore();
const playersStore = usePlayersStore();
const scoreboardStore = useScoreboardStore();
const shortcutSettingsStore = useShortcutSettingsStore();
const { notifyInfo, notifyError } = useNotify();
const { coverMatchSet } = useMatchCoverage();

const leftDisplayName = computed(() => {
  const sb = scoreboardStore.scoreboard;
  const primary = sb.leftNameOverride || playersStore.players[sb.leftPlayerId]?.gamertag || '';
  const partner = sb.leftDuoEnabled
    ? resolveSidePartnerIdentity(sb.leftPartner, playersStore.players).name
    : '';
  return formatBracketPlayerName(
    { gamertag: primary, partner: partner ? { gamertag: partner } : null },
    '',
  );
});

const rightDisplayName = computed(() => {
  const sb = scoreboardStore.scoreboard;
  const primary = sb.rightNameOverride || playersStore.players[sb.rightPlayerId]?.gamertag || '';
  const partner = sb.rightDuoEnabled
    ? resolveSidePartnerIdentity(sb.rightPartner, playersStore.players).name
    : '';
  return formatBracketPlayerName(
    { gamertag: primary, partner: partner ? { gamertag: partner } : null },
    '',
  );
});

const activeMatch = computed(() => bracketStore.activeMatch);

const activeStationInfo = computed(() =>
  activeMatch.value ? bracketStore.getMatchStationAndStream(activeMatch.value) : {},
);

const nowTimestamp = ref(Date.now());
let timerIntervalId: ReturnType<typeof setInterval> | null = null;

const stopTimerLoop = () => {
  if (timerIntervalId !== null) {
    clearInterval(timerIntervalId);
    timerIntervalId = null;
  }
};

watch(
  activeMatch,
  (match) => {
    if (match) {
      nowTimestamp.value = Date.now();
      if (timerIntervalId === null) {
        timerIntervalId = setInterval(() => {
          nowTimestamp.value = Date.now();
        }, 1000);
      }
    } else {
      stopTimerLoop();
    }
  },
  { immediate: true },
);

onUnmounted(stopTimerLoop);

const elapsedSeconds = computed(() => {
  if (!activeMatch.value || !bracketStore.activeMatchStartedAt) return 0;
  return Math.max(0, Math.floor((nowTimestamp.value - bracketStore.activeMatchStartedAt) / 1000));
});

const formattedElapsed = computed(() => {
  const mins = Math.floor(elapsedSeconds.value / 60);
  const secs = elapsedSeconds.value % 60;
  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
});

const isTimerWarning = computed(() => {
  const limit = bracketStore.matchTimerWarningMinutes;
  return limit > 0 && elapsedSeconds.value >= limit * 60;
});

const canMarkInProgress = computed(() => {
  const m = activeMatch.value;
  return Boolean(m && m.state === 'pending' && m.player1?.id && m.player2?.id);
});

const activeFormat = computed(() => bracketStore.activeMatchFormat);

const isGrandFinal = computed(
  () => activeFormat.value.isGrandFinal && !activeFormat.value.isGrandFinalReset,
);

const openReportShortcut = computed(() =>
  shortcutSettingsStore.shortcutsEnabled ? shortcutSettingsStore.shortcuts.openReport : '',
);

const incompleteScoreWarning = computed(() => {
  if (!isConfirmReportOpen.value) return null;
  const match = activeMatch.value;
  if (!match) return null;
  const p1Score: ReportScoreValue = isPlayer1OnLeft.value
    ? leftReportScore.value
    : rightReportScore.value;
  const p2Score: ReportScoreValue = isPlayer1OnLeft.value
    ? rightReportScore.value
    : leftReportScore.value;
  return getIncompleteScoreWarning(p1Score, p2Score, activeFormat.value);
});

const nextStreamQueueMatch = computed(() => {
  if (!isConfirmReportOpen.value) return null;
  const currentId = activeMatch.value?.id;
  for (const item of bracketStore.streamQueue) {
    for (const set of item.sets ?? []) {
      if (set.id && set.id !== currentId && set.player1?.id && set.player2?.id) {
        return streamQueueSetToBracketSet(set, bracketStore.matches);
      }
    }
  }
  return null;
});

const isConfirmReportOpen = ref(false);
const isSubmitting = ref(false);
const isMarkingInProgress = ref(false);

const leftReportScore = ref<number | 'DQ'>(0);
const rightReportScore = ref<number | 'DQ'>(0);

const openReportConfirm = () => {
  leftReportScore.value = scoreboardStore.leftScore;
  rightReportScore.value = scoreboardStore.rightScore;
  isConfirmReportOpen.value = true;
};

watch(activeMatch, (match) => {
  if (!match && isConfirmReportOpen.value) {
    isConfirmReportOpen.value = false;
  }
});

watch(
  [() => bracketStore.reportDialogTrigger, activeMatch],
  ([trigger, match]) => {
    if (trigger > 0 && match && bracketStore.consumePendingActiveMatchReport()) {
      openReportConfirm();
    }
  },
  { immediate: true },
);

const handleGrandFinalReset = () => {
  scoreboardStore.prepareGrandFinalReset();
  notifyInfo(t('activeMatchGrandFinalResetApplied'));
};

const stepSideScore = (side: 'left' | 'right', delta: -1 | 1) => {
  const target = side === 'left' ? leftReportScore : rightReportScore;
  const base = typeof target.value === 'number' ? target.value : 0;
  target.value = Math.min(99, Math.max(0, base + delta));
};

const toggleSideDq = (side: 'left' | 'right') => {
  const target = side === 'left' ? leftReportScore : rightReportScore;
  if (target.value === 'DQ') {
    target.value = side === 'left' ? scoreboardStore.leftScore : scoreboardStore.rightScore;
  } else {
    target.value = 'DQ';
  }
};

const isPlayer1OnLeft = computed(() => {
  const match = activeMatch.value;
  if (!match) return true;
  return checkPlayer1OnLeft(
    match,
    scoreboardStore.scoreboard,
    playersStore.players,
    bracketStore.provider,
  );
});

const reportPayload = computed(() => {
  if (!isConfirmReportOpen.value) return { winnerId: null, scoresCsv: '', isDq: false };
  const match = activeMatch.value;
  if (!match) return { winnerId: null, scoresCsv: '', isDq: false };
  const p1Score: ReportScoreValue = isPlayer1OnLeft.value
    ? leftReportScore.value
    : rightReportScore.value;
  const p2Score: ReportScoreValue = isPlayer1OnLeft.value
    ? rightReportScore.value
    : leftReportScore.value;
  return buildMatchReport(match, p1Score, p2Score, bracketStore.provider);
});

const isTiedNumeric = computed(
  () =>
    typeof leftReportScore.value === 'number' &&
    typeof rightReportScore.value === 'number' &&
    leftReportScore.value === rightReportScore.value,
);

const reportSideRows = computed(() => {
  if (!isConfirmReportOpen.value) return [];
  return [
    {
      side: 'left' as const,
      name: leftDisplayName.value || t('activeMatchLeft'),
      score: leftReportScore.value,
    },
    {
      side: 'right' as const,
      name: rightDisplayName.value || t('activeMatchRight'),
      score: rightReportScore.value,
    },
  ];
});

const handleMarkInProgress = async () => {
  const match = activeMatch.value;
  if (!match) return;
  isMarkingInProgress.value = true;
  try {
    await bracketStore.markMatchInProgress(match.id);
  } finally {
    isMarkingInProgress.value = false;
  }
};

const submitAutoReport = async (afterAction: 'keep' | 'clear' | 'next' = 'keep') => {
  const match = activeMatch.value;
  if (!match) return;

  const { winnerId, scoresCsv, isDq } = reportPayload.value;
  if (!winnerId) {
    notifyError(
      isTiedNumeric.value ? t('activeMatchTiesNotAllowed') : t('bracketWinnerUndetermined'),
    );
    return;
  }

  isSubmitting.value = true;
  try {
    const ok = await bracketStore.reportMatch(winnerId, scoresCsv, match.id, { isDq });
    if (!ok) return;
    isConfirmReportOpen.value = false;
    if (afterAction === 'next' && nextStreamQueueMatch.value) {
      coverMatchSet(nextStreamQueueMatch.value);
    } else if (afterAction === 'clear') {
      bracketStore.setActiveMatch(null);
      scoreboardStore.clearAll();
    } else {
      bracketStore.setActiveMatch(null);
    }
  } finally {
    isSubmitting.value = false;
  }
};

const stopCovering = () => {
  bracketStore.setActiveMatch(null);
};
</script>

<template>
  <Transition name="slide-fade">
    <div v-if="activeMatch" class="active-match-wrap">
      <QCard class="active-bar glass-panel">
        <div class="active-bar__accent" aria-hidden="true" />

        <div class="active-bar__content">
          <div class="active-bar__context">
            <span class="active-bar__round ellipsis" :title="activeMatch.fullRoundText">
              {{ activeMatch.fullRoundText }}
            </span>

            <span v-if="activeFormat.isGrandFinal" class="status-chip status-chip--gf">
              {{
                activeFormat.isGrandFinalReset
                  ? t('matchFormatGrandFinalResetBadge')
                  : t('matchFormatGrandFinalBadge')
              }}
            </span>

            <span
              v-if="activeMatch.state === 'in_progress'"
              class="status-chip status-chip--progress"
            >
              {{ t('bracketStateInProgress') }}
            </span>
            <span
              v-else-if="activeMatch.state === 'pending'"
              class="status-chip status-chip--upcoming"
            >
              {{ t('bracketStateUpcoming') }}
            </span>

            <span v-if="activeStationInfo.stationName" class="status-chip status-chip--station">
              <QIcon name="desktop_windows" size="11px" />
              <span>{{ activeStationInfo.stationName }}</span>
            </span>
          </div>

          <div class="active-bar__matchup">
            <span
              class="active-bar__player ellipsis"
              :title="formatBracketPlayerName(activeMatch.player1)"
            >
              {{ formatBracketPlayerName(activeMatch.player1) }}
            </span>
            <span class="active-bar__vs">{{ t('quickMatchVs') }}</span>
            <span
              class="active-bar__player ellipsis"
              :title="formatBracketPlayerName(activeMatch.player2)"
            >
              {{ formatBracketPlayerName(activeMatch.player2) }}
            </span>
          </div>

          <div class="active-bar__actions">
            <span
              class="status-chip status-chip--timer"
              :class="{ 'status-chip--timer-warn': isTimerWarning }"
            >
              <QIcon name="schedule" size="11px" />
              <span>{{ formattedElapsed }}</span>
              <QTooltip class="glass-tooltip">
                {{
                  isTimerWarning
                    ? t('activeMatchTimerWarningTooltip', {
                        minutes: bracketStore.matchTimerWarningMinutes,
                      })
                    : t('activeMatchTimerTooltip')
                }}
              </QTooltip>
            </span>

            <QBtn
              v-if="canMarkInProgress"
              outline
              color="primary"
              no-caps
              dense
              icon="play_circle"
              :label="t('activeMatchMarkInProgress')"
              size="sm"
              class="subtle-action-btn active-bar__secondary-btn"
              :loading="isMarkingInProgress"
              @click="handleMarkInProgress"
            />

            <QBtn
              v-if="isGrandFinal"
              outline
              color="primary"
              no-caps
              dense
              icon="restart_alt"
              :label="t('activeMatchGrandFinalReset')"
              size="sm"
              class="subtle-action-btn active-bar__secondary-btn"
              @click="handleGrandFinalReset"
            />

            <QBtn
              unelevated
              color="primary"
              no-caps
              size="sm"
              class="active-bar__report-btn"
              @click="openReportConfirm"
            >
              <div class="active-bar__report-inner">
                <QIcon name="emoji_events" size="15px" />
                <span>{{ t('activeMatchReportScore') }}</span>
                <KeycapHint :keys="openReportShortcut" tone="light" />
              </div>
            </QBtn>

            <QBtn
              flat
              round
              dense
              size="xs"
              icon="close"
              color="grey-5"
              class="subtle-action-btn active-bar__close-btn"
              :aria-label="t('activeMatchStopCovering')"
              @click="stopCovering"
            >
              <QTooltip
                class="glass-tooltip"
                anchor="top middle"
                self="bottom middle"
                :offset="[0, 6]"
              >
                {{ t('activeMatchStopCovering') }}
              </QTooltip>
            </QBtn>
          </div>
        </div>
      </QCard>

      <QDialog
        v-model="isConfirmReportOpen"
        :persistent="isSubmitting"
        backdrop-filter="blur(4px) brightness(60%)"
      >
        <QCard class="glass-panel report-dialog">
          <div class="report-dialog__accent" aria-hidden="true" />

          <div class="report-dialog__header">
            <div class="report-dialog__title-group">
              <QIcon name="emoji_events" color="primary" size="20px" />
              <span class="report-dialog__title">{{ t('activeMatchConfirmReport') }}</span>
              <span class="app-chip app-chip--neutral app-chip--mono report-dialog__format">
                Bo{{ activeFormat.bestOf }} ·
                {{ t('matchFormatFtLabel', { wins: activeFormat.targetWins }) }}
              </span>
            </div>

            <QBtn
              v-close-popup
              flat
              round
              dense
              size="sm"
              icon="close"
              color="grey-5"
              class="subtle-action-btn"
              :disable="isSubmitting"
            />
          </div>

          <div class="report-dialog__body">
            <div class="report-dialog__subtitle">
              <span>{{ t('activeMatchConfirmReportQuestion') }}</span>
              <span class="report-dialog__hint">{{ t('activeMatchAdjustScoreHint') }}</span>
            </div>

            <div class="report-sides-grid">
              <div
                v-for="(row, idx) in reportSideRows"
                :key="row.side"
                class="report-side-card"
                :class="`report-side-card--${row.side}`"
              >
                <div class="report-side-card__top">
                  <span class="report-side-card__slot">{{ idx === 0 ? 'P1' : 'P2' }}</span>
                  <span class="report-side-card__name ellipsis" :title="row.name">
                    {{ row.name }}
                  </span>
                  <button
                    type="button"
                    class="dq-toggle-btn"
                    :class="{ 'is-dq': row.score === 'DQ' }"
                    :disabled="isSubmitting"
                    @click="toggleSideDq(row.side)"
                  >
                    {{ t('activeMatchDq') }}
                  </button>
                </div>

                <div class="report-side-card__score-dock">
                  <QBtn
                    outline
                    color="grey-4"
                    icon="remove"
                    class="report-step-btn"
                    :disable="isSubmitting"
                    :aria-label="t('tooltipDecreaseScore')"
                    @click="stepSideScore(row.side, -1)"
                  />
                  <span class="score-readout" :class="{ 'is-dq': row.score === 'DQ' }">
                    {{ row.score }}
                  </span>
                  <QBtn
                    unelevated
                    icon="add"
                    class="report-step-btn report-step-btn--plus"
                    :disable="isSubmitting"
                    :aria-label="t('tooltipIncreaseScore')"
                    @click="stepSideScore(row.side, 1)"
                  />
                </div>
              </div>
            </div>

            <div v-if="isTiedNumeric" class="report-alert report-alert--error">
              <QIcon name="error_outline" size="16px" />
              <span>{{ t('activeMatchTiesNotAllowed') }}</span>
            </div>

            <div v-else-if="incompleteScoreWarning" class="report-alert report-alert--warning">
              <QIcon name="warning_amber" size="16px" />
              <span>
                {{
                  t('matchFormatIncompleteWarning', {
                    bestOf: incompleteScoreWarning.expectedBestOf,
                    wins: incompleteScoreWarning.targetWins,
                    score: incompleteScoreWarning.reportedScore,
                  })
                }}
              </span>
            </div>
          </div>

          <div class="report-dialog__footer">
            <QBtn
              v-close-popup
              flat
              dense
              no-caps
              size="sm"
              color="grey-5"
              :label="t('playersBtnCancel')"
              class="subtle-action-btn report-dialog__btn"
              :disable="isSubmitting"
            />

            <div class="report-dialog__footer-actions">
              <QBtn
                outline
                dense
                no-caps
                size="sm"
                color="grey-4"
                :label="t('activeMatchReportAndClear')"
                class="subtle-action-btn report-dialog__btn"
                :loading="isSubmitting"
                :disable="!reportPayload.winnerId || isSubmitting"
                @click="submitAutoReport('clear')"
              />
              <QBtn
                v-if="nextStreamQueueMatch"
                outline
                dense
                no-caps
                size="sm"
                color="primary"
                icon="skip_next"
                :label="t('activeMatchReportAndNext')"
                class="subtle-action-btn report-dialog__btn"
                :loading="isSubmitting"
                :disable="!reportPayload.winnerId || isSubmitting"
                @click="submitAutoReport('next')"
              >
                <QTooltip class="glass-tooltip">
                  {{ formatBracketPlayerName(nextStreamQueueMatch.player1) }} vs
                  {{ formatBracketPlayerName(nextStreamQueueMatch.player2) }}
                </QTooltip>
              </QBtn>
              <QBtn
                unelevated
                dense
                no-caps
                size="sm"
                :label="t('bracketReportResult')"
                color="primary"
                class="report-dialog__submit-btn"
                :loading="isSubmitting"
                :disable="!reportPayload.winnerId || isSubmitting"
                @click="submitAutoReport('keep')"
              />
            </div>
          </div>
        </QCard>
      </QDialog>
    </div>
  </Transition>
</template>

<style scoped lang="scss">
.active-match-wrap {
  width: 100%;
}

.active-bar {
  position: relative;
  border: 1px solid rgba(76, 175, 80, 0.34) !important;
  box-shadow:
    0 6px 20px rgba(0, 0, 0, 0.24),
    inset 0 1px 0 rgba(76, 175, 80, 0.14) !important;
}

.active-bar__accent {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  height: 2px;
  background: linear-gradient(90deg, transparent 0%, rgba(76, 175, 80, 0.78) 50%, transparent 100%);
  pointer-events: none;
}

.active-bar__content {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
  align-items: center;
  gap: 12px 16px;
  padding: 9px 14px;
}

.active-bar__context {
  display: flex;
  align-items: center;
  gap: 7px;
  min-width: 0;
  flex-wrap: wrap;
}

.active-bar__round {
  font-size: 0.74rem;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: var(--text-base);
}

.active-bar__matchup {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  min-width: 0;
  max-width: 100%;
  padding: 4px 12px;
  border-radius: 7px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
}

.active-bar__player {
  font-size: 0.85rem;
  font-weight: 700;
  color: var(--text-base);
  max-width: 260px;
}

.active-bar__vs {
  font-family: var(--font-mono);
  font-size: 0.66rem;
  font-weight: 800;
  color: var(--q-primary);
  opacity: 0.85;
  flex-shrink: 0;
}

.active-bar__actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
  flex-wrap: wrap;
}

.active-bar__secondary-btn {
  border-radius: 7px;
  padding: 2px 10px;
  font-size: 0.74rem;
}

.active-bar__report-btn {
  border-radius: 7px;
  padding: 4px 12px;
  font-weight: 600;
  box-shadow: 0 3px 10px rgba(230, 107, 60, 0.24);
}

.active-bar__report-inner {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  font-size: 0.78rem;
}

.active-bar__close-btn {
  opacity: 0.65;

  &:hover {
    opacity: 1;
  }
}

@media (max-width: 1024px) {
  .active-bar__content {
    grid-template-columns: 1fr;
    justify-items: center;
    gap: 8px;
  }

  .active-bar__context,
  .active-bar__actions {
    justify-content: center;
  }
}

.status-chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 0.66rem;
  font-weight: 600;
  line-height: 1.2;
  padding: 2px 6px;
  border-radius: 4px;
  white-space: nowrap;

  &--progress {
    background: rgba(255, 193, 7, 0.14);
    color: var(--q-warning);
    border: 1px solid rgba(255, 193, 7, 0.35);
  }

  &--upcoming {
    background: var(--bg-subtle);
    color: var(--text-muted);
    border: 1px solid var(--border-subtle);
  }

  &--station {
    background: var(--bg-subtle);
    color: var(--text-base);
    border: 1px solid var(--border-medium);
  }

  &--timer {
    background: rgba(0, 0, 0, 0.28);
    color: var(--text-muted);
    border: 1px solid var(--border-subtle);
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
  }

  &--timer-warn {
    background: rgba(255, 193, 7, 0.16);
    color: var(--q-warning);
    border-color: rgba(255, 193, 7, 0.45);
  }

  &--gf {
    background: var(--bg-primary-transparent);
    color: var(--q-primary);
    border: 1px solid rgba(230, 107, 60, 0.45);
    font-weight: 700;
  }
}

.report-dialog {
  position: relative;
  width: 540px;
  max-width: 94vw;
  display: flex;
  flex-direction: column;
}

.report-dialog__accent {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  height: 2px;
  background: linear-gradient(
    90deg,
    var(--banner-accent-left, #e66b3c) 0%,
    rgba(255, 255, 255, 0.2) 50%,
    var(--banner-accent-right, #38bdf8) 100%
  );
  pointer-events: none;
}

.report-dialog__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 14px 18px 12px;
  border-bottom: 1px solid var(--border-subtle);
}

.report-dialog__title-group {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.report-dialog__title {
  font-size: 0.96rem;
  font-weight: 700;
  color: var(--text-base);
}

.report-dialog__format {
  font-size: 0.68rem;
  padding: 1px 6px;
}

.report-dialog__body {
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding: 16px 18px;
}

.report-dialog__subtitle {
  display: flex;
  flex-direction: column;
  gap: 2px;
  font-size: 0.86rem;
  color: var(--text-base);
}

.report-dialog__hint {
  font-size: 0.74rem;
  color: var(--text-muted);
}

.report-sides-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
}

.report-side-card {
  --dialog-side-accent: var(--banner-accent-left, #e66b3c);

  position: relative;
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 12px;
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
  overflow: hidden;
  min-width: 0;

  &::before {
    content: '';
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: 2px;
    opacity: 0.85;
  }

  &--left::before {
    background: linear-gradient(90deg, var(--banner-accent-left, #e66b3c) 0%, transparent 90%);
  }

  &--right {
    --dialog-side-accent: var(--banner-accent-right, #38bdf8);

    &::before {
      background: linear-gradient(270deg, var(--banner-accent-right, #38bdf8) 0%, transparent 90%);
    }
  }
}

.report-side-card__top {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.report-side-card__slot {
  font-family: var(--font-mono);
  font-size: 0.64rem;
  font-weight: 800;
  padding: 1px 5px;
  border-radius: 4px;
  color: var(--dialog-side-accent);
  background: color-mix(in srgb, var(--dialog-side-accent) 16%, transparent);
  border: 1px solid color-mix(in srgb, var(--dialog-side-accent) 42%, transparent);
  flex-shrink: 0;
}

.report-side-card__name {
  font-size: 0.86rem;
  font-weight: 700;
  color: var(--text-base);
  flex: 1;
  min-width: 0;
}

.report-side-card__score-dock {
  display: grid;
  grid-template-columns: 36px minmax(0, 1fr) 36px;
  align-items: center;
  gap: 8px;
}

.report-step-btn {
  width: 36px;
  height: 36px;
  min-height: 36px;
  padding: 0;
  border-radius: 8px;
  border-color: var(--border-medium);

  &--plus {
    background: var(--dialog-side-accent);
    color: #0d0f14;

    &:hover {
      filter: brightness(1.08);
    }
  }
}

.score-readout {
  text-align: center;
  font-family: var(--font-mono);
  font-size: 1.55rem;
  font-weight: 700;
  color: var(--text-base);
  font-variant-numeric: tabular-nums;

  &.is-dq {
    color: #ff8a80;
    font-size: 1.15rem;
  }
}

.dq-toggle-btn {
  height: 22px;
  padding: 0 7px;
  border-radius: 5px;
  border: 1px solid var(--border-subtle);
  background: rgba(255, 255, 255, 0.03);
  color: var(--text-muted);
  font-family: var(--font-mono);
  font-size: 0.65rem;
  font-weight: 700;
  cursor: pointer;
  flex-shrink: 0;
  transition: all 0.15s ease;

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

.report-alert {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 8px 10px;
  border-radius: 8px;
  font-size: 0.76rem;

  &--error {
    background: rgba(255, 82, 82, 0.12);
    border: 1px solid rgba(255, 82, 82, 0.35);
    color: #ff8a80;
  }

  &--warning {
    background: rgba(255, 193, 7, 0.12);
    border: 1px solid rgba(255, 193, 7, 0.35);
    color: var(--q-warning);
  }
}

.report-dialog__footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  flex-wrap: wrap;
  padding: 10px 18px;
  background: rgba(0, 0, 0, 0.22);
  border-top: 1px solid var(--border-subtle);
}

.report-dialog__footer-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}

.report-dialog__btn {
  border-radius: 7px;
  padding: 4px 10px;
  font-size: 0.76rem;
}

.report-dialog__submit-btn {
  border-radius: 7px;
  padding: 4px 14px;
  font-size: 0.76rem;
  font-weight: 600;
}

@media (max-width: 520px) {
  .report-sides-grid {
    grid-template-columns: 1fr;
  }
}
</style>
