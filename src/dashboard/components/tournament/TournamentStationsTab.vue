<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import type { BracketSet, TournamentStation } from '@/types';
import { useBracketStore } from '../../stores/bracket';
import { useConfirmDialog } from '../../composables/useConfirmDialog';
import { formatBracketPlayerName, useMatchCoverage } from '../../composables/useMatchCoverage';
import { t } from '../../i18n';

defineOptions({ name: 'TournamentStationsTab' });

const bracketStore = useBracketStore();
const { coverMatchSet } = useMatchCoverage();
const { confirmAction } = useConfirmDialog();

const isLoading = ref(false);
const isCreating = ref(false);
const deletingId = ref<string | null>(null);
const newStationName = ref('');
const newStationStreamUrl = ref('');
const newStartggNumber = ref<number | null>(null);

const isStartgg = computed(() => bracketStore.provider === 'startgg');
const isChallonge = computed(() => bracketStore.provider === 'challonge');
const currentSlug = computed(
  () => bracketStore.challongeTournamentSlug || bracketStore.attached.tournamentSlug || '',
);

const refreshStations = async () => {
  isLoading.value = true;
  try {
    await bracketStore.fetchTournamentStations();
  } finally {
    isLoading.value = false;
  }
};

onMounted(() => {
  if (bracketStore.tournamentStations.length === 0) {
    void refreshStations();
  }
  const nextNum =
    bracketStore.tournamentStations.reduce((max, s) => Math.max(max, s.number ?? 0), 0) + 1;
  newStartggNumber.value = nextNum;
});

const assignableMatches = computed<BracketSet[]>(() =>
  bracketStore.matches.filter(
    (m) => m.state !== 'completed' && Boolean(m.player1?.id && m.player2?.id),
  ),
);

const assignedMatchByStationId = computed(() => {
  const matchById = new Map<string, BracketSet>();
  const activeMatchByStationName = new Map<string, BracketSet>();

  for (const match of bracketStore.matches) {
    matchById.set(match.id, match);
    if (match.state === 'completed') continue;
    const info = bracketStore.getMatchStationAndStream(match);
    const normalized = info.stationName?.trim().toLowerCase();
    if (normalized && !activeMatchByStationName.has(normalized)) {
      activeMatchByStationName.set(normalized, match);
    }
  }

  const map = new Map<string, BracketSet | null>();
  for (const station of bracketStore.tournamentStations) {
    if (station.matchId) {
      const byId = matchById.get(station.matchId);
      if (byId) {
        map.set(station.id, byId);
        continue;
      }
    }
    const lower = station.name.trim().toLowerCase();
    map.set(station.id, activeMatchByStationName.get(lower) ?? null);
  }
  return map;
});

const stationEntries = computed(() =>
  bracketStore.tournamentStations.map((station) => ({
    station,
    assignedMatch: assignedMatchByStationId.value.get(station.id) ?? null,
  })),
);

const handleCreateStation = async () => {
  if (isCreating.value) return;
  isCreating.value = true;
  try {
    if (isStartgg.value) {
      const num = Number(newStartggNumber.value);
      if (!Number.isFinite(num) || num <= 0) return;
      const created = await bracketStore.createStartggStation(Math.floor(num));
      if (created) {
        const nextNum =
          bracketStore.tournamentStations.reduce((max, s) => Math.max(max, s.number ?? 0), 0) + 1;
        newStartggNumber.value = nextNum;
      }
    } else if (isChallonge.value && currentSlug.value) {
      const name = newStationName.value.trim();
      if (!name) return;
      const created = await bracketStore.createChallongeStation(
        currentSlug.value,
        name,
        newStationStreamUrl.value.trim() || undefined,
      );
      if (created) {
        newStationName.value = '';
        newStationStreamUrl.value = '';
      }
    }
  } finally {
    isCreating.value = false;
  }
};

const confirmDeleteStation = async (station: TournamentStation) => {
  const confirmed = await confirmAction({
    title: t('stationsDeleteConfirmTitle'),
    message: t('stationsDeleteConfirmMsg', { name: station.name }),
    cancelLabel: t('cancel'),
    confirmLabel: t('stationsDeleteBtn'),
    destructive: true,
  });
  if (!confirmed) return;

  deletingId.value = station.id;
  try {
    if (isStartgg.value) {
      await bracketStore.deleteStartggStation(station.id);
    } else if (isChallonge.value && currentSlug.value) {
      await bracketStore.deleteChallongeStation(currentSlug.value, station.id);
    }
  } finally {
    deletingId.value = null;
  }
};

const assignMatchToStation = async (station: TournamentStation, matchId: string) => {
  await bracketStore.setMatchStation(matchId, station.name);
};

const clearStationMatch = async (matchId: string) => {
  await bracketStore.setMatchStation(matchId, null);
};

const occupiedCount = computed(() => {
  let count = 0;
  for (const assigned of assignedMatchByStationId.value.values()) {
    if (assigned) count += 1;
  }
  return count;
});
</script>

<template>
  <div class="stations-tab">
    <div class="row items-center justify-between q-mb-md wrap q-gutter-sm">
      <div class="row items-center q-gutter-sm">
        <QIcon name="desktop_windows" color="primary" size="22px" />
        <div>
          <div class="text-subtitle1 text-weight-bold">
            {{ t('hubTabStations') }}
          </div>
          <div class="text-caption text-grey-5">
            {{
              t('stationsSubtitle', {
                occupied: occupiedCount,
                total: bracketStore.tournamentStations.length,
              })
            }}
          </div>
        </div>
      </div>

      <QBtn
        flat
        round
        dense
        icon="refresh"
        class="subtle-action-btn"
        :loading="isLoading"
        @click="refreshStations"
      >
        <QTooltip class="glass-tooltip">
          {{ t('stationsRefreshTooltip') }}
        </QTooltip>
      </QBtn>
    </div>

    <div class="station-create-bar q-pa-sm q-mb-md">
      <div v-if="isStartgg" class="row items-center q-gutter-sm wrap">
        <QInput
          v-model.number="newStartggNumber"
          type="number"
          min="1"
          dense
          outlined
          color="primary"
          :label="t('stationsNumberLabel')"
          class="desk-field desk-field--compact"
          style="width: 160px"
          @keydown.enter="handleCreateStation"
        />
        <QBtn
          unelevated
          no-caps
          color="primary"
          icon="add"
          :label="t('stationsAddBtn')"
          class="primary-action-btn station-add-btn"
          :loading="isCreating"
          :disable="!newStartggNumber || newStartggNumber <= 0"
          @click="handleCreateStation"
        />
        <span class="text-caption text-grey-5 q-ml-xs">
          {{ t('stationsStartggHint') }}
        </span>
      </div>

      <div v-else-if="isChallonge" class="row items-center q-gutter-sm wrap">
        <QInput
          v-model="newStationName"
          dense
          outlined
          color="primary"
          :label="t('stationsNameLabel')"
          :placeholder="t('stationsNamePlaceholder')"
          class="desk-field desk-field--compact col-grow"
          style="min-width: 180px"
          @keydown.enter="handleCreateStation"
        />
        <QInput
          v-model="newStationStreamUrl"
          dense
          outlined
          color="primary"
          :label="t('stationsStreamUrlLabel')"
          :placeholder="t('stationsStreamUrlPlaceholder')"
          class="desk-field desk-field--compact col-grow"
          style="min-width: 220px"
          @keydown.enter="handleCreateStation"
        />
        <QBtn
          unelevated
          no-caps
          color="primary"
          icon="add"
          :label="t('stationsAddBtn')"
          class="primary-action-btn station-add-btn"
          :loading="isCreating"
          :disable="!newStationName.trim()"
          @click="handleCreateStation"
        />
      </div>
    </div>

    <div
      v-if="isLoading && bracketStore.tournamentStations.length === 0"
      class="row justify-center q-pa-xl"
    >
      <QSpinner color="primary" size="3em" />
    </div>

    <div
      v-else-if="bracketStore.tournamentStations.length === 0"
      class="column items-center justify-center q-py-xl empty-surface-panel text-center"
    >
      <QIcon name="desktop_windows" size="54px" color="grey-7" class="q-mb-md" />
      <div class="text-subtitle1 text-grey-4 q-mb-xs">
        {{ t('stationsEmptyTitle') }}
      </div>
      <div class="text-caption text-grey-6" style="max-width: 420px">
        {{ t('stationsEmptyDesc') }}
      </div>
    </div>

    <div v-else class="stations-grid">
      <QCard
        v-for="{ station, assignedMatch } in stationEntries"
        :key="station.id"
        flat
        class="station-card"
        :class="{ 'station-card--busy': Boolean(assignedMatch) }"
      >
        <QCardSection class="q-pb-sm">
          <div class="row items-center justify-between no-wrap q-gutter-x-xs">
            <div class="row items-center no-wrap q-gutter-x-sm min-w-0">
              <QIcon
                name="desktop_windows"
                :color="assignedMatch ? 'primary' : 'grey-5'"
                size="18px"
              />
              <div class="text-subtitle2 text-weight-bold ellipsis">
                {{ station.name }}
              </div>
            </div>
            <div class="row items-center no-wrap q-gutter-x-xs">
              <span
                class="app-chip"
                :class="assignedMatch ? 'app-chip--primary' : 'app-chip--positive'"
              >
                {{ assignedMatch ? t('stationsStatusOccupied') : t('stationsStatusFree') }}
              </span>
              <QBtn
                flat
                round
                dense
                size="xs"
                icon="delete_outline"
                color="grey-5"
                :loading="deletingId === station.id"
                @click="confirmDeleteStation(station)"
              >
                <QTooltip class="glass-tooltip">
                  {{ t('stationsDeleteBtn') }}
                </QTooltip>
              </QBtn>
            </div>
          </div>

          <div v-if="station.streamUrl" class="text-caption text-primary ellipsis q-mt-xs">
            <QIcon name="live_tv" size="13px" class="q-mr-xs" />
            {{ station.streamUrl }}
          </div>
        </QCardSection>

        <QSeparator />

        <QCardSection class="q-py-sm col-grow">
          <template v-if="assignedMatch">
            <div class="text-caption text-grey-5 ellipsis q-mb-xs">
              {{ assignedMatch.fullRoundText }}
            </div>
            <div class="station-match-box q-pa-xs">
              <div class="text-body2 text-weight-medium ellipsis">
                {{ formatBracketPlayerName(assignedMatch.player1) }}
              </div>
              <div class="text-caption text-primary text-weight-bold">vs</div>
              <div class="text-body2 text-weight-medium ellipsis">
                {{ formatBracketPlayerName(assignedMatch.player2) }}
              </div>
            </div>
          </template>
          <div v-else class="text-caption text-grey-6 q-py-sm text-center">
            {{ t('stationsNoMatchAssigned') }}
          </div>
        </QCardSection>

        <QCardActions class="q-px-sm q-pb-sm q-pt-none justify-between">
          <QBtn
            v-if="assignedMatch"
            unelevated
            dense
            no-caps
            size="sm"
            :color="bracketStore.activeMatchId === assignedMatch.id ? 'positive' : 'primary'"
            :icon="bracketStore.activeMatchId === assignedMatch.id ? 'check' : 'videocam'"
            :label="
              bracketStore.activeMatchId === assignedMatch.id
                ? t('streamQueueActiveOnScoreboard')
                : t('bracketCover')
            "
            @click="coverMatchSet(assignedMatch)"
          />

          <QBtnDropdown
            outline
            dense
            no-caps
            size="sm"
            color="grey-4"
            icon="swap_horiz"
            :label="assignedMatch ? t('stationsReassignBtn') : t('stationsAssignMatchBtn')"
            class="subtle-action-btn"
            content-class="glass-panel glass-dropdown"
          >
            <QList dense style="min-width: 240px; max-height: 280px">
              <QItem v-if="assignableMatches.length === 0" disable>
                <QItemSection class="text-caption text-grey-5">
                  {{ t('quickMatchesNoPlayable') }}
                </QItemSection>
              </QItem>
              <QItem
                v-for="m in assignableMatches"
                :key="m.id"
                v-close-popup
                clickable
                @click="assignMatchToStation(station, m.id)"
              >
                <QItemSection>
                  <QItemLabel class="ellipsis text-weight-medium">
                    {{ formatBracketPlayerName(m.player1) }} vs
                    {{ formatBracketPlayerName(m.player2) }}
                  </QItemLabel>
                  <QItemLabel caption class="ellipsis text-grey-5">
                    {{ m.fullRoundText }}
                  </QItemLabel>
                </QItemSection>
              </QItem>
            </QList>
          </QBtnDropdown>

          <QBtn
            v-if="isChallonge && assignedMatch"
            flat
            round
            dense
            size="sm"
            icon="link_off"
            color="grey-5"
            @click="clearStationMatch(assignedMatch.id)"
          >
            <QTooltip class="glass-tooltip">
              {{ t('stationAssignClear') }}
            </QTooltip>
          </QBtn>
        </QCardActions>
      </QCard>
    </div>
  </div>
</template>

<style scoped lang="scss">
.stations-tab {
  width: 100%;
}

.empty-surface-panel {
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
}

.station-create-bar {
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
}

.station-add-btn {
  height: 34px;
}

.stations-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(270px, 1fr));
  gap: 14px;
}

.station-card {
  display: flex;
  flex-direction: column;
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  content-visibility: auto;
  contain-intrinsic-size: auto 210px;
  transition:
    border-color 0.16s ease,
    transform 0.16s ease;

  &:hover {
    border-color: var(--border-medium);
  }

  &--busy {
    border-top: 2px solid var(--q-primary);
  }
}

.station-match-box {
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
}

.min-w-0 {
  min-width: 0;
}
</style>
