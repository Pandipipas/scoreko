<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { Schemas } from '@/types';
import {
  getCoreTag,
  parsePlayersBackupFile,
  serializePlayersToCsv,
  type ParsedBackupResult,
} from '@/shared/players';
import { useNotify } from '../../composables/useNotify';
import { t } from '../../i18n';

defineOptions({ name: 'PlayerBackupDialog' });

type PlayersMap = Schemas.Players;
type PlayerRow = PlayersMap[string] & { id: string };

export interface Props {
  modelValue: boolean;
  players: PlayersMap;
  rows: PlayerRow[];
  selectedRows?: PlayerRow[];
}

const props = withDefaults(defineProps<Props>(), {
  selectedRows: () => [],
});

const emit = defineEmits<{
  'update:modelValue': [value: boolean];
  imported: [payload: { players: PlayersMap; mode: 'merge' | 'replace' }];
}>();

const { notifySuccess, notifyError } = useNotify();

const activeTab = ref<'export' | 'import'>('export');
const exportFormat = ref<'json' | 'csv'>('json');
const exportScope = ref<'all' | 'selected'>('all');
const importMode = ref<'merge' | 'replace'>('merge');
const fileInput = ref<HTMLInputElement | null>(null);
const selectedFileName = ref('');
const parsedBackup = ref<ParsedBackupResult | null>(null);
const parseError = ref('');

watch(
  () => props.modelValue,
  (open) => {
    if (open) {
      activeTab.value = 'export';
      exportFormat.value = 'json';
      exportScope.value = 'all';
      importMode.value = 'merge';
      selectedFileName.value = '';
      parsedBackup.value = null;
      parseError.value = '';
    }
  },
);

const rowsToExport = computed<PlayerRow[]>(() =>
  exportScope.value === 'selected' && props.selectedRows.length > 0
    ? props.selectedRows
    : props.rows,
);

const exportPlayers = () => {
  const targetRows = rowsToExport.value;
  if (exportFormat.value === 'json') {
    const map: PlayersMap = {};
    for (const row of targetRows) {
      const { id, ...player } = row;
      map[id] = player;
    }
    const blob = new Blob([JSON.stringify(map, null, 2)], { type: 'application/json' });
    triggerDownload(blob, 'players_export.json');
  } else {
    const csvContent = serializePlayersToCsv(targetRows);
    const blob = new Blob([csvContent], { type: 'text/csv;charset=utf-8;' });
    triggerDownload(blob, 'players_export.csv');
  }
  notifySuccess(t('playersBackupExported', { count: targetRows.length }));
};

const triggerDownload = (blob: Blob, filename: string) => {
  const url = URL.createObjectURL(blob);
  const link = document.createElement('a');
  link.href = url;
  link.download = filename;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
};

const triggerFileSelect = () => {
  fileInput.value?.click();
};

const handleFileChosen = async (event: Event) => {
  const target = event.target as HTMLInputElement | null;
  const file = target?.files?.[0];
  if (!file) return;

  parseError.value = '';
  parsedBackup.value = null;
  selectedFileName.value = file.name;

  try {
    const text = await file.text();
    const result = parsePlayersBackupFile(text, file.name);
    if (Object.keys(result.players).length === 0) {
      parseError.value = t('playersImportNoValidRows');
      return;
    }
    parsedBackup.value = result;
  } catch (err) {
    parseError.value =
      err instanceof Error && err.message ? err.message : t('playersImportJsonError');
    notifyError(t('playersImportJsonError'));
  } finally {
    if (target) {
      target.value = '';
    }
  }
};

const importPreviewStats = computed(() => {
  if (!parsedBackup.value) return null;
  const incomingEntries = Object.entries(parsedBackup.value.players);

  const startggIds = new Set<string>();
  const challongeIds = new Set<string>();
  const coreTags = new Set<string>();
  for (const ex of Object.values(props.players)) {
    if (ex.startggId) startggIds.add(ex.startggId);
    if (ex.challongeId) challongeIds.add(ex.challongeId);
    coreTags.add(getCoreTag(ex.gamertag));
  }

  let newCount = 0;
  let existingCount = 0;

  for (const [id, p] of incomingEntries) {
    const matchesExisting =
      Boolean(props.players[id]) ||
      (Boolean(p.startggId) && startggIds.has(p.startggId!)) ||
      (Boolean(p.challongeId) && challongeIds.has(p.challongeId!)) ||
      coreTags.has(getCoreTag(p.gamertag));

    if (matchesExisting) existingCount++;
    else newCount++;
  }

  return {
    total: incomingEntries.length,
    newCount,
    existingCount,
    invalidRows: parsedBackup.value.invalidRows,
    format: parsedBackup.value.format.toUpperCase(),
  };
});

const confirmImport = () => {
  if (!parsedBackup.value) return;
  emit('imported', {
    players: parsedBackup.value.players,
    mode: importMode.value,
  });
  emit('update:modelValue', false);
};
</script>

<template>
  <QDialog
    :model-value="modelValue"
    backdrop-filter="blur(4px) brightness(60%)"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <QCard flat bordered class="glass-panel card-accent-top backup-dialog-card">
      <div class="backup-dialog__header">
        <div>
          <div class="text-subtitle1 text-weight-bold row items-center">
            <QIcon name="import_export" size="20px" class="q-mr-xs text-primary" />
            {{ t('playersBackupHeader') }}
          </div>
          <div class="text-caption text-grey-5 q-mt-xs">
            {{ t('playersBackupSubtitle') }}
          </div>
        </div>
        <QBtn v-close-popup flat round dense size="sm" icon="close" color="grey-5" />
      </div>

      <div class="backup-dialog__tabs-wrap">
        <div class="backup-segmented" role="tablist">
          <button
            type="button"
            role="tab"
            :aria-selected="activeTab === 'export'"
            class="backup-segmented__btn"
            :class="{ 'is-active': activeTab === 'export' }"
            @click="activeTab = 'export'"
          >
            <QIcon name="file_download" size="15px" />
            <span>{{ t('playersBackupTabExport') }}</span>
          </button>
          <button
            type="button"
            role="tab"
            :aria-selected="activeTab === 'import'"
            class="backup-segmented__btn"
            :class="{ 'is-active': activeTab === 'import' }"
            @click="activeTab = 'import'"
          >
            <QIcon name="file_upload" size="15px" />
            <span>{{ t('playersBackupTabImport') }}</span>
          </button>
        </div>
      </div>

      <div v-if="activeTab === 'export'" class="backup-dialog__body">
        <div class="text-caption text-grey-4 q-mb-xs">
          {{ t('playersBackupFormatLabel') }}
        </div>
        <div class="row q-gutter-sm q-mb-md">
          <QBtn
            flat
            no-caps
            class="select-toggle-btn col"
            :class="{ 'active-selection': exportFormat === 'json' }"
            @click="exportFormat = 'json'"
          >
            <div class="column items-center q-py-xs">
              <span class="text-weight-bold">JSON</span>
              <span class="text-caption text-grey-5">{{ t('playersBackupJsonHint') }}</span>
            </div>
          </QBtn>
          <QBtn
            flat
            no-caps
            class="select-toggle-btn col"
            :class="{ 'active-selection': exportFormat === 'csv' }"
            @click="exportFormat = 'csv'"
          >
            <div class="column items-center q-py-xs">
              <span class="text-weight-bold">CSV</span>
              <span class="text-caption text-grey-5">{{ t('playersBackupCsvHint') }}</span>
            </div>
          </QBtn>
        </div>

        <div v-if="selectedRows.length > 0">
          <div class="text-caption text-grey-4 q-mb-xs">
            {{ t('playersBackupScopeLabel') }}
          </div>
          <div class="row q-gutter-sm">
            <QBtn
              flat
              no-caps
              dense
              class="select-toggle-btn col q-py-xs"
              :class="{ 'active-selection': exportScope === 'all' }"
              :label="t('playersBackupScopeAll', { count: rows.length })"
              @click="exportScope = 'all'"
            />
            <QBtn
              flat
              no-caps
              dense
              class="select-toggle-btn col q-py-xs"
              :class="{ 'active-selection': exportScope === 'selected' }"
              :label="t('playersBackupScopeSelected', { count: selectedRows.length })"
              @click="exportScope = 'selected'"
            />
          </div>
        </div>
      </div>

      <div v-else class="backup-dialog__body">
        <input
          ref="fileInput"
          type="file"
          accept=".json,.csv"
          class="hidden"
          @change="handleFileChosen"
        />

        <QBtn
          outline
          no-caps
          color="primary"
          icon="upload_file"
          class="full-width q-py-sm q-mb-md"
          :label="selectedFileName || t('playersBackupSelectFile')"
          @click="triggerFileSelect"
        />

        <div v-if="parseError" class="backup-alert backup-alert--error q-mb-md">
          <QIcon name="error_outline" size="18px" color="negative" />
          <span class="text-caption text-red-2">{{ parseError }}</span>
        </div>

        <template v-if="importPreviewStats">
          <div class="backup-preview-box q-mb-md">
            <div class="row items-center justify-between q-mb-xs">
              <span class="text-caption text-weight-bold text-white">
                {{ t('playersBackupPreviewTitle') }}
              </span>
              <span class="app-chip app-chip--primary app-chip--mono">
                {{ importPreviewStats.format }}
              </span>
            </div>
            <div class="row wrap q-gutter-sm text-caption text-grey-3">
              <span>
                {{ t('playersBackupFoundTotal', { count: importPreviewStats.total }) }}
              </span>
              <span class="text-positive">
                +{{ importPreviewStats.newCount }} {{ t('playersBackupNewCount') }}
              </span>
              <span v-if="importPreviewStats.existingCount > 0" class="text-info">
                {{ importPreviewStats.existingCount }} {{ t('playersBackupExistingCount') }}
              </span>
              <span v-if="importPreviewStats.invalidRows > 0" class="text-warning">
                {{ importPreviewStats.invalidRows }} {{ t('playersBackupSkippedCount') }}
              </span>
            </div>
          </div>

          <div class="text-caption text-grey-4 q-mb-xs">
            {{ t('playersBackupModeLabel') }}
          </div>
          <div class="column q-gutter-xs">
            <div
              class="mode-option"
              :class="{ 'mode-option--active': importMode === 'merge' }"
              @click="importMode = 'merge'"
            >
              <QRadio v-model="importMode" val="merge" dense color="primary" class="q-mr-sm" />
              <div>
                <div class="text-caption text-weight-bold text-white">
                  {{ t('playersBackupModeMerge') }}
                </div>
                <div class="text-caption text-grey-5">
                  {{ t('playersBackupModeMergeDesc') }}
                </div>
              </div>
            </div>

            <div
              class="mode-option"
              :class="{ 'mode-option--active': importMode === 'replace' }"
              @click="importMode = 'replace'"
            >
              <QRadio v-model="importMode" val="replace" dense color="negative" class="q-mr-sm" />
              <div>
                <div class="text-caption text-weight-bold text-red-3">
                  {{ t('playersBackupModeReplace') }}
                </div>
                <div class="text-caption text-grey-5">
                  {{ t('playersBackupModeReplaceDesc') }}
                </div>
              </div>
            </div>
          </div>
        </template>
      </div>

      <div class="backup-dialog__footer">
        <QBtn v-close-popup flat no-caps color="grey-5" :label="t('playersBtnCancel')" />

        <QBtn
          v-if="activeTab === 'export'"
          unelevated
          no-caps
          color="primary"
          icon="file_download"
          :disable="rowsToExport.length === 0"
          :label="t('playersBackupDownload')"
          class="primary-action-btn"
          @click="exportPlayers"
        />
        <QBtn
          v-else
          unelevated
          no-caps
          :color="importMode === 'replace' ? 'negative' : 'primary'"
          icon="check"
          :disable="!importPreviewStats"
          :label="t('playersBackupConfirmImport')"
          class="primary-action-btn"
          @click="confirmImport"
        />
      </div>
    </QCard>
  </QDialog>
</template>

<style scoped>
.backup-dialog-card {
  min-width: 340px;
  max-width: 560px;
  width: min(560px, 92vw);
  border-radius: 12px !important;
}

.backup-dialog__header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 10px;
  padding: 14px 18px 12px;
  border-bottom: 1px solid var(--border-subtle);
}

.backup-dialog__tabs-wrap {
  padding: 10px 18px;
  border-bottom: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.14);
}

.backup-segmented {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 4px;
  padding: 3px;
  border-radius: 9px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
}

.backup-segmented__btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  height: 30px;
  border-radius: 6px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-muted);
  font-size: 0.78rem;
  font-weight: 600;
  cursor: pointer;
  transition:
    background-color 0.14s ease,
    color 0.14s ease,
    border-color 0.14s ease;
}

.backup-segmented__btn:hover:not(.is-active) {
  background: rgba(255, 255, 255, 0.05);
  color: var(--text-base);
}

.backup-segmented__btn.is-active {
  background: var(--bg-primary-transparent);
  border-color: rgba(230, 107, 60, 0.45);
  color: var(--q-primary);
}

.backup-dialog__body {
  padding: 16px 18px;
}

.backup-dialog__footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 12px 18px 16px;
  border-top: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.16);
}

.select-toggle-btn {
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
  color: #fff;
  transition:
    background-color 0.15s ease,
    border-color 0.15s ease;
}

.select-toggle-btn:hover {
  background: rgba(255, 255, 255, 0.06);
  border-color: var(--border-medium);
}

.select-toggle-btn.active-selection {
  background: var(--bg-primary-transparent);
  border-color: rgba(230, 107, 60, 0.55);
  color: #fff;
}

.backup-preview-box {
  padding: 10px 12px;
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
}

.backup-alert {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 12px;
  border-radius: 8px;
}

.backup-alert--error {
  background: rgba(239, 68, 68, 0.12);
  border: 1px solid rgba(239, 68, 68, 0.35);
}

.mode-option {
  display: flex;
  align-items: flex-start;
  padding: 8px 10px;
  border-radius: 8px;
  cursor: pointer;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  transition:
    border-color 0.15s ease,
    background-color 0.15s ease;
}

.mode-option--active {
  border-color: rgba(230, 107, 60, 0.55);
  background: rgba(230, 107, 60, 0.1);
}
</style>
