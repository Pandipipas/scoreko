<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue';
import { getCountryLabel } from '@/shared/countries';
import type { ImportedPlayer } from '@/types';
import startggSvgUrl from '../../assets/startgg.svg';
import { locale, t } from '../../i18n';
import { getFlagSvgUrl } from '../../util/flags';

defineOptions({ name: 'PlayerImportPickerDialog' });

const props = defineProps<{
  modelValue: boolean;
  tournamentName?: string;
  providerLabel: string;
  loading: boolean;
  players: ImportedPlayer[];
  selectedIds: string[];
  existenceMap: Map<string, string | null>;
}>();

const emit = defineEmits<{
  'update:modelValue': [value: boolean];
  'update:selectedIds': [value: string[]];
  confirm: [payload: { asSaved: boolean }];
}>();

const searchQuery = ref('');
const importAsSaved = ref(false);
const avatarErrors = reactive<Record<string, boolean>>({});

watch(
  () => props.modelValue,
  (open) => {
    if (open) {
      searchQuery.value = '';
      importAsSaved.value = false;
      Object.keys(avatarErrors).forEach((key) => {
        delete avatarErrors[key];
      });
    }
  },
);

const filteredPlayers = computed(() => {
  const q = searchQuery.value.trim().toLowerCase();
  if (!q) return props.players;
  return props.players.filter(
    (p) =>
      p.gamertag.toLowerCase().includes(q) ||
      (p.team && p.team.toLowerCase().includes(q)) ||
      (p.country && getCountryLabel(p.country, locale.value).toLowerCase().includes(q)),
  );
});

const selectedIdSet = computed(() => new Set(props.selectedIds));

const newPlayersCount = computed(
  () => props.players.filter((p) => !props.existenceMap.get(p.id)).length,
);

const togglePlayer = (playerId: string) => {
  const exists = selectedIdSet.value.has(playerId);
  const next = exists
    ? props.selectedIds.filter((id) => id !== playerId)
    : [...props.selectedIds, playerId];
  emit('update:selectedIds', next);
};

const selectAll = () => {
  emit(
    'update:selectedIds',
    props.players.map((p) => p.id),
  );
};

const selectNewOnly = () => {
  emit(
    'update:selectedIds',
    props.players.filter((p) => !props.existenceMap.get(p.id)).map((p) => p.id),
  );
};

const selectNone = () => {
  emit('update:selectedIds', []);
};

const confirmImport = () => {
  emit('confirm', { asSaved: importAsSaved.value });
};
</script>

<template>
  <QDialog
    :model-value="modelValue"
    backdrop-filter="blur(4px) brightness(60%)"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <QCard class="players-dialog glass-panel card-accent-top">
      <div class="picker-dialog__header">
        <div class="text-subtitle1 text-weight-bold ellipsis">
          {{
            t('playersImportFromTitle', {
              name: tournamentName || providerLabel,
            })
          }}
        </div>
        <QBtn v-close-popup flat round dense size="sm" icon="close" color="grey-5" />
      </div>

      <div class="picker-dialog__body">
        <div v-if="loading" class="row items-center justify-center q-py-lg q-gutter-sm">
          <QSpinner color="primary" size="24px" />
          <span>{{ t('playersLoadingParticipants') }}</span>
        </div>

        <div v-else>
          <QInput
            v-model="searchQuery"
            dense
            outlined
            clearable
            clear-value=""
            debounce="120"
            color="primary"
            class="desk-field desk-field--compact q-mb-sm"
            :placeholder="t('playersImportSearchPlaceholder')"
          >
            <template #prepend>
              <QIcon name="search" size="15px" />
            </template>
          </QInput>

          <div class="row items-center justify-between wrap q-gutter-xs q-mb-sm">
            <div class="row items-center q-gutter-xs">
              <QBtn
                flat
                dense
                no-caps
                size="sm"
                color="primary"
                :label="t('playersSelectAll')"
                @click="selectAll"
              />
              <QBtn
                flat
                dense
                no-caps
                size="sm"
                color="secondary"
                :disable="newPlayersCount === 0"
                :label="`${t('playersSelectNewOnly')} (${newPlayersCount})`"
                @click="selectNewOnly"
              />
              <QBtn
                flat
                dense
                no-caps
                size="sm"
                color="grey-5"
                :label="t('playersDeselectAll')"
                @click="selectNone"
              />
            </div>

            <span class="text-caption" style="color: var(--text-muted)">
              {{
                t('playersImportSelectedCount', {
                  selected: selectedIds.length,
                  total: players.length,
                })
              }}
            </span>
          </div>

          <div
            v-if="filteredPlayers.length === 0"
            class="q-py-lg text-center text-caption text-grey-5"
          >
            {{ t('playersNoFilterResults') }}
          </div>

          <div v-else class="import-player-list">
            <div
              v-for="player in filteredPlayers"
              :key="player.id"
              class="import-player-row"
              :class="{ 'import-player-row--exists': existenceMap.get(player.id) }"
              @click="togglePlayer(player.id)"
            >
              <QCheckbox
                :model-value="selectedIdSet.has(player.id)"
                dense
                color="primary"
                class="q-mr-sm"
                @update:model-value="togglePlayer(player.id)"
                @click.stop
              />
              <QAvatar
                v-if="player.avatarUrl && !avatarErrors[player.id]"
                size="22px"
                class="q-mr-sm bg-grey-9"
              >
                <img
                  :src="player.avatarUrl"
                  alt=""
                  loading="lazy"
                  decoding="async"
                  style="object-fit: cover"
                  @error="avatarErrors[player.id] = true"
                />
              </QAvatar>
              <span class="import-player-row__name row items-center">
                <span>{{ player.gamertag }}</span>
                <span v-if="player.team" class="text-grey-5 q-ml-xs"> ({{ player.team }}) </span>
                <img
                  v-if="player.country && getFlagSvgUrl(player.country)"
                  :src="getFlagSvgUrl(player.country)!"
                  loading="lazy"
                  decoding="async"
                  class="q-ml-sm"
                  style="width: 16px; height: 12px; border-radius: 2px; object-fit: cover"
                  :title="getCountryLabel(player.country, locale)"
                  alt=""
                />
                <span
                  v-if="providerLabel === 'Challonge' && player.startggId"
                  class="import-enriched-badge q-ml-xs row items-center"
                >
                  <img :src="startggSvgUrl" alt="start.gg" style="width: 13px; height: 13px" />
                  <QTooltip>{{ t('playersImportEnrichedFromStartgg') }}</QTooltip>
                </span>
              </span>
              <QChip
                v-if="existenceMap.get(player.id)"
                dense
                class="import-exists-chip q-ml-auto"
                color="primary"
                text-color="white"
              >
                <QIcon name="check_circle" size="14px" class="q-mr-xs" />
                {{ t('playersAlreadyImported') }}
                <QTooltip>{{ t('playersAlreadyImportedTooltip') }}</QTooltip>
              </QChip>
            </div>
          </div>

          <div class="q-mt-sm pt-xs">
            <QCheckbox
              v-model="importAsSaved"
              dense
              color="primary"
              :label="t('playersImportAsSaved')"
            >
              <QTooltip class="glass-tooltip">{{ t('playersImportAsSavedTooltip') }}</QTooltip>
            </QCheckbox>
          </div>
        </div>
      </div>

      <div class="picker-dialog__footer">
        <QBtn
          flat
          no-caps
          :label="t('playersBtnCancel')"
          color="grey-5"
          @click="emit('update:modelValue', false)"
        />
        <QBtn
          unelevated
          no-caps
          color="primary"
          :label="t('playersImportSelectedBtn')"
          class="primary-action-btn"
          :disable="!selectedIds.length"
          @click="confirmImport"
        />
      </div>
    </QCard>
  </QDialog>
</template>

<style scoped lang="scss">
.players-dialog {
  min-width: 340px;
  width: min(680px, 92vw);
  border-radius: 12px !important;
}

.picker-dialog__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 14px 18px 12px;
  border-bottom: 1px solid var(--border-subtle);
}

.picker-dialog__body {
  padding: 16px 18px;
}

.picker-dialog__footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 12px 18px 16px;
  border-top: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.16);
}

.import-player-list {
  display: flex;
  flex-direction: column;
  gap: 2px;
  max-height: 340px;
  overflow-y: auto;
}

.import-player-row {
  display: flex;
  align-items: center;
  padding: 6px 8px;
  border-radius: 6px;
  cursor: pointer;
  border: 1px solid transparent;
  content-visibility: auto;
  contain-intrinsic-size: auto 34px;
  transition:
    background-color 0.15s ease,
    border-color 0.15s ease;

  &:hover {
    background: var(--bg-subtle);
    border-color: var(--border-subtle);
  }

  &--exists {
    border-color: rgba(230, 107, 60, 0.2);
    background: rgba(230, 107, 60, 0.04);
  }
}

.import-player-row__name {
  flex: 1;
  font-size: 0.85rem;
  color: var(--text-base);
  user-select: none;
}

.import-exists-chip {
  height: 20px;
  font-size: 0.7rem;
  padding: 0 6px;
}

.import-enriched-badge {
  opacity: 0.85;
  transition: opacity 0.15s ease;

  &:hover {
    opacity: 1;
  }
}
</style>
