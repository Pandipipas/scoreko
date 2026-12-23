<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import { RouterLink } from 'vue-router';
import { integrationAuthStateReplicant } from '@/bridge/replicants';
import { useDashboardUi } from '../../composables/useDashboardUi';
import { STATION_FILTER_ALL, STATION_FILTER_STREAM, useBracketStore } from '../../stores/bracket';
import { t } from '../../i18n';
import {
  flattenStreamQueueSets,
  matchesQuickSearch,
  matchesStationFilter,
  prioritizeQuickMatches,
  type PrioritizedQuickMatch,
} from '../../util/quick-matches';
import { TOUR_DEMO_QUICK_MATCHES } from '../../util/tour-demo-data';
import QuickMatchItem from './QuickMatchItem.vue';
import ReportHistoryDialog from './ReportHistoryDialog.vue';

defineOptions({ name: 'QuickMatchesPanel' });

const bracketStore = useBracketStore();
const ux = useDashboardUi();

const activeTab = ref<'playable' | 'streamQueue'>('playable');
const searchQuery = ref('');
const showReadyOnly = ref(false);
const isRefreshing = ref(false);
const isHistoryDialogOpen = ref(false);

const hasAnyIntegration = computed(() => {
  const data = integrationAuthStateReplicant?.data;
  if (!data) return false;
  return Object.values(data).some((v) => v);
});

const isTournamentAttached = computed(() => bracketStore.attached.provider !== null);
const isStartgg = computed(() => bracketStore.provider === 'startgg');

const streamQueueCount = computed(() =>
  bracketStore.streamQueue.reduce((acc, item) => acc + (item.sets?.length || 0), 0),
);

watch(isStartgg, (val) => {
  if (!val && activeTab.value === 'streamQueue') {
    activeTab.value = 'playable';
  }
});

onMounted(() => {
  if (isTournamentAttached.value && isStartgg.value && bracketStore.streamQueue.length === 0) {
    void bracketStore.fetchStartggStreamQueue();
  }
});

watch(
  () => bracketStore.attached.tournamentSlug,
  (slug) => {
    if (slug && isStartgg.value) {
      void bracketStore.fetchStartggStreamQueue(slug);
    }
  },
);

const prioritizedPlayable = computed<PrioritizedQuickMatch[]>(() =>
  prioritizeQuickMatches(
    bracketStore.matches,
    bracketStore.activeMatchId,
    bracketStore.streamQueue,
    bracketStore.stationAssignments,
  ),
);

const flattenedStreamQueue = computed<PrioritizedQuickMatch[]>(() => {
  if (activeTab.value !== 'streamQueue' || !isStartgg.value) return [];
  return flattenStreamQueueSets(
    bracketStore.streamQueue,
    bracketStore.matches,
    bracketStore.stationAssignments,
    bracketStore.activeMatchId,
  );
});

const activeSourceList = computed<PrioritizedQuickMatch[]>(() =>
  activeTab.value === 'streamQueue' && isStartgg.value
    ? flattenedStreamQueue.value
    : prioritizedPlayable.value,
);

const stationFilterOptions = computed(() => [
  { label: t('stationFilterAll'), value: STATION_FILTER_ALL },
  ...(isStartgg.value
    ? [{ label: t('stationFilterStreamOnly'), value: STATION_FILTER_STREAM }]
    : []),
  ...bracketStore.availableStationFilters.map((name) => ({ label: name, value: name })),
]);

const visibleMatches = computed<PrioritizedQuickMatch[]>(() =>
  activeSourceList.value.filter(
    (item) =>
      (!showReadyOnly.value || item.availability.status === 'ready') &&
      matchesStationFilter(bracketStore.selectedStationFilter, item.stationName, item.streamName) &&
      matchesQuickSearch(item.match, searchQuery.value, item.streamName, item.stationName),
  ),
);

const isTourDemo = computed(
  () =>
    ux.activeTourId.value === 'dashboard' &&
    (!isTournamentAttached.value || visibleMatches.value.length === 0),
);

const displayedAttached = computed(() => isTournamentAttached.value || isTourDemo.value);

const displayedMatches = computed<readonly PrioritizedQuickMatch[]>(() =>
  isTourDemo.value ? TOUR_DEMO_QUICK_MATCHES : visibleMatches.value,
);

const newPlayableCount = computed(() => bracketStore.newPlayableMatchIds.length);
const newStreamCount = computed(() => bracketStore.newStreamQueueSetIds.length);
const newPlayableSet = computed(() => new Set(bracketStore.newPlayableMatchIds));
const newStreamSet = computed(() => new Set(bracketStore.newStreamQueueSetIds));

const isItemNew = (matchId: string): boolean =>
  activeTab.value === 'streamQueue'
    ? newStreamSet.value.has(matchId)
    : newPlayableSet.value.has(matchId);

const hasActiveFilters = computed(() =>
  Boolean(
    searchQuery.value.trim() ||
    showReadyOnly.value ||
    bracketStore.selectedStationFilter !== STATION_FILTER_ALL,
  ),
);

const clearFilters = () => {
  searchQuery.value = '';
  showReadyOnly.value = false;
  bracketStore.selectedStationFilter = STATION_FILTER_ALL;
};

const handleRefresh = async () => {
  isRefreshing.value = true;
  try {
    await bracketStore.refreshActiveBracket({ includeStreamQueue: true });
  } finally {
    isRefreshing.value = false;
  }
};
</script>

<template>
  <div class="queue-deck">
    <div class="queue-deck__header">
      <div class="queue-deck__title-group">
        <span class="queue-deck__title ellipsis">{{ t('quickMatchesTitle') }}</span>
        <span
          v-if="displayedAttached && displayedMatches.length > 0"
          class="app-chip app-chip--neutral app-chip--mono queue-deck__count"
        >
          {{ displayedMatches.length }}
        </span>
      </div>

      <div v-if="displayedAttached" class="queue-deck__toolbar">
        <QBtn
          v-if="(activeTab === 'playable' ? newPlayableCount : newStreamCount) > 0"
          flat
          round
          dense
          size="xs"
          icon="done_all"
          color="primary"
          class="subtle-action-btn"
          @click="
            bracketStore.markQueueUpdatesSeen(activeTab === 'streamQueue' ? 'stream' : 'playable')
          "
        >
          <QTooltip class="glass-tooltip">
            {{ t('queueAlertMarkSeen') }}
          </QTooltip>
        </QBtn>

        <QBtn
          flat
          round
          dense
          size="xs"
          :icon="bracketStore.autoMarkInProgress ? 'play_circle' : 'play_circle_outline'"
          :color="bracketStore.autoMarkInProgress ? 'primary' : 'grey-5'"
          :aria-pressed="bracketStore.autoMarkInProgress"
          :aria-label="t('quickMatchesAutoInProgress')"
          class="subtle-action-btn"
          @click="bracketStore.autoMarkInProgress = !bracketStore.autoMarkInProgress"
        >
          <QTooltip class="glass-tooltip">
            {{ t('quickMatchesAutoInProgress') }} — {{ t('quickMatchesAutoInProgressTooltip') }}
          </QTooltip>
        </QBtn>

        <QBtn
          flat
          round
          dense
          size="xs"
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
          flat
          round
          dense
          size="xs"
          icon="history"
          color="grey-5"
          class="subtle-action-btn"
          @click="isHistoryDialogOpen = true"
        >
          <QBadge v-if="bracketStore.reportHistory.length > 0" color="primary" floating rounded>
            {{ bracketStore.reportHistory.length }}
          </QBadge>
          <QTooltip class="glass-tooltip">
            {{ t('reportHistoryTooltip') }}
          </QTooltip>
        </QBtn>

        <QBtn
          flat
          round
          dense
          size="xs"
          icon="refresh"
          color="grey-5"
          class="subtle-action-btn"
          :loading="isRefreshing || bracketStore.loading || bracketStore.loadingStreamQueue"
          @click="handleRefresh"
        >
          <QTooltip class="glass-tooltip">
            {{ t('quickMatchesRefreshTooltip') }}
          </QTooltip>
        </QBtn>
      </div>
    </div>

    <div v-if="isTournamentAttached && isStartgg" class="queue-segmented">
      <button
        type="button"
        class="queue-segmented__btn"
        :class="{ 'is-active': activeTab === 'playable' }"
        @click="activeTab = 'playable'"
      >
        <span>{{ t('quickMatchesTabPlayable') }}</span>
        <span class="queue-segmented__count" :class="{ 'is-highlighted': newPlayableCount > 0 }">
          {{ prioritizedPlayable.length }}
        </span>
      </button>

      <button
        type="button"
        class="queue-segmented__btn"
        :class="{ 'is-active': activeTab === 'streamQueue' }"
        @click="activeTab = 'streamQueue'"
      >
        <span>{{ t('quickMatchesTabStreamQueue') }}</span>
        <span
          class="queue-segmented__count"
          :class="{ 'is-highlighted': streamQueueCount > 0 || newStreamCount > 0 }"
        >
          {{ streamQueueCount }}
        </span>
      </button>
    </div>

    <div
      v-if="
        isTournamentAttached &&
        (activeSourceList.length > 0 || bracketStore.availableStationFilters.length > 0)
      "
      class="queue-filters"
    >
      <QInput
        v-model="searchQuery"
        dense
        outlined
        clearable
        clear-value=""
        color="primary"
        :placeholder="t('quickMatchesSearchPlaceholder')"
        class="desk-field desk-field--compact queue-filters__search"
      >
        <template #prepend>
          <QIcon name="search" size="15px" />
        </template>
      </QInput>

      <QSelect
        v-if="stationFilterOptions.length > 1"
        v-model="bracketStore.selectedStationFilter"
        emit-value
        map-options
        :options="stationFilterOptions"
        dense
        options-dense
        outlined
        color="primary"
        popup-content-class="glass-panel glass-dropdown"
        class="desk-field desk-field--compact queue-filters__station"
      />

      <button
        type="button"
        class="ready-filter-btn"
        :class="{ 'is-active': showReadyOnly }"
        :aria-pressed="showReadyOnly"
        @click="showReadyOnly = !showReadyOnly"
      >
        <QIcon name="how_to_reg" size="15px" />
        <span>{{ t('availabilityFilterReadyOnly') }}</span>
        <QTooltip class="glass-tooltip">
          {{ t('availabilityFilterReadyOnlyTooltip') }}
        </QTooltip>
      </button>
    </div>

    <div v-if="!displayedAttached" class="queue-empty">
      <QIcon
        :name="hasAnyIntegration ? 'emoji_events' : 'link_off'"
        size="22px"
        class="queue-empty__icon"
      />
      <template v-if="!hasAnyIntegration">
        <span>{{ t('quickMatchesConnectHint') }}</span>
        <button type="button" class="queue-empty__cta" @click="ux.openSettings('integrations')">
          {{ t('settingsTitle') }}
        </button>
      </template>
      <template v-else>
        <span>{{ t('quickMatchesNoPinnedHint') }}</span>
        <RouterLink to="/tournament" class="queue-empty__cta">
          {{ t('menuTournament') }}
        </RouterLink>
      </template>
    </div>

    <div v-else-if="!isTourDemo && activeSourceList.length === 0" class="queue-empty">
      <QIcon name="hourglass_empty" size="20px" class="queue-empty__icon" />
      <span>
        {{
          activeTab === 'streamQueue' ? t('quickMatchesStreamEmpty') : t('quickMatchesNoPlayable')
        }}
      </span>
    </div>

    <div v-else-if="!isTourDemo && visibleMatches.length === 0" class="queue-empty">
      <span>{{ t('quickMatchesNoSearchResults') }}</span>
      <QBtn
        v-if="hasActiveFilters"
        flat
        dense
        no-caps
        size="sm"
        color="primary"
        icon="filter_alt_off"
        :label="t('quickMatchesClearFilters')"
        @click="clearFilters"
      />
    </div>

    <div v-else class="queue-list">
      <TransitionGroup name="quick-matches">
        <QuickMatchItem
          v-for="item in displayedMatches"
          :key="item.match.id"
          :match="item.match"
          :stream-badge="item.streamName"
          :station-badge="item.stationName"
          :is-new="isTourDemo ? false : isItemNew(item.match.id)"
          :availability="item.availability"
        />
      </TransitionGroup>
    </div>

    <ReportHistoryDialog v-model="isHistoryDialogOpen" />
  </div>
</template>

<style scoped lang="scss">
.queue-deck {
  display: flex;
  flex-direction: column;
  gap: 10px;
  height: 100%;
  overflow: hidden;
  max-width: 100%;
}

.queue-deck__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.queue-deck__title-group {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.queue-deck__title {
  font-size: 0.88rem;
  font-weight: 600;
  color: var(--text-base);
  letter-spacing: 0.01em;
}

.queue-deck__count {
  font-size: 0.66rem;
  padding: 1px 6px;
}

.queue-deck__toolbar {
  display: flex;
  align-items: center;
  gap: 2px;
  flex-shrink: 0;
}

.queue-segmented {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 4px;
  padding: 4px;
  border-radius: 9px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
}

.queue-segmented__btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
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

  &.is-active {
    background: var(--bg-primary-transparent);
    color: var(--q-primary);
    border-color: rgba(230, 107, 60, 0.45);
  }
}

.queue-segmented__count {
  font-family: var(--font-mono);
  font-size: 0.66rem;
  padding: 1px 5px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.06);
  color: var(--text-muted);

  .is-active & {
    background: rgba(230, 107, 60, 0.22);
    color: var(--q-primary);
  }

  &.is-highlighted {
    color: var(--q-primary);
  }
}

.queue-filters {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}

.queue-filters__search {
  flex: 1 1 120px;
  min-width: 110px;
}

.queue-filters__station {
  min-width: 92px;
  max-width: 130px;
}

.ready-filter-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  height: 34px;
  padding: 0 10px;
  border-radius: 8px;
  border: 1px solid var(--border-subtle);
  background: rgba(255, 255, 255, 0.032);
  color: var(--text-muted);
  font-size: 0.74rem;
  font-weight: 600;
  white-space: nowrap;
  cursor: pointer;
  transition:
    background-color 0.18s ease,
    border-color 0.18s ease,
    color 0.18s ease;

  &:hover:not(.is-active) {
    border-color: var(--border-medium);
    color: var(--text-base);
    background: rgba(255, 255, 255, 0.07);
  }

  &.is-active {
    background: rgba(76, 175, 80, 0.16);
    border-color: rgba(76, 175, 80, 0.5);
    color: #81c784;
  }
}

.queue-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
  flex: 1;
  max-height: 260px;
  overflow-y: auto;
  overflow-x: hidden;
  padding-right: 2px;
}

.queue-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 20px 14px;
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.18);
  border: 1px dashed var(--border-subtle);
  color: var(--text-muted);
  font-size: 0.78rem;
  text-align: center;
}

.queue-empty__icon {
  opacity: 0.5;
}

.queue-empty__cta {
  background: transparent;
  border: 0;
  padding: 2px 6px;
  font: inherit;
  font-weight: 600;
  color: var(--q-primary);
  text-decoration: none;
  cursor: pointer;

  &:hover {
    text-decoration: underline;
  }
}
</style>
