<script setup lang="ts">
import { computed, ref, onMounted } from 'vue';
import type { StreamQueueItem, StreamQueueSet } from '@/types';
import { useBracketStore } from '../../stores/bracket';
import {
  formatBracketPlayerName,
  streamQueueSetToBracketSet,
  useMatchCoverage,
} from '../../composables/useMatchCoverage';
import { t } from '../../i18n';

defineOptions({ name: 'TournamentStreamQueueTab' });

const bracketStore = useBracketStore();
const { coverMatchSet } = useMatchCoverage();

const selectedStreamId = ref<string>('all');
const isAssignDialogOpen = ref(false);
const assignTargetStreamId = ref<string>('');
const assignTargetSetId = ref<string>('');
const isAssigningStream = ref(false);

onMounted(() => {
  if (bracketStore.provider === 'startgg') {
    void bracketStore.fetchStartggStreamQueue();
    if (bracketStore.tournamentStreams.length === 0) {
      void bracketStore.fetchStartggTournamentDetails(undefined, { silent: true });
    }
  }
});

const assignableSets = computed(() =>
  bracketStore.matches
    .filter((m) => m.state !== 'completed' && Boolean(m.player1?.id && m.player2?.id))
    .map((m) => ({
      value: m.id,
      label: `${formatBracketPlayerName(m.player1)} vs ${formatBracketPlayerName(m.player2)} — ${m.fullRoundText}`,
    })),
);

const openAssignDialog = () => {
  assignTargetStreamId.value = bracketStore.tournamentStreams[0]?.id || '';
  assignTargetSetId.value = assignableSets.value[0]?.value || '';
  isAssignDialogOpen.value = true;
};

const handleAssignToStream = async () => {
  if (!assignTargetStreamId.value || !assignTargetSetId.value) return;
  isAssigningStream.value = true;
  try {
    const ok = await bracketStore.assignMatchStream(
      assignTargetSetId.value,
      assignTargetStreamId.value,
    );
    if (ok) {
      await bracketStore.fetchStartggStreamQueue();
      isAssignDialogOpen.value = false;
    }
  } finally {
    isAssigningStream.value = false;
  }
};

const streams = computed<StreamQueueItem[]>(() => bracketStore.streamQueue);
const newStreamQueueSetIdSet = computed(() => new Set(bracketStore.newStreamQueueSetIds));

const totalQueuedSets = computed(() => {
  return streams.value.reduce((acc, item) => acc + (item.sets?.length || 0), 0);
});

const filteredStreams = computed<StreamQueueItem[]>(() => {
  if (selectedStreamId.value === 'all') {
    return streams.value;
  }
  return streams.value.filter((item) => String(item.stream.id) === selectedStreamId.value);
});

const getStreamSourceIcon = (source: string) => {
  const s = (source || '').toLowerCase();
  if (s.includes('twitch')) return 'videocam';
  if (s.includes('youtube') || s.includes('yt')) return 'smart_display';
  return 'live_tv';
};

const getStreamSourceColor = (source: string) => {
  const s = (source || '').toLowerCase();
  if (s.includes('twitch')) return 'purple-4';
  if (s.includes('youtube') || s.includes('yt')) return 'red-5';
  return 'primary';
};

const refreshQueue = async () => {
  await bracketStore.fetchStartggStreamQueue();
};

const coverQueueSet = (set: StreamQueueSet) => {
  coverMatchSet(streamQueueSetToBracketSet(set, bracketStore.matches));
};
</script>

<template>
  <div class="stream-queue-tab">
    <div class="row items-center justify-between panel-header q-mb-md">
      <div class="row items-center q-gutter-sm">
        <div class="text-h6 row items-center">
          <QIcon name="live_tv" color="primary" size="sm" class="q-mr-xs" />
          {{ t('streamQueueTitle') }}
        </div>
        <QBadge v-if="totalQueuedSets > 0" color="primary" rounded class="q-ml-xs text-weight-bold">
          {{ totalQueuedSets }}
        </QBadge>
      </div>

      <div class="row items-center q-gutter-sm">
        <QBtn
          v-if="bracketStore.tournamentStreams.length > 0 && assignableSets.length > 0"
          outline
          dense
          no-caps
          size="sm"
          icon="add_to_queue"
          color="primary"
          :label="t('streamAssignBtn')"
          class="subtle-action-btn"
          @click="openAssignDialog"
        />
        <QBtn
          v-if="bracketStore.newStreamQueueSetIds.length > 0"
          flat
          dense
          no-caps
          size="sm"
          icon="done_all"
          color="primary"
          :label="t('queueAlertMarkSeen')"
          class="subtle-action-btn"
          @click="bracketStore.markQueueUpdatesSeen('stream')"
        />
        <QBtn
          flat
          round
          dense
          :icon="bracketStore.queueSoundEnabled ? 'volume_up' : 'volume_off'"
          :color="bracketStore.queueSoundEnabled ? 'primary' : 'grey-5'"
          class="subtle-action-btn"
          @click="bracketStore.queueSoundEnabled = !bracketStore.queueSoundEnabled"
        >
          <QTooltip class="glass-tooltip">
            {{ t('queueAlertSoundToggleTooltip') }}
          </QTooltip>
        </QBtn>
        <QBtn
          icon="refresh"
          flat
          round
          dense
          class="subtle-action-btn"
          :loading="bracketStore.loadingStreamQueue"
          @click="refreshQueue"
        >
          <QTooltip class="glass-tooltip">
            {{ t('streamQueueRefresh') }}
          </QTooltip>
        </QBtn>
      </div>
    </div>

    <div v-if="streams.length > 1" class="q-mb-lg stream-filter-bar">
      <div class="stream-segmented" role="tablist">
        <button
          type="button"
          role="tab"
          :aria-selected="selectedStreamId === 'all'"
          class="stream-segmented__btn"
          :class="{ 'is-active': selectedStreamId === 'all' }"
          @click="selectedStreamId = 'all'"
        >
          <span>{{ t('streamQueueAllStreams') }}</span>
          <span class="stream-segmented__count">{{ totalQueuedSets }}</span>
        </button>
        <button
          v-for="item in streams"
          :key="item.stream.id"
          type="button"
          role="tab"
          :aria-selected="selectedStreamId === String(item.stream.id)"
          class="stream-segmented__btn"
          :class="{ 'is-active': selectedStreamId === String(item.stream.id) }"
          @click="selectedStreamId = String(item.stream.id)"
        >
          <QIcon
            :name="getStreamSourceIcon(item.stream.streamSource)"
            :color="getStreamSourceColor(item.stream.streamSource)"
            size="15px"
          />
          <span>{{ item.stream.streamName }}</span>
          <span v-if="item.sets?.length" class="stream-segmented__count">
            {{ item.sets.length }}
          </span>
        </button>
      </div>
    </div>

    <div
      v-if="bracketStore.loadingStreamQueue && !streams.length"
      class="row justify-center items-center q-pa-xl"
    >
      <QSpinner color="primary" size="3em" />
    </div>

    <div
      v-else-if="!streams.length || totalQueuedSets === 0"
      class="column items-center justify-center q-py-xl empty-queue-panel text-center"
    >
      <QIcon name="live_tv" size="64px" color="grey-8" class="q-mb-md" />
      <div class="text-h6 text-grey-5 q-mb-xs">
        {{ t('streamQueueEmpty') }}
      </div>
      <div class="text-caption text-grey-6 q-mb-lg max-width-caption">
        {{ t('streamQueueSubtitle') }}
      </div>
      <QBtn
        unelevated
        no-caps
        color="primary"
        icon="refresh"
        :label="t('streamQueueRefresh')"
        class="primary-action-btn"
        :loading="bracketStore.loadingStreamQueue"
        @click="refreshQueue"
      />
    </div>

    <div v-else class="column q-gutter-y-lg">
      <div
        v-for="streamItem in filteredStreams"
        :key="streamItem.stream.id"
        class="stream-station-block"
      >
        <div class="stream-station-header row items-center justify-between q-py-sm q-px-md q-mb-sm">
          <div class="row items-center q-gutter-sm">
            <QIcon
              :name="getStreamSourceIcon(streamItem.stream.streamSource)"
              :color="getStreamSourceColor(streamItem.stream.streamSource)"
              size="20px"
            />
            <span class="text-subtitle1 text-weight-bold text-base">
              {{ streamItem.stream.streamName }}
            </span>
            <QBadge
              outline
              :color="getStreamSourceColor(streamItem.stream.streamSource)"
              class="text-uppercase text-caption"
            >
              {{ streamItem.stream.streamSource }}
            </QBadge>
          </div>

          <div class="text-caption text-muted">
            {{
              streamItem.sets?.length === 1
                ? t('streamQueueMatchSingular')
                : t('streamQueueMatchPlural', { count: streamItem.sets?.length || 0 })
            }}
          </div>
        </div>

        <div
          v-if="!streamItem.sets?.length"
          class="q-pa-md empty-stream-panel text-center text-grey-6"
        >
          {{ t('streamQueueNoSetsForStream') }}
        </div>

        <div v-else class="queue-sets-grid">
          <QCard
            v-for="set in streamItem.sets"
            :key="set.id"
            flat
            class="match-queue-card"
            :class="{ 'active-match-border': bracketStore.activeMatchId === set.id }"
          >
            <div class="match-card-top-border" />

            <QCardSection class="q-py-sm q-px-md">
              <div class="row items-center justify-between no-wrap q-gutter-xs">
                <div class="text-caption text-primary ellipsis text-weight-medium">
                  {{ set.event?.name }}
                </div>
                <div class="row items-center q-gutter-x-xs no-wrap">
                  <span v-if="set.state === 'called'" class="app-chip app-chip--warning">
                    {{ t('bracketStateCalled') }}
                  </span>
                  <span v-else-if="set.state === 'in_progress'" class="app-chip app-chip--primary">
                    {{ t('bracketStateInProgress') }}
                  </span>
                  <span v-if="newStreamQueueSetIdSet.has(set.id)" class="queue-new-chip">
                    {{ t('queueAlertNewBadge') }}
                  </span>
                  <span
                    v-if="bracketStore.stationAssignments[set.id] || set.stationName"
                    class="queue-station-chip"
                  >
                    {{ bracketStore.stationAssignments[set.id] || set.stationName }}
                  </span>
                  <QBadge
                    v-if="set.identifier"
                    dense
                    color="grey-9"
                    text-color="grey-4"
                    class="font-mono text-weight-bold"
                  >
                    {{ set.identifier }}
                  </QBadge>
                </div>
              </div>
              <div class="text-subtitle2 text-weight-medium text-grey-3 ellipsis q-mt-xs">
                {{ set.fullRoundText }}
              </div>
            </QCardSection>

            <QCardSection class="q-pt-none q-pb-sm q-px-md">
              <div
                class="match-players-box"
                :class="{ 'active-match-border': bracketStore.activeMatchId === set.id }"
              >
                <div class="row items-center justify-between player-row q-px-sm q-py-xs no-wrap">
                  <div class="row items-center ellipsis no-wrap">
                    <span v-if="set.player1?.team" class="team-prefix text-grey-5 q-mr-xs">{{
                      set.player1.team
                    }}</span>
                    <span class="gamertag-text ellipsis text-weight-medium">
                      {{ formatBracketPlayerName(set.player1) }}
                    </span>
                  </div>
                </div>

                <QSeparator />

                <div class="row items-center justify-between player-row q-px-sm q-py-xs no-wrap">
                  <div class="row items-center ellipsis no-wrap">
                    <span v-if="set.player2?.team" class="team-prefix text-grey-5 q-mr-xs">{{
                      set.player2.team
                    }}</span>
                    <span class="gamertag-text ellipsis text-weight-medium">
                      {{ formatBracketPlayerName(set.player2) }}
                    </span>
                  </div>
                </div>
              </div>
            </QCardSection>

            <QCardSection class="q-py-xs q-px-md bg-subtle">
              <div class="row items-center justify-between">
                <QBtn
                  v-if="bracketStore.activeMatchId === set.id"
                  unelevated
                  dense
                  no-caps
                  size="sm"
                  color="positive"
                  icon="check"
                  :label="t('streamQueueActiveOnScoreboard')"
                  class="full-width"
                  @click="coverQueueSet(set)"
                />
                <QBtn
                  v-else
                  unelevated
                  dense
                  no-caps
                  size="sm"
                  color="primary"
                  icon="live_tv"
                  :label="t('streamQueueSendToScoreboard')"
                  class="full-width primary-action-btn"
                  @click="coverQueueSet(set)"
                />
              </div>
            </QCardSection>
          </QCard>
        </div>
      </div>
    </div>

    <QDialog v-model="isAssignDialogOpen" backdrop-filter="blur(4px) brightness(60%)">
      <QCard flat bordered class="glass-panel card-accent-top stream-assign-dialog">
        <div class="stream-assign-dialog__header">
          <div class="text-subtitle1 text-weight-bold">
            {{ t('streamAssignDialogTitle') }}
          </div>
          <QBtn v-close-popup flat round dense size="sm" icon="close" color="grey-5" />
        </div>
        <div class="stream-assign-dialog__body column q-gutter-md">
          <QSelect
            v-model="assignTargetStreamId"
            :options="bracketStore.tournamentStreams"
            option-value="id"
            option-label="streamName"
            emit-value
            map-options
            dense
            options-dense
            outlined
            color="primary"
            :label="t('streamAssignSelectStream')"
            popup-content-class="glass-panel glass-dropdown"
            class="desk-field"
          />
          <QSelect
            v-model="assignTargetSetId"
            :options="assignableSets"
            option-value="value"
            option-label="label"
            emit-value
            map-options
            dense
            options-dense
            outlined
            color="primary"
            :label="t('streamAssignSelectMatch')"
            popup-content-class="glass-panel glass-dropdown"
            class="desk-field"
          />
        </div>
        <div class="stream-assign-dialog__footer">
          <QBtn v-close-popup flat no-caps color="grey-5" :label="t('cancel')" />
          <QBtn
            unelevated
            no-caps
            color="primary"
            icon="live_tv"
            :label="t('streamAssignBtn')"
            class="primary-action-btn"
            :loading="isAssigningStream"
            :disable="!assignTargetStreamId || !assignTargetSetId"
            @click="handleAssignToStream"
          />
        </div>
      </QCard>
    </QDialog>
  </div>
</template>

<style scoped lang="scss">
.stream-queue-tab {
  width: 100%;
}

.empty-queue-panel {
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  min-height: 260px;
}

.empty-stream-panel {
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
}

.max-width-caption {
  max-width: 400px;
}

.stream-station-header {
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
  border-left: 3px solid var(--q-primary);
}

.stream-segmented {
  display: inline-flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 4px;
  padding: 4px;
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
}

.stream-segmented__btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 30px;
  padding: 0 11px;
  border-radius: 7px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-muted);
  font-size: 0.78rem;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition:
    background-color 0.14s ease,
    color 0.14s ease,
    border-color 0.14s ease;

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

.stream-segmented__count {
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
  font-size: 0.68rem;
  padding: 1px 6px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.06);
}

.queue-sets-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
  gap: 14px;
}

.match-queue-card {
  position: relative;
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.24);
  overflow: hidden;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  border: 1px solid var(--border-subtle);
  content-visibility: auto;
  contain-intrinsic-size: auto 190px;
  transition:
    transform 0.16s ease,
    border-color 0.16s ease,
    box-shadow 0.16s ease;

  &:hover {
    border-color: var(--border-medium) !important;
    transform: translateY(-1px);
  }

  &.active-match-border {
    border-color: var(--q-primary) !important;
    box-shadow: 0 0 12px rgba(230, 107, 60, 0.25) !important;
  }
}

.match-card-top-border {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  height: 2px;
  background: var(--q-primary);
  opacity: 0.8;
}

.match-players-box {
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
  overflow: hidden;
}

.stream-assign-dialog {
  width: min(460px, 94vw);
  border-radius: 12px !important;
}

.stream-assign-dialog__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 14px 18px 12px;
  border-bottom: 1px solid var(--border-subtle);
}

.stream-assign-dialog__body {
  padding: 16px 18px;
}

.stream-assign-dialog__footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 12px 18px 16px;
  border-top: 1px solid var(--border-subtle);
}

.player-row {
  height: 32px;
}

.team-prefix {
  font-family: var(--font-mono);
  font-size: 0.75rem;
}

.gamertag-text {
  color: var(--text-base);
  font-size: 0.85rem;
}

.primary-action-btn {
  font-weight: 500;
}

.queue-new-chip {
  font-size: 0.65rem;
  font-weight: 700;
  padding: 1px 6px;
  border-radius: 4px;
  background: var(--q-primary);
  color: #fff;
  letter-spacing: 0.04em;
}

.queue-station-chip {
  font-size: 0.68rem;
  padding: 1px 6px;
  border-radius: 4px;
  background: var(--bg-subtle);
  border: 1px solid var(--border-medium);
  color: var(--text-base);
}
</style>
