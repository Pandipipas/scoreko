<script setup lang="ts">
import { reactive, watch } from 'vue';
import { getCountryLabel } from '@/shared/countries';
import {
  computeMergedPlayerPreview,
  type DuplicatePlayerGroup,
  type PlayerRecord,
} from '@/shared/player-utils';
import challongeIcoUrl from '../../assets/challonge.ico';
import startggSvgUrl from '../../assets/startgg.svg';
import { locale, t } from '../../i18n';
import type { TournamentParticipation } from '../../stores/tournament-players';
import { getFlagSvgUrl } from '../../util/flags';

defineOptions({ name: 'PlayerMergeDialog' });

const props = withDefaults(
  defineProps<{
    modelValue: boolean;
    groups: DuplicatePlayerGroup[];
    isTournamentOnly: (id: string) => boolean;
    playerTournaments?: (id: string) => TournamentParticipation[];
    isManualMode?: boolean;
  }>(),
  {
    playerTournaments: () => [],
    isManualMode: false,
  },
);

const emit = defineEmits<{
  'update:modelValue': [value: boolean];
  'merge-group': [payload: { targetId: string; sourceIds: string[] }];
  'merge-all': [payload: { targetId: string; sourceIds: string[] }[]];
}>();

const selectedPrimaryByGroup = reactive<Record<string, string>>({});

const syncDefaults = () => {
  for (const group of props.groups) {
    const current = selectedPrimaryByGroup[group.normalizedTag];
    const stillValid = current && group.candidates.some((c) => c.id === current);
    if (!stillValid) {
      selectedPrimaryByGroup[group.normalizedTag] = group.suggestedPrimaryId;
    }
  }
};

watch(() => props.groups, syncDefaults, { immediate: true, deep: true });
watch(
  () => props.modelValue,
  (open) => {
    if (open) syncDefaults();
  },
);

const getPrimaryId = (group: DuplicatePlayerGroup): string =>
  selectedPrimaryByGroup[group.normalizedTag] || group.suggestedPrimaryId;

const getMergedPreview = (group: DuplicatePlayerGroup): PlayerRecord | null => {
  const primaryId = getPrimaryId(group);
  const primary = group.candidates.find((c) => c.id === primaryId);
  if (!primary) return null;
  const others = group.candidates.filter((c) => c.id !== primaryId);
  return computeMergedPlayerPreview(primary, others);
};

const handleMergeGroup = (group: DuplicatePlayerGroup) => {
  const targetId = getPrimaryId(group);
  const sourceIds = group.candidates.filter((c) => c.id !== targetId).map((c) => c.id);
  emit('merge-group', { targetId, sourceIds });
};

const handleMergeAll = () => {
  const payloads = props.groups.map((group) => {
    const targetId = getPrimaryId(group);
    const sourceIds = group.candidates.filter((c) => c.id !== targetId).map((c) => c.id);
    return { targetId, sourceIds };
  });
  emit('merge-all', payloads);
};
</script>

<template>
  <QDialog
    :model-value="modelValue"
    backdrop-filter="blur(4px) brightness(60%)"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <QCard class="players-dialog glass-panel card-accent-top">
      <div class="merge-dialog__header">
        <div>
          <div class="text-subtitle1 text-weight-bold">
            {{ isManualMode ? t('playersManualMergeTitle') : t('playersMergeDialogTitle') }}
          </div>
          <div class="text-caption text-grey-5">
            {{ t('playersSelectPrimaryPlayer') }}
          </div>
        </div>
        <QBtn v-close-popup flat round dense size="sm" icon="close" color="grey-5" />
      </div>

      <div class="column q-gutter-md merge-scroll-area">
        <div v-if="groups.length === 0" class="q-py-lg text-center text-caption text-grey-5">
          {{ t('playersMergeEmpty') }}
        </div>

        <div v-for="group in groups" :key="group.normalizedTag" class="merge-group-card">
          <div class="row items-center justify-between q-mb-sm">
            <div class="text-subtitle2 text-primary text-weight-bold">
              {{
                isManualMode
                  ? t('playersManualMergeGroupTitle', { count: group.candidates.length })
                  : t('playersDuplicatesForTag', { tag: group.normalizedTag })
              }}
            </div>
            <QBtn
              unelevated
              no-caps
              dense
              size="sm"
              color="primary"
              icon="merge_type"
              :label="t('playersMergeGroupBtn')"
              class="q-px-sm"
              @click="handleMergeGroup(group)"
            />
          </div>

          <div class="column q-gutter-xs">
            <div
              v-for="candidate in group.candidates"
              :key="candidate.id"
              class="candidate-row"
              :class="{ 'candidate-row--selected': getPrimaryId(group) === candidate.id }"
              @click="selectedPrimaryByGroup[group.normalizedTag] = candidate.id"
            >
              <QRadio
                :model-value="getPrimaryId(group)"
                :val="candidate.id"
                dense
                color="primary"
                class="q-mr-sm"
                @update:model-value="selectedPrimaryByGroup[group.normalizedTag] = candidate.id"
              />
              <div class="col min-w-0">
                <div class="row items-center q-gutter-xs">
                  <span class="text-weight-bold text-white">{{ candidate.gamertag }}</span>
                  <span v-if="candidate.team" class="text-caption text-grey-4">
                    ({{ candidate.team }})
                  </span>
                  <QBadge
                    :color="isTournamentOnly(candidate.id) ? 'info' : 'positive'"
                    text-color="white"
                    class="status-mini-badge"
                  >
                    {{
                      isTournamentOnly(candidate.id)
                        ? t('playersStatusTournament')
                        : t('playersStatusSaved')
                    }}
                    <QTooltip v-if="playerTournaments(candidate.id).length > 0">
                      {{
                        playerTournaments(candidate.id)
                          .map((entry) => entry.tournamentName)
                          .join(', ')
                      }}
                    </QTooltip>
                  </QBadge>
                  <img
                    v-if="candidate.startggId"
                    :src="startggSvgUrl"
                    alt="start.gg"
                    style="width: 12px; height: 12px"
                  />
                  <img
                    v-if="candidate.challongeId"
                    :src="challongeIcoUrl"
                    alt="Challonge"
                    style="width: 12px; height: 12px"
                  />
                </div>
                <div class="row items-center q-gutter-x-sm text-caption text-grey-5 q-mt-xs">
                  <span v-if="candidate.country" class="row items-center q-gutter-xs">
                    <img
                      v-if="getFlagSvgUrl(candidate.country)"
                      :src="getFlagSvgUrl(candidate.country)!"
                      alt=""
                      loading="lazy"
                      decoding="async"
                      style="width: 14px; height: 10px; border-radius: 2px; object-fit: cover"
                    />
                    <span>{{ getCountryLabel(candidate.country, locale) }}</span>
                  </span>
                  <span v-else>{{ t('playersNoCountry') }}</span>
                  <span v-if="candidate.twitter">@{{ candidate.twitter }}</span>
                  <span v-if="candidate.twitch">twitch/{{ candidate.twitch }}</span>
                </div>
              </div>
            </div>
          </div>

          <div v-if="getMergedPreview(group)" class="merge-preview-box q-mt-sm">
            <div
              class="text-caption text-weight-bold text-grey-4 q-mb-xs row items-center q-gutter-xs"
            >
              <QIcon name="preview" size="14px" color="primary" />
              <span>{{ t('playersMergePreviewTitle') }}</span>
            </div>
            <div class="row items-center wrap q-gutter-x-md q-gutter-y-xs text-caption text-grey-2">
              <span>
                <strong class="text-white">{{ getMergedPreview(group)!.gamertag }}</strong>
                <span v-if="getMergedPreview(group)!.team" class="text-grey-4">
                  ({{ getMergedPreview(group)!.team }})
                </span>
              </span>
              <span v-if="getMergedPreview(group)!.country" class="row items-center q-gutter-xs">
                <img
                  v-if="getFlagSvgUrl(getMergedPreview(group)!.country)"
                  :src="getFlagSvgUrl(getMergedPreview(group)!.country)!"
                  alt=""
                  loading="lazy"
                  decoding="async"
                  style="width: 14px; height: 10px; border-radius: 2px; object-fit: cover"
                />
                <span>{{ getCountryLabel(getMergedPreview(group)!.country, locale) }}</span>
              </span>
              <span v-if="getMergedPreview(group)!.twitter">
                @{{ getMergedPreview(group)!.twitter }}
              </span>
              <span v-if="getMergedPreview(group)!.twitch">
                twitch/{{ getMergedPreview(group)!.twitch }}
              </span>
              <QBadge
                :color="isTournamentOnly(getPrimaryId(group)) ? 'info' : 'positive'"
                text-color="white"
                class="status-mini-badge"
              >
                {{
                  isTournamentOnly(getPrimaryId(group))
                    ? t('playersStatusTournament')
                    : t('playersStatusSaved')
                }}
              </QBadge>
            </div>
          </div>
        </div>
      </div>

      <div class="merge-dialog__footer">
        <QBtn
          flat
          no-caps
          :label="t('playersBtnClose')"
          color="grey-5"
          @click="emit('update:modelValue', false)"
        />
        <QBtn
          v-if="groups.length > 1"
          unelevated
          no-caps
          color="primary"
          icon="done_all"
          :label="t('playersMergeAllBtn', { count: groups.length })"
          class="primary-action-btn"
          @click="handleMergeAll"
        />
      </div>
    </QCard>
  </QDialog>
</template>

<style scoped>
.players-dialog {
  min-width: 340px;
  width: min(720px, 92vw);
  border-radius: 12px !important;
}

.merge-dialog__header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 10px;
  padding: 14px 18px 12px;
  border-bottom: 1px solid var(--border-subtle);
}

.merge-scroll-area {
  padding: 16px 18px;
  max-height: 68vh;
  overflow-y: auto;
}

.merge-dialog__footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 12px 18px 16px;
  border-top: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.16);
}

.merge-group-card {
  padding: 14px;
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
}

.candidate-row {
  display: flex;
  align-items: center;
  padding: 8px 10px;
  border-radius: 8px;
  cursor: pointer;
  border: 1px solid transparent;
  background: rgba(255, 255, 255, 0.025);
  transition:
    background-color 0.15s ease,
    border-color 0.15s ease;
}

.candidate-row:hover {
  background: rgba(255, 255, 255, 0.055);
}

.candidate-row--selected {
  border-color: rgba(230, 107, 60, 0.55);
  background: var(--bg-primary-transparent);
}

.merge-preview-box {
  padding: 8px 10px;
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px dashed rgba(255, 255, 255, 0.14);
}

.status-mini-badge {
  font-size: 0.64rem;
  padding: 2px 5px;
}

.min-w-0 {
  min-width: 0;
}
</style>
