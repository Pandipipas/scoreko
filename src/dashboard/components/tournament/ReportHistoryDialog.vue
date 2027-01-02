<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import {
  useBracketStore,
  formatReportHistoryScore,
  type ReportHistoryEntry,
} from '../../stores/bracket';
import {
  useMatchCoverage,
  buildMatchReport,
  formatBracketPlayerName,
  type ReportScoreValue,
} from '../../composables/useMatchCoverage';
import { useNotify } from '../../composables/useNotify';
import { t } from '../../i18n';
import type { BracketSet } from '@/types';

defineOptions({ name: 'ReportHistoryDialog' });

const modelValue = defineModel<boolean>({ required: true });

const bracketStore = useBracketStore();
const { coverMatchSet } = useMatchCoverage();
const { notifyInfo, notifyError } = useNotify();

const busyEntryId = ref<string | null>(null);
const editingEntryId = ref<string | null>(null);
const editP1Score = ref<number | 'DQ'>(0);
const editP2Score = ref<number | 'DQ'>(0);
const sourceFilter = ref<'all' | 'local' | 'remote'>('all');
const searchQuery = ref('');

watch(modelValue, (open) => {
  if (!open) {
    editingEntryId.value = null;
    searchQuery.value = '';
    sourceFilter.value = 'all';
  }
});

const allEntries = computed(() => (modelValue.value ? bracketStore.combinedReportHistory : []));
const localCount = computed(
  () => allEntries.value.filter((entry) => entry.source !== 'remote').length,
);
const remoteCount = computed(
  () => allEntries.value.filter((entry) => entry.source === 'remote').length,
);

const filteredEntries = computed(() => {
  if (!modelValue.value) return [];
  const q = searchQuery.value.trim().toLowerCase();
  return allEntries.value.filter((entry) => {
    if (sourceFilter.value === 'local' && entry.source === 'remote') return false;
    if (sourceFilter.value === 'remote' && entry.source !== 'remote') return false;
    if (!q) return true;
    const p1 = formatBracketPlayerName(entry.player1, '').toLowerCase();
    const p2 = formatBracketPlayerName(entry.player2, '').toLowerCase();
    const round = (entry.fullRoundText || '').toLowerCase();
    return p1.includes(q) || p2.includes(q) || round.includes(q);
  });
});

const getWinnerName = (entry: ReportHistoryEntry): string => {
  if (entry.winnerId === entry.player1?.id) return formatBracketPlayerName(entry.player1, 'P1');
  if (entry.winnerId === entry.player2?.id) return formatBracketPlayerName(entry.player2, 'P2');
  return entry.winnerId;
};

const formatReportTime = (timestamp: number): string => {
  if (!timestamp || timestamp <= 0) return '';
  try {
    return new Date(timestamp).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  } catch {
    return '';
  }
};

const displayEntries = computed(() =>
  filteredEntries.value.map((entry) => ({
    entry,
    formattedScore: formatReportHistoryScore(entry),
    winnerName: getWinnerName(entry),
    formattedTime: formatReportTime(entry.reportedAt),
  })),
);

const editingSideRows = computed(() => {
  if (!editingEntryId.value) return [];
  const entry = filteredEntries.value.find((item) => item.id === editingEntryId.value);
  if (!entry) return [];
  return [
    {
      playerIndex: 1 as const,
      slot: 'P1',
      label: formatBracketPlayerName(entry.player1, 'P1'),
      score: editP1Score.value,
    },
    {
      playerIndex: 2 as const,
      slot: 'P2',
      label: formatBracketPlayerName(entry.player2, 'P2'),
      score: editP2Score.value,
    },
  ];
});

const handleRefresh = async () => {
  await bracketStore.refreshActiveBracket();
};

const parseEntryScores = (entry: ReportHistoryEntry): { p1: number | 'DQ'; p2: number | 'DQ' } => {
  const match = entry.scoresCsv.trim().match(/^(-?\d+)-(-?\d+)$/);
  if (match) {
    const raw1 = Number(match[1]);
    const raw2 = Number(match[2]);
    if (raw1 === -1 || raw2 === -1) {
      return {
        p1: raw1 === -1 ? 'DQ' : 0,
        p2: raw2 === -1 ? 'DQ' : 0,
      };
    }
    if (entry.scoresCsv.trim() === '0-0') {
      return {
        p1: entry.winnerId === entry.player2?.id ? 'DQ' : 0,
        p2: entry.winnerId === entry.player1?.id ? 'DQ' : 0,
      };
    }
    if (Number.isFinite(raw1) && Number.isFinite(raw2)) {
      return { p1: Math.max(0, raw1), p2: Math.max(0, raw2) };
    }
  }
  return {
    p1: entry.winnerId === entry.player1?.id ? 1 : 0,
    p2: entry.winnerId === entry.player2?.id ? 1 : 0,
  };
};

const startEdit = (entry: ReportHistoryEntry) => {
  const parsed = parseEntryScores(entry);
  editP1Score.value = parsed.p1;
  editP2Score.value = parsed.p2;
  editingEntryId.value = entry.id;
};

const cancelEdit = () => {
  editingEntryId.value = null;
};

const stepEditScore = (player: 1 | 2, delta: -1 | 1) => {
  const target = player === 1 ? editP1Score : editP2Score;
  const base = typeof target.value === 'number' ? target.value : 0;
  target.value = Math.min(99, Math.max(0, base + delta));
};

const toggleEditDq = (player: 1 | 2) => {
  const target = player === 1 ? editP1Score : editP2Score;
  target.value = target.value === 'DQ' ? 0 : 'DQ';
};

const saveEdit = async (entry: ReportHistoryEntry) => {
  const matchLike: Pick<BracketSet, 'player1' | 'player2'> = {
    player1: entry.player1 ? { id: entry.player1.id, gamertag: entry.player1.gamertag } : null,
    player2: entry.player2 ? { id: entry.player2.id, gamertag: entry.player2.gamertag } : null,
  };
  const { winnerId, scoresCsv, isDq } = buildMatchReport(
    matchLike,
    editP1Score.value as ReportScoreValue,
    editP2Score.value as ReportScoreValue,
    entry.provider,
  );
  if (!winnerId) {
    notifyError(t('activeMatchTiesNotAllowed'));
    return;
  }

  busyEntryId.value = entry.id;
  try {
    const ok = await bracketStore.editReportHistoryEntry(entry.id, winnerId, scoresCsv, { isDq });
    if (ok) editingEntryId.value = null;
  } finally {
    busyEntryId.value = null;
  }
};

const undoEntry = async (entry: ReportHistoryEntry, reloadToScoreboard: boolean) => {
  busyEntryId.value = entry.id;
  try {
    const reopened = await bracketStore.undoReportHistoryEntry(entry.id);
    if (!reopened) return;
    if (editingEntryId.value === entry.id) {
      editingEntryId.value = null;
    }
    notifyInfo(t('reportHistoryUndone'));
    if (reloadToScoreboard) {
      if (bracketStore.activeMatchId !== reopened.id) {
        coverMatchSet(reopened);
      }
      modelValue.value = false;
    }
  } finally {
    busyEntryId.value = null;
  }
};
</script>

<template>
  <QDialog
    v-model="modelValue"
    :persistent="Boolean(busyEntryId)"
    backdrop-filter="blur(4px) brightness(60%)"
  >
    <QCard class="glass-panel history-dialog">
      <div class="history-dialog__accent" aria-hidden="true" />

      <div class="history-dialog__header">
        <div class="history-dialog__title-group">
          <QIcon name="history" color="primary" size="20px" />
          <span class="history-dialog__title">{{ t('reportHistoryTitle') }}</span>
          <span
            v-if="allEntries.length > 0"
            class="app-chip app-chip--neutral app-chip--mono history-dialog__count"
          >
            {{ allEntries.length }}
          </span>
        </div>

        <div class="row items-center q-gutter-x-xs">
          <QBtn
            flat
            round
            dense
            size="sm"
            icon="refresh"
            color="grey-4"
            class="subtle-action-btn"
            :loading="bracketStore.loading"
            @click="handleRefresh"
          >
            <QTooltip class="glass-tooltip">
              {{ t('reportHistoryRefresh') }}
            </QTooltip>
          </QBtn>
          <QBtn
            v-close-popup
            flat
            round
            dense
            size="sm"
            icon="close"
            color="grey-5"
            class="subtle-action-btn"
          />
        </div>
      </div>

      <div v-if="allEntries.length > 0" class="history-dialog__toolbar">
        <div class="history-segmented">
          <button
            type="button"
            class="history-segmented__btn"
            :class="{ 'is-active': sourceFilter === 'all' }"
            @click="sourceFilter = 'all'"
          >
            <span>{{ t('reportHistoryFilterAll') }}</span>
            <span class="history-segmented__count">{{ allEntries.length }}</span>
          </button>
          <button
            type="button"
            class="history-segmented__btn"
            :class="{ 'is-active': sourceFilter === 'local' }"
            @click="sourceFilter = 'local'"
          >
            <span>{{ t('reportHistoryFilterLocal') }}</span>
            <span class="history-segmented__count">{{ localCount }}</span>
          </button>
          <button
            type="button"
            class="history-segmented__btn"
            :class="{ 'is-active': sourceFilter === 'remote' }"
            @click="sourceFilter = 'remote'"
          >
            <span>{{ t('reportHistoryFilterRemote') }}</span>
            <span class="history-segmented__count">{{ remoteCount }}</span>
          </button>
        </div>

        <QInput
          v-model="searchQuery"
          dense
          outlined
          clearable
          clear-value=""
          debounce="120"
          color="primary"
          :placeholder="t('reportHistorySearchPlaceholder')"
          class="desk-field desk-field--compact history-dialog__search"
        >
          <template #prepend>
            <QIcon name="search" size="15px" />
          </template>
        </QInput>
      </div>

      <div class="history-dialog__body">
        <div v-if="allEntries.length === 0" class="history-empty">
          <QIcon name="history" size="22px" class="history-empty__icon" />
          <span>{{ t('reportHistoryEmpty') }}</span>
        </div>

        <div v-else-if="filteredEntries.length === 0" class="history-empty">
          <span>{{ t('reportHistoryNoFilterMatches') }}</span>
        </div>

        <div v-else class="history-list">
          <div
            v-for="{ entry, formattedScore, winnerName, formattedTime } in displayEntries"
            :key="entry.id"
            class="history-card"
          >
            <div class="history-card__meta">
              <div class="history-card__round-group">
                <span class="history-card__round ellipsis">
                  {{ entry.fullRoundText || entry.matchId }}
                </span>
                <span v-if="entry.source === 'remote'" class="external-source-badge">
                  <QIcon name="public" size="11px" />
                  <span>{{ t('reportHistoryExternalBadge') }}</span>
                </span>
              </div>
              <span v-if="formattedTime" class="history-card__time">
                {{ formattedTime }}
              </span>
            </div>

            <div class="history-card__main">
              <div class="history-card__matchup">
                <div class="history-card__players ellipsis">
                  <span
                    :class="{
                      'history-card__winner-name': entry.winnerId === entry.player1?.id,
                    }"
                  >
                    {{ formatBracketPlayerName(entry.player1, 'P1') }}
                  </span>
                  <span class="history-card__vs">{{ t('quickMatchVs') }}</span>
                  <span
                    :class="{
                      'history-card__winner-name': entry.winnerId === entry.player2?.id,
                    }"
                  >
                    {{ formatBracketPlayerName(entry.player2, 'P2') }}
                  </span>
                </div>

                <div class="history-card__result-row">
                  <span class="score-pill" :class="{ 'score-pill--dq': formattedScore.isDq }">
                    {{ formattedScore.text }}
                  </span>
                  <span class="history-card__winner-caption ellipsis">
                    {{ t('reportHistoryWinner', { name: winnerName }) }}
                  </span>
                </div>
              </div>

              <div v-if="editingEntryId !== entry.id" class="history-card__actions">
                <QBtn
                  flat
                  dense
                  no-caps
                  size="sm"
                  icon="edit"
                  color="primary"
                  :label="t('reportHistoryEdit')"
                  class="subtle-action-btn history-action-btn"
                  :disable="busyEntryId === entry.id"
                  @click="startEdit(entry)"
                />
                <QBtn
                  flat
                  dense
                  no-caps
                  size="sm"
                  icon="undo"
                  color="warning"
                  :label="t('reportHistoryUndo')"
                  class="subtle-action-btn history-action-btn"
                  :loading="busyEntryId === entry.id"
                  @click="undoEntry(entry, false)"
                />
                <QBtn
                  outline
                  dense
                  no-caps
                  size="sm"
                  icon="replay"
                  color="primary"
                  :label="t('reportHistoryUndoAndCover')"
                  class="subtle-action-btn history-action-btn"
                  :loading="busyEntryId === entry.id"
                  @click="undoEntry(entry, true)"
                />
              </div>
            </div>

            <div v-if="editingEntryId === entry.id" class="history-edit-pane">
              <div class="history-edit-grid">
                <div
                  v-for="side in editingSideRows"
                  :key="side.playerIndex"
                  class="edit-player-box"
                >
                  <div class="edit-player-box__identity">
                    <span class="edit-player-box__slot">{{ side.slot }}</span>
                    <span class="edit-player-box__name ellipsis">{{ side.label }}</span>
                  </div>

                  <div class="edit-player-box__controls">
                    <QBtn
                      flat
                      round
                      dense
                      size="xs"
                      icon="remove"
                      color="grey-4"
                      @click="stepEditScore(side.playerIndex, -1)"
                    />
                    <span class="score-readout" :class="{ 'is-dq': side.score === 'DQ' }">
                      {{ side.score }}
                    </span>
                    <QBtn
                      flat
                      round
                      dense
                      size="xs"
                      icon="add"
                      color="grey-4"
                      @click="stepEditScore(side.playerIndex, 1)"
                    />
                    <button
                      type="button"
                      class="dq-mini-btn"
                      :class="{ 'is-dq': side.score === 'DQ' }"
                      @click="toggleEditDq(side.playerIndex)"
                    >
                      {{ t('activeMatchDq') }}
                    </button>
                  </div>
                </div>
              </div>

              <div class="history-edit-actions">
                <QBtn
                  flat
                  dense
                  no-caps
                  size="sm"
                  color="grey-5"
                  :label="t('settingsManualCancel')"
                  class="subtle-action-btn history-action-btn"
                  @click="cancelEdit"
                />
                <QBtn
                  unelevated
                  dense
                  no-caps
                  size="sm"
                  color="primary"
                  :label="t('reportHistorySaveEdit')"
                  class="history-save-btn"
                  :loading="busyEntryId === entry.id"
                  @click="saveEdit(entry)"
                />
              </div>
            </div>
          </div>
        </div>
      </div>
    </QCard>
  </QDialog>
</template>

<style scoped lang="scss">
.history-dialog {
  position: relative;
  width: 680px;
  max-width: 94vw;
  display: flex;
  flex-direction: column;
}

.history-dialog__accent {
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

.history-dialog__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 14px 18px 12px;
  border-bottom: 1px solid var(--border-subtle);
}

.history-dialog__title-group {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.history-dialog__title {
  font-size: 0.96rem;
  font-weight: 700;
  color: var(--text-base);
}

.history-dialog__count {
  font-size: 0.68rem;
  padding: 1px 6px;
}

.history-dialog__toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  flex-wrap: wrap;
  padding: 10px 18px;
  border-bottom: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.14);
}

.history-segmented {
  display: inline-grid;
  grid-template-columns: repeat(3, auto);
  gap: 4px;
  padding: 3px;
  border-radius: 9px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
}

.history-segmented__btn {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 28px;
  padding: 0 9px;
  border-radius: 6px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-muted);
  font-size: 0.74rem;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition:
    background-color 0.15s ease,
    color 0.15s ease,
    border-color 0.15s ease;

  &:hover:not(.is-active) {
    background: rgba(255, 255, 255, 0.05);
    color: var(--text-base);
  }

  &.is-active {
    background: var(--bg-primary-transparent);
    border-color: rgba(230, 107, 60, 0.45);
    color: var(--q-primary);
  }
}

.history-segmented__count {
  font-family: var(--font-mono);
  font-size: 0.66rem;
  opacity: 0.85;
}

.history-dialog__search {
  flex: 1 1 180px;
  max-width: 240px;
}

.history-dialog__body {
  padding: 14px 18px 18px;
  max-height: 66vh;
  overflow-y: auto;
}

.history-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 30px 16px;
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.18);
  border: 1px dashed var(--border-subtle);
  color: var(--text-muted);
  font-size: 0.82rem;
}

.history-empty__icon {
  opacity: 0.45;
}

.history-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.history-card {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 10px 12px;
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
}

.history-card__meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.history-card__round-group {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.history-card__round {
  font-size: 0.7rem;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  color: var(--text-muted);
}

.history-card__time {
  font-family: var(--font-mono);
  font-size: 0.7rem;
  color: var(--text-muted);
  flex-shrink: 0;
}

.history-card__main {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  flex-wrap: wrap;
}

.history-card__matchup {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
  flex: 1;
}

.history-card__players {
  font-size: 0.88rem;
  font-weight: 600;
  color: var(--text-base);
}

.history-card__winner-name {
  color: #81c784;
  font-weight: 700;
}

.history-card__vs {
  font-family: var(--font-mono);
  font-size: 0.68rem;
  font-weight: 800;
  color: var(--q-primary);
  opacity: 0.8;
  margin: 0 6px;
}

.history-card__result-row {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.history-card__winner-caption {
  font-size: 0.74rem;
  color: var(--text-muted);
}

.history-card__actions {
  display: flex;
  align-items: center;
  gap: 4px;
  flex-shrink: 0;
}

.history-action-btn {
  border-radius: 7px;
  padding: 2px 8px;
  font-size: 0.74rem;
}

.score-pill {
  display: inline-flex;
  align-items: center;
  font-family: var(--font-mono);
  font-size: 0.72rem;
  font-weight: 700;
  padding: 1px 7px;
  border-radius: 5px;
  background: var(--bg-primary-transparent);
  border: 1px solid rgba(230, 107, 60, 0.4);
  color: var(--q-primary);
  flex-shrink: 0;

  &--dq {
    background: rgba(255, 82, 82, 0.16);
    border-color: rgba(255, 82, 82, 0.45);
    color: #ff8a80;
  }
}

.external-source-badge {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 0.64rem;
  font-weight: 600;
  line-height: 1.2;
  padding: 1px 6px;
  border-radius: 4px;
  background: rgba(49, 204, 236, 0.14);
  border: 1px solid rgba(49, 204, 236, 0.35);
  color: var(--q-info);
  white-space: nowrap;
}

.history-edit-pane {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding-top: 10px;
  border-top: 1px solid var(--border-subtle);
}

.history-edit-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}

.edit-player-box {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 7px 9px;
  border-radius: 8px;
  border: 1px solid var(--border-subtle);
  background: rgba(255, 255, 255, 0.03);
  min-width: 0;
}

.edit-player-box__identity {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.edit-player-box__slot {
  font-family: var(--font-mono);
  font-size: 0.62rem;
  font-weight: 800;
  padding: 1px 5px;
  border-radius: 4px;
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid var(--border-subtle);
  color: var(--text-muted);
  flex-shrink: 0;
}

.edit-player-box__name {
  font-size: 0.78rem;
  font-weight: 600;
  color: var(--text-base);
}

.edit-player-box__controls {
  display: flex;
  align-items: center;
  gap: 2px;
  flex-shrink: 0;
}

.score-readout {
  min-width: 24px;
  text-align: center;
  font-family: var(--font-mono);
  font-size: 0.82rem;
  font-weight: 700;
  color: var(--text-base);

  &.is-dq {
    color: #ff8a80;
    font-size: 0.7rem;
  }
}

.dq-mini-btn {
  height: 22px;
  padding: 0 6px;
  margin-left: 3px;
  border-radius: 5px;
  border: 1px solid var(--border-subtle);
  background: rgba(255, 255, 255, 0.03);
  color: var(--text-muted);
  font-family: var(--font-mono);
  font-size: 0.64rem;
  font-weight: 700;
  cursor: pointer;

  &.is-dq {
    background: rgba(255, 82, 82, 0.16);
    border-color: rgba(255, 82, 82, 0.45);
    color: #ff8a80;
  }
}

.history-edit-actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 6px;
}

.history-save-btn {
  border-radius: 7px;
  padding: 3px 14px;
  font-weight: 600;
}

@media (max-width: 600px) {
  .history-edit-grid {
    grid-template-columns: 1fr;
  }
}
</style>
