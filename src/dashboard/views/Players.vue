<script setup lang="ts">
import { useHead } from '@unhead/vue';
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import { detectDuplicatePlayerGroups, type DuplicatePlayerGroup } from '@/shared/players';
import type { Schemas } from '@/types';
import { useCountryOptions } from '../composables/useCountryFilter';
import { useDashboardUi } from '../composables/useDashboardUi';
import { useProviderIntegrations } from '../composables/useIntegration';
import { useNotify } from '../composables/useNotify';
import { locale, t } from '../i18n';
import { usePlayerHistoryStore } from '../stores/player-history';
import { usePlayersStore } from '../stores/players';
import { useConfirmDialog } from '../composables/useConfirmDialog';
import { getFlagSvgUrl } from '../util/flags';
import { TOUR_DEMO_PLAYERS } from '../util/tour-demo-data';
import PlayerTable, { type PlayerRow } from '../components/players/PlayerTable.vue';
import PlayerEditDialog from '../components/players/PlayerEditDialog.vue';
import PlayerBackupDialog from '../components/players/PlayerBackupDialog.vue';
import PlayerTournamentImportDialog from '../components/players/PlayerTournamentImportDialog.vue';
import PlayerImportPickerDialog from '../components/players/PlayerImportPickerDialog.vue';
import PlayerMergeDialog from '../components/players/PlayerMergeDialog.vue';

defineOptions({ name: 'PlayersView' });

useHead(() => ({ title: t('menuPlayers') }));

type PlayersMap = Schemas.Players;
type Player = PlayersMap[string];

const playersStore = usePlayersStore();
const playerHistoryStore = usePlayerHistoryStore();
const { confirmAction } = useConfirmDialog();
const ux = useDashboardUi();
const { notifySuccess } = useNotify();

let tourTimer: ReturnType<typeof setTimeout> | null = null;

onMounted(() => {
  void playerHistoryStore.loadSummary();
  if (!ux.hasCompletedTour('players')) {
    tourTimer = setTimeout(() => {
      tourTimer = null;
      ux.maybeAutoStartTour('players');
    }, 350);
  }
});

onUnmounted(() => {
  if (tourTimer !== null) {
    clearTimeout(tourTimer);
    tourTimer = null;
  }
});

const selectedRows = ref<PlayerRow[]>([]);

const { startgg, challonge } = useProviderIntegrations(playersStore);

const playerTournaments = (id: string) => playersStore.getPlayerTournaments(id);

const playerSources = (id: string): ('startgg' | 'challonge')[] => {
  const sources: ('startgg' | 'challonge')[] = [];
  const participations = playerTournaments(id);
  if (
    participations.some((entry) => entry.source === 'startgg') ||
    playersStore.players[id]?.startggId
  ) {
    sources.push('startgg');
  }
  if (
    participations.some((entry) => entry.source === 'challonge') ||
    playersStore.players[id]?.challongeId
  ) {
    sources.push('challonge');
  }
  return sources;
};

const isTournamentOnly = (id: string): boolean => playersStore.isTournamentOnly(id);

const formatExpiresAt = (ts: number): string =>
  new Date(ts * 1000).toLocaleDateString(locale.value, {
    month: 'short',
    day: 'numeric',
    year: 'numeric',
  });

const isTourDemo = computed(
  () => ux.activeTourId.value === 'players' && playersStore.rows.length === 0,
);

const displayedRows = computed<PlayerRow[]>(() =>
  isTourDemo.value ? [...TOUR_DEMO_PLAYERS] : playersStore.rows,
);

const totalPlayersCount = computed(() => displayedRows.value.length);
const tournamentOnlyPlayerIds = computed(() =>
  isTourDemo.value ? [] : playersStore.rows.filter((r) => isTournamentOnly(r.id)).map((r) => r.id),
);
const tournamentOnlyCount = computed(() => tournamentOnlyPlayerIds.value.length);
const savedPlayersCount = computed(() => totalPlayersCount.value - tournamentOnlyCount.value);
const linkedPlayersCount = computed(
  () => displayedRows.value.filter((r) => Boolean(r.startggId || r.challongeId)).length,
);
const canSyncHistory = computed(() =>
  Boolean(startgg.hasTokenConfigured || challonge.hasTokenConfigured),
);

watch(
  canSyncHistory,
  (connected) => {
    if (connected) {
      void playerHistoryStore.ensureAutoSynced();
    }
  },
  { immediate: true },
);

const isImportSetupDialogOpen = ref(false);
const isBackupDialogOpen = ref(false);
const isPlayerEditDialogOpen = ref(false);
const editingPlayerId = ref<string | null>(null);
const editingPlayerData = ref<PlayerRow | null>(null);

const openCreateDialog = () => {
  editingPlayerId.value = null;
  editingPlayerData.value = null;
  isPlayerEditDialogOpen.value = true;
};

const openEditDialog = (row: PlayerRow) => {
  editingPlayerId.value = row.id;
  editingPlayerData.value = row;
  isPlayerEditDialogOpen.value = true;
};

const handleSelectPlayerFromDialog = (targetId: string) => {
  const row = playersStore.rows.find((r) => r.id === targetId);
  if (!row) return;
  editingPlayerId.value = row.id;
  editingPlayerData.value = row;
};

const handleSavePlayer = ({ id, player }: { id: string; player: Player; keepOpen?: boolean }) => {
  playersStore.upsertPlayer(id, player);
  notifySuccess(t('playersSavedToast'));
};

const handleImportBackup = ({
  players,
  mode,
}: {
  players: PlayersMap;
  mode: 'merge' | 'replace';
}) => {
  const result = playersStore.importPlayersBatch(players, mode);
  selectedRows.value = [];
  if (mode === 'replace') {
    notifySuccess(t('playersBackupImportedReplace', { count: result.total }));
  } else {
    notifySuccess(
      t('playersBackupImportedMerge', { added: result.added, updated: result.updated }),
    );
  }
};

const requestDeletePlayer = async (row: PlayerRow) => {
  const confirmed = await confirmAction({
    title: t('playersDeleteSure'),
    message: t('playersDeleteConfirm', {
      name: row.gamertag || t('playersDeleteFallback'),
    }),
    destructive: true,
  });
  if (!confirmed) return;

  playersStore.removePlayer(row.id);
  selectedRows.value = selectedRows.value.filter((r) => r.id !== row.id);
};

const saveSinglePlayerToRoster = (id: string) => {
  playersStore.saveToRoster([id]);
  notifySuccess(t('playersSavedToRosterOneToast'));
};

const saveAllTournamentPlayers = () => {
  const ids = tournamentOnlyPlayerIds.value;
  if (ids.length === 0) return;
  playersStore.saveToRoster(ids);
  notifySuccess(t('playersSavedToRosterManyToast', { count: ids.length }));
};

const bulkSaveSelectedToRoster = () => {
  const ids = selectedRows.value.filter((r) => isTournamentOnly(r.id)).map((r) => r.id);
  if (ids.length === 0) return;
  playersStore.saveToRoster(ids);
  notifySuccess(t('playersSavedToRosterManyToast', { count: ids.length }));
  selectedRows.value = [];
};

const isBulkTeamDialogOpen = ref(false);
const bulkTeamInput = ref('');

const openBulkTeamDialog = () => {
  bulkTeamInput.value = '';
  isBulkTeamDialogOpen.value = true;
};

const saveBulkTeam = () => {
  const ids = selectedRows.value.map((r) => r.id);
  playersStore.bulkSetTeam(ids, bulkTeamInput.value.trim());
  notifySuccess(t('playersBulkTeamUpdatedToast', { count: ids.length }));
  isBulkTeamDialogOpen.value = false;
  selectedRows.value = [];
};

const isBulkCountryDialogOpen = ref(false);
const bulkCountryInput = ref('');
const { filteredCountryOptions, filterCountries: filterBulkCountries } = useCountryOptions();

const openBulkCountryDialog = () => {
  bulkCountryInput.value = '';
  isBulkCountryDialogOpen.value = true;
};

const saveBulkCountry = () => {
  const ids = selectedRows.value.map((r) => r.id);
  playersStore.bulkSetCountry(ids, bulkCountryInput.value || '');
  notifySuccess(t('playersBulkCountryUpdatedToast', { count: ids.length }));
  isBulkCountryDialogOpen.value = false;
  selectedRows.value = [];
};

const requestBulkDelete = async () => {
  const count = selectedRows.value.length;
  const confirmed = await confirmAction({
    title: t('playersBulkDelete'),
    message: t('playersBulkDeleteSure', { count }),
    destructive: true,
  });
  if (!confirmed) return;

  playersStore.bulkRemovePlayers(selectedRows.value.map((r) => r.id));
  selectedRows.value = [];
};

const isMergeDialogOpen = ref(false);
const isManualMergeMode = ref(false);
const manualMergeGroups = ref<DuplicatePlayerGroup[]>([]);

const detectedDuplicateGroups = computed<DuplicatePlayerGroup[]>(() =>
  detectDuplicatePlayerGroups(playersStore.rows, isTournamentOnly),
);

const activeMergeGroups = computed<DuplicatePlayerGroup[]>(() =>
  isManualMergeMode.value ? manualMergeGroups.value : detectedDuplicateGroups.value,
);

const openAutoDuplicatesDialog = () => {
  isManualMergeMode.value = false;
  isMergeDialogOpen.value = true;
};

const openManualMergeDialog = () => {
  if (selectedRows.value.length < 2) return;
  const sorted = [...selectedRows.value].sort((a, b) => {
    const aTournamentOnly = isTournamentOnly(a.id) ? 1 : 0;
    const bTournamentOnly = isTournamentOnly(b.id) ? 1 : 0;
    return aTournamentOnly - bTournamentOnly;
  });
  manualMergeGroups.value = [
    {
      normalizedTag: '__manual__',
      suggestedPrimaryId: sorted[0]!.id,
      candidates: sorted,
    },
  ];
  isManualMergeMode.value = true;
  isMergeDialogOpen.value = true;
};

const handleMergeGroup = ({ targetId, sourceIds }: { targetId: string; sourceIds: string[] }) => {
  playersStore.mergePlayers(targetId, sourceIds);
  selectedRows.value = selectedRows.value.filter((r) => !sourceIds.includes(r.id));

  if (isManualMergeMode.value || detectedDuplicateGroups.value.length === 0) {
    isMergeDialogOpen.value = false;
    selectedRows.value = [];
  }
  notifySuccess(t('playersMergedToast'));
};

const handleMergeAll = (groups: { targetId: string; sourceIds: string[] }[]) => {
  playersStore.bulkMergePlayers(groups);
  selectedRows.value = [];
  isMergeDialogOpen.value = false;
  notifySuccess(t('playersMergedAllToast', { count: groups.length }));
};
</script>

<template>
  <QPage class="app-page">
    <div class="players-content app-page__inner">
      <QCard
        class="glass-panel card-accent-top summary-bar dashboard-stagger-1"
        data-tour="players-summary"
      >
        <div class="summary-bar__inner">
          <div class="summary-bar__chips">
            <span class="app-chip app-chip--primary app-chip--mono summary-stat-chip">
              <QIcon name="groups" size="14px" />
              <span>{{ t('playersSummaryTotal', { count: totalPlayersCount }) }}</span>
            </span>

            <span class="app-chip app-chip--positive app-chip--mono summary-stat-chip">
              <QIcon name="verified_user" size="14px" />
              <span>{{ t('playersSummarySaved', { count: savedPlayersCount }) }}</span>
            </span>

            <span
              v-if="tournamentOnlyCount > 0"
              class="app-chip app-chip--mono summary-stat-chip summary-stat-chip--tournament"
            >
              <QIcon name="emoji_events" size="14px" />
              <span>{{ t('playersSummaryTournament', { count: tournamentOnlyCount }) }}</span>
            </span>

            <span
              v-if="linkedPlayersCount > 0"
              class="app-chip app-chip--neutral app-chip--mono summary-stat-chip"
            >
              <QIcon name="link" size="14px" />
              <span>{{ t('playersSummaryLinked', { count: linkedPlayersCount }) }}</span>
            </span>
          </div>

          <div
            v-if="tournamentOnlyCount > 0"
            class="summary-bar__actions row items-center q-gutter-xs"
          >
            <QBtn
              flat
              dense
              no-caps
              color="info"
              icon="bookmark_add"
              :label="t('playersSaveAllTournamentBtn', { count: tournamentOnlyCount })"
              class="summary-action-btn"
              @click="saveAllTournamentPlayers"
            />
          </div>
        </div>
      </QCard>

      <PlayerTournamentImportDialog
        v-model="isImportSetupDialogOpen"
        :startgg="startgg"
        :challonge="challonge"
        :startgg-slug="startgg.selectedTournamentSlug"
        :challonge-slug="challonge.selectedTournamentSlug"
        @update:startgg-slug="startgg.selectedTournamentSlug = $event"
        @update:challonge-slug="challonge.selectedTournamentSlug = $event"
      />

      <PlayerBackupDialog
        v-model="isBackupDialogOpen"
        :players="playersStore.players"
        :rows="playersStore.rows"
        :selected-rows="selectedRows"
        @imported="handleImportBackup"
      />

      <div class="col-12 players-main-column" data-tour="players-table">
        <PlayerTable
          :rows="displayedRows"
          :selected="selectedRows"
          :duplicate-count="detectedDuplicateGroups.length"
          :is-tournament-only="isTournamentOnly"
          :player-tournaments="playerTournaments"
          :active-tournaments="playersStore.activeTournaments"
          :player-sources="playerSources"
          :format-expires-at="formatExpiresAt"
          @update:selected="selectedRows = $event"
          @new-player="openCreateDialog"
          @import-tournament="isImportSetupDialogOpen = true"
          @open-backup="isBackupDialogOpen = true"
          @edit-player="openEditDialog"
          @delete-player="requestDeletePlayer"
          @save-to-roster="saveSinglePlayerToRoster"
          @bulk-save-to-roster="bulkSaveSelectedToRoster"
          @bulk-team="openBulkTeamDialog"
          @bulk-country="openBulkCountryDialog"
          @bulk-merge="openManualMergeDialog"
          @bulk-delete="requestBulkDelete"
          @review-duplicates="openAutoDuplicatesDialog"
        />
      </div>
    </div>

    <PlayerEditDialog
      v-model="isPlayerEditDialogOpen"
      :editing-id="editingPlayerId"
      :initial-player="editingPlayerData"
      :is-tournament-only="editingPlayerId ? isTournamentOnly(editingPlayerId) : false"
      :tournaments="editingPlayerId ? playerTournaments(editingPlayerId) : []"
      :format-expires-at="formatExpiresAt"
      :startgg-connected="startgg.hasTokenConfigured"
      :challonge-connected="challonge.hasTokenConfigured"
      @save="handleSavePlayer"
      @save-to-roster="saveSinglePlayerToRoster"
      @select-player="handleSelectPlayerFromDialog"
    />

    <PlayerImportPickerDialog
      v-model="startgg.importDialogOpen"
      v-model:selected-ids="startgg.selectedPlayerIds"
      :tournament-name="startgg.importingTournament?.name"
      provider-label="start.gg"
      :loading="startgg.loadingPlayers"
      :players="startgg.players"
      :existence-map="startgg.playerExistenceMap"
      @confirm="startgg.importSelectedPlayers($event)"
    />

    <PlayerImportPickerDialog
      v-model="challonge.importDialogOpen"
      v-model:selected-ids="challonge.selectedPlayerIds"
      :tournament-name="challonge.importingTournament?.name"
      provider-label="Challonge"
      :loading="challonge.loadingPlayers"
      :players="challonge.players"
      :existence-map="challonge.playerExistenceMap"
      @confirm="challonge.importSelectedPlayers($event)"
    />

    <QDialog v-model="isBulkTeamDialogOpen" backdrop-filter="blur(4px) brightness(60%)">
      <QCard class="players-dialog players-dialog--sm glass-panel card-accent-top">
        <div class="players-dialog__header">
          <div class="text-subtitle1 text-weight-bold">
            {{ t('playersBulkSetTeam') }}
          </div>
          <QBtn v-close-popup flat round dense size="sm" icon="close" color="grey-5" />
        </div>
        <div class="players-dialog__body">
          <QInput
            v-model="bulkTeamInput"
            :label="t('playersLabelTeam')"
            outlined
            dense
            color="primary"
            class="desk-field"
            autofocus
            @keyup.enter="saveBulkTeam"
          />
        </div>
        <div class="players-dialog__footer">
          <QBtn
            flat
            no-caps
            :label="t('playersBtnCancel')"
            color="grey-5"
            @click="isBulkTeamDialogOpen = false"
          />
          <QBtn
            unelevated
            no-caps
            color="primary"
            :label="t('playersBtnSave')"
            class="primary-action-btn"
            @click="saveBulkTeam"
          />
        </div>
      </QCard>
    </QDialog>

    <QDialog v-model="isBulkCountryDialogOpen" backdrop-filter="blur(4px) brightness(60%)">
      <QCard class="players-dialog players-dialog--sm glass-panel card-accent-top">
        <div class="players-dialog__header">
          <div class="text-subtitle1 text-weight-bold">
            {{ t('playersBulkSetCountry') }}
          </div>
          <QBtn v-close-popup flat round dense size="sm" icon="close" color="grey-5" />
        </div>
        <div class="players-dialog__body">
          <QSelect
            v-model="bulkCountryInput"
            :options="filteredCountryOptions"
            option-value="value"
            option-label="label"
            emit-value
            map-options
            use-input
            input-debounce="0"
            hide-selected
            fill-input
            clearable
            outlined
            dense
            options-dense
            color="primary"
            popup-content-class="glass-panel glass-dropdown"
            class="desk-field"
            :label="t('playersLabelCountry')"
            @filter="filterBulkCountries"
          >
            <template #option="scope">
              <QItem v-bind="scope.itemProps">
                <QItemSection avatar style="min-width: 24px; padding-right: 8px">
                  <img
                    v-if="getFlagSvgUrl(scope.opt.value)"
                    :src="getFlagSvgUrl(scope.opt.value)!"
                    :alt="scope.opt.value"
                    loading="lazy"
                    decoding="async"
                    style="width: 18px; height: 13px; border-radius: 2px; object-fit: cover"
                  />
                </QItemSection>
                <QItemSection>
                  <QItemLabel>{{ scope.opt.label }}</QItemLabel>
                </QItemSection>
              </QItem>
            </template>
          </QSelect>
        </div>
        <div class="players-dialog__footer">
          <QBtn
            flat
            no-caps
            :label="t('playersBtnCancel')"
            color="grey-5"
            @click="isBulkCountryDialogOpen = false"
          />
          <QBtn
            unelevated
            no-caps
            color="primary"
            :label="t('playersBtnSave')"
            class="primary-action-btn"
            @click="saveBulkCountry"
          />
        </div>
      </QCard>
    </QDialog>

    <PlayerMergeDialog
      v-model="isMergeDialogOpen"
      :groups="activeMergeGroups"
      :is-tournament-only="isTournamentOnly"
      :player-tournaments="playerTournaments"
      :is-manual-mode="isManualMergeMode"
      @merge-group="handleMergeGroup"
      @merge-all="handleMergeAll"
    />
  </QPage>
</template>

<style scoped>
.players-main-column {
  min-width: 0;
  flex: 1 1 auto;
}

.players-dialog {
  min-width: 320px;
  width: min(720px, 90vw);
  border-radius: 12px !important;
}

.players-dialog--sm {
  width: min(440px, 90vw);
}

.players-dialog__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 14px 18px 12px;
  border-bottom: 1px solid var(--border-subtle);
}

.players-dialog__body {
  padding: 16px 18px;
}

.players-dialog__footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 12px 18px 16px;
  border-top: 1px solid var(--border-subtle);
}

.players-content {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.summary-bar {
  border-radius: 10px !important;
}

.summary-bar__inner {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px 16px;
  padding: 10px 16px;
}

.summary-bar__chips {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.summary-stat-chip {
  font-size: 0.74rem;
  padding: 4px 10px;
  gap: 6px;
}

.summary-stat-chip--tournament {
  background: rgba(33, 150, 243, 0.14);
  border: 1px solid rgba(33, 150, 243, 0.35);
  color: #90caf9;
}

.summary-action-btn {
  padding: 0 10px;
  min-height: 30px;
  font-size: 0.78rem;
  font-weight: 600;
}
</style>
