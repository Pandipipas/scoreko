<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import type { BracketStanding } from '@/types';
import { useBracketStore } from '../../stores/bracket';
import { t } from '../../i18n';

defineOptions({ name: 'TournamentStandingsTab' });

const bracketStore = useBracketStore();

const isStartgg = computed(() => bracketStore.provider === 'startgg');
const isChallonge = computed(() => bracketStore.provider === 'challonge');
const selectedEventId = ref<string>(
  bracketStore.startggEventId ||
    bracketStore.attached.startggEventId ||
    bracketStore.events[0]?.id ||
    '',
);
const searchQuery = ref('');

const loadStandings = async () => {
  if (isStartgg.value) {
    const targetId =
      selectedEventId.value ||
      bracketStore.startggEventId ||
      bracketStore.attached.startggEventId ||
      bracketStore.events[0]?.id ||
      '';
    if (!targetId) return;
    selectedEventId.value = targetId;
    await bracketStore.fetchStartggStandings(targetId);
  } else if (isChallonge.value) {
    await bracketStore.fetchChallongeStandings();
  }
};

onMounted(() => {
  void loadStandings();
});

watch(
  () => bracketStore.startggEventId,
  (newId) => {
    if (isStartgg.value && newId && newId !== selectedEventId.value) {
      selectedEventId.value = newId;
      void loadStandings();
    }
  },
);

const standings = computed<BracketStanding[]>(() => bracketStore.standings);

const podium = computed(() =>
  standings.value.filter((s) => s.placement >= 1 && s.placement <= 3).slice(0, 3),
);

const filteredStandings = computed(() => {
  const q = (searchQuery.value ?? '').trim().toLowerCase();
  if (!q) return standings.value;
  return standings.value.filter((item) => item.entrantName.toLowerCase().includes(q));
});

const formatPlacement = (placement: number): string => {
  const rem10 = placement % 10;
  const rem100 = placement % 100;
  if (rem10 === 1 && rem100 !== 11) return `${placement}st`;
  if (rem10 === 2 && rem100 !== 12) return `${placement}nd`;
  if (rem10 === 3 && rem100 !== 13) return `${placement}rd`;
  return `${placement}th`;
};

const getPlacementClass = (placement: number) => {
  if (placement === 1) return 'placement-gold';
  if (placement === 2) return 'placement-silver';
  if (placement === 3) return 'placement-bronze';
  if (placement <= 8) return 'placement-top8';
  return 'placement-default';
};
</script>

<template>
  <div class="standings-tab">
    <div class="row items-center justify-between q-mb-md wrap q-gutter-sm">
      <div class="row items-center q-gutter-sm">
        <QIcon name="emoji_events" color="primary" size="22px" />
        <div>
          <div class="text-subtitle1 text-weight-bold">
            {{ t('standingsTitle') }}
          </div>
          <div class="text-caption text-grey-5">
            {{ t('standingsSubtitle') }}
          </div>
        </div>
      </div>

      <div class="row items-center q-gutter-xs wrap">
        <QSelect
          v-if="isStartgg && bracketStore.events.length > 1"
          v-model="selectedEventId"
          :options="bracketStore.events"
          option-value="id"
          option-label="name"
          emit-value
          map-options
          dense
          options-dense
          outlined
          color="primary"
          :label="t('standingsEvent')"
          popup-content-class="glass-panel glass-dropdown"
          class="desk-field desk-field--compact"
          style="min-width: 200px"
          @update:model-value="loadStandings"
        />
        <QInput
          v-if="standings.length > 5"
          v-model="searchQuery"
          dense
          outlined
          clearable
          clear-value=""
          debounce="120"
          color="primary"
          :placeholder="t('participantsSearchPlaceholder')"
          class="desk-field desk-field--compact"
          style="width: 200px"
        >
          <template #prepend>
            <QIcon name="search" size="15px" />
          </template>
        </QInput>
        <QBtn
          flat
          round
          dense
          icon="refresh"
          class="subtle-action-btn"
          :loading="bracketStore.loadingStandings"
          @click="loadStandings"
        >
          <QTooltip class="glass-tooltip">
            {{ t('tooltipRefreshStandings') }}
          </QTooltip>
        </QBtn>
      </div>
    </div>

    <div
      v-if="bracketStore.loadingStandings && standings.length === 0"
      class="row justify-center q-pa-xl"
    >
      <QSpinner color="primary" size="3em" />
    </div>

    <div
      v-else-if="standings.length === 0"
      class="column items-center justify-center q-py-xl empty-surface-panel text-center"
    >
      <QIcon name="leaderboard" size="56px" color="grey-7" class="q-mb-md" />
      <div class="text-subtitle1 text-grey-4 q-mb-xs">
        {{ t('standingsEmpty') }}
      </div>
      <QBtn
        flat
        no-caps
        color="primary"
        icon="refresh"
        :label="t('tooltipRefreshStandings')"
        class="subtle-action-btn q-mt-sm"
        :loading="bracketStore.loadingStandings"
        @click="loadStandings"
      />
    </div>

    <template v-else>
      <div v-if="podium.length > 0 && !(searchQuery ?? '').trim()" class="podium-grid q-mb-md">
        <div
          v-for="item in podium"
          :key="`podium-${item.entrantId}`"
          class="podium-card q-pa-md"
          :class="getPlacementClass(item.placement)"
        >
          <div class="row items-center justify-between q-mb-xs">
            <span class="placement-text font-mono text-weight-bold">
              {{ formatPlacement(item.placement) }}
            </span>
            <QIcon name="emoji_events" size="20px" class="medal-icon" />
          </div>
          <div class="text-subtitle1 text-weight-bold ellipsis entrant-name">
            {{ item.entrantName }}
          </div>
          <div
            v-if="item.wins !== undefined && item.losses !== undefined"
            class="text-caption text-grey-4 font-mono q-mt-xs"
          >
            {{ item.wins }}W - {{ item.losses }}L
          </div>
        </div>
      </div>

      <div class="column q-gutter-y-xs">
        <div
          v-for="item in filteredStandings"
          :key="`${item.placement}-${item.entrantId}`"
          class="standing-row row items-center justify-between q-py-sm q-px-md"
          :class="getPlacementClass(item.placement)"
        >
          <div class="row items-center q-gutter-x-sm no-wrap col min-w-0">
            <div class="placement-indicator row items-center no-wrap">
              <span class="placement-text font-mono text-weight-bold">
                {{ formatPlacement(item.placement) }}
              </span>
              <QIcon
                v-if="item.placement <= 3"
                name="emoji_events"
                size="16px"
                class="medal-icon q-ml-xs"
              />
            </div>

            <div class="text-body2 text-weight-bold entrant-name ellipsis">
              {{ item.entrantName }}
            </div>
          </div>

          <div class="row items-center q-gutter-x-sm no-wrap col-auto">
            <span v-if="item.seed" class="text-caption text-grey-5 font-mono">
              Seed #{{ item.seed }}
            </span>
            <span
              v-if="item.wins !== undefined && item.losses !== undefined"
              class="app-chip app-chip--neutral app-chip--mono"
            >
              {{ item.wins }}W - {{ item.losses }}L
            </span>
            <QBadge
              v-if="item.isPlacementResolved === false"
              outline
              color="warning"
              class="text-caption font-mono"
            >
              {{ t('standingsInProgress') }}
            </QBadge>
          </div>
        </div>
      </div>
    </template>
  </div>
</template>

<style scoped lang="scss">
.standings-tab {
  width: 100%;
}

.empty-surface-panel {
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
}

.podium-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(190px, 1fr));
  gap: 12px;
}

.podium-card {
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
}

.standing-row {
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  content-visibility: auto;
  contain-intrinsic-size: auto 44px;
  transition:
    border-color 0.15s ease,
    background-color 0.15s ease;
  min-height: 42px;

  &:hover {
    border-color: var(--border-medium);
    background: rgba(255, 255, 255, 0.045);
  }
}

.placement-gold {
  background: linear-gradient(
    90deg,
    rgba(255, 215, 0, 0.15) 0%,
    rgba(255, 215, 0, 0.04) 100%
  ) !important;
  border-color: rgba(255, 215, 0, 0.42) !important;

  .placement-text,
  .medal-icon {
    color: #ffd700;
  }
  .entrant-name {
    color: #ffffff;
  }
}

.placement-silver {
  background: linear-gradient(
    90deg,
    rgba(192, 192, 192, 0.14) 0%,
    rgba(192, 192, 192, 0.04) 100%
  ) !important;
  border-color: rgba(192, 192, 192, 0.35) !important;

  .placement-text,
  .medal-icon {
    color: #e0e0e0;
  }
}

.placement-bronze {
  background: linear-gradient(
    90deg,
    rgba(205, 127, 50, 0.15) 0%,
    rgba(205, 127, 50, 0.04) 100%
  ) !important;
  border-color: rgba(205, 127, 50, 0.35) !important;

  .placement-text,
  .medal-icon {
    color: #ffaa66;
  }
}

.placement-top8 {
  border-left: 3px solid var(--q-primary) !important;

  .placement-text {
    color: var(--q-primary);
  }
}

.placement-default {
  .placement-text {
    color: var(--text-muted);
  }
}

.placement-indicator {
  min-width: 62px;
}

.min-w-0 {
  min-width: 0;
}
</style>
