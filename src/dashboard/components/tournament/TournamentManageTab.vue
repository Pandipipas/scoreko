<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import type { TournamentStateAction, UpdateTournamentParams } from '@/types';
import { useConfirmDialog } from '../../composables/useConfirmDialog';
import { useBracketStore } from '../../stores/bracket';
import { t } from '../../i18n';

defineOptions({ name: 'TournamentManageTab' });

const { confirmAction } = useConfirmDialog();
const bracketStore = useBracketStore();

const currentSlug = computed(
  () => bracketStore.challongeTournamentSlug || bracketStore.attached.tournamentSlug || '',
);
const details = computed(() => bracketStore.challongeDetails);
const currentState = computed(() => details.value?.state || 'pending');
const isPending = computed(() => currentState.value === 'pending');
const isCheckingIn = computed(
  () => currentState.value === 'checking_in' || currentState.value === 'checked_in',
);
const isUnderway = computed(
  () => currentState.value === 'underway' || currentState.value === 'group_stages_underway',
);
const isAwaitingReview = computed(() => currentState.value === 'awaiting_review');
const isComplete = computed(() => currentState.value === 'complete');

const isChangingState = ref(false);
const isSavingSettings = ref(false);
const isDeleting = ref(false);

const editForm = ref<{
  name: string;
  tournamentType: 'double elimination' | 'single elimination' | 'round robin' | 'swiss';
  gameName: string;
  description: string;
  openSignup: boolean;
  checkInDuration: number | null;
  holdThirdPlaceMatch: boolean;
  grandFinalsModifier: '' | 'single match' | 'skip';
}>({
  name: '',
  tournamentType: 'double elimination',
  gameName: '',
  description: '',
  openSignup: false,
  checkInDuration: null,
  holdThirdPlaceMatch: false,
  grandFinalsModifier: '',
});

const formatOptions = computed(() => [
  { label: t('challongeFormatDoubleElim'), value: 'double elimination' as const },
  { label: t('challongeFormatSingleElim'), value: 'single elimination' as const },
  { label: t('challongeFormatRoundRobin'), value: 'round robin' as const },
  { label: t('challongeFormatSwiss'), value: 'swiss' as const },
]);

const grandFinalsOptions = computed(() => [
  { label: t('challongeGfDefault'), value: '' as const },
  { label: t('challongeGfSingleMatch'), value: 'single match' as const },
  { label: t('challongeGfSkip'), value: 'skip' as const },
]);

const hydrateForm = () => {
  const d = details.value;
  if (!d) return;
  const normalizedType = (d.tournamentType || 'double elimination').toLowerCase();
  const validType =
    normalizedType === 'single elimination' ||
    normalizedType === 'round robin' ||
    normalizedType === 'swiss'
      ? normalizedType
      : 'double elimination';

  const gfm =
    d.grandFinalsModifier === 'single match' || d.grandFinalsModifier === 'skip'
      ? d.grandFinalsModifier
      : '';

  editForm.value = {
    name: d.name || '',
    tournamentType: validType,
    gameName: d.gameName || '',
    description: d.description || '',
    openSignup: Boolean(d.openSignup),
    checkInDuration: d.checkInDuration ?? null,
    holdThirdPlaceMatch: Boolean(d.holdThirdPlaceMatch),
    grandFinalsModifier: gfm,
  };
};

watch(details, hydrateForm, { immediate: true });

onMounted(() => {
  if (currentSlug.value) {
    void bracketStore.fetchChallongeTournamentDetails(currentSlug.value);
  }
});

const lifecycleSteps = computed(() => [
  {
    key: 'pending',
    label: t('challongeStatePending'),
    active: isPending.value,
    done: !isPending.value,
  },
  {
    key: 'underway',
    label: t('challongeStateUnderway'),
    active: isUnderway.value || isCheckingIn.value,
    done: isAwaitingReview.value || isComplete.value,
  },
  {
    key: 'awaiting_review',
    label: t('challongeStateAwaitingReview'),
    active: isAwaitingReview.value,
    done: isComplete.value,
  },
  {
    key: 'complete',
    label: t('challongeStateComplete'),
    active: isComplete.value,
    done: isComplete.value,
  },
]);

const confirmChangeState = async (action: TournamentStateAction) => {
  if (!currentSlug.value) return;
  const labelMap: Record<TournamentStateAction, string> = {
    start: t('challongeActionStart'),
    finalize: t('challongeActionFinalize'),
    reset: t('challongeActionReset'),
    process_check_in: t('challongeActionProcessCheckIn'),
    abort_check_in: t('challongeActionAbortCheckIn'),
    open_for_predictions: t('challongeActionOpenPredictions'),
  };

  const confirmed = await confirmAction({
    title: t('challongeConfirmStateTitle'),
    message: t('challongeConfirmStateMsg', { action: labelMap[action] }),
    cancelLabel: t('cancel'),
    confirmLabel: t('dialogConfirm'),
    destructive: action === 'reset' || action === 'abort_check_in',
  });
  if (!confirmed) return;

  isChangingState.value = true;
  try {
    await bracketStore.changeChallongeTournamentState(currentSlug.value, action);
  } finally {
    isChangingState.value = false;
  }
};

const handleSaveSettings = async () => {
  if (!currentSlug.value || !editForm.value.name.trim()) return;
  isSavingSettings.value = true;
  try {
    const payload: UpdateTournamentParams = {
      name: editForm.value.name.trim(),
      gameName: editForm.value.gameName.trim(),
      description: editForm.value.description.trim(),
      openSignup: editForm.value.openSignup,
      checkInDuration: editForm.value.checkInDuration ?? 0,
      ...(isPending.value ? { tournamentType: editForm.value.tournamentType } : {}),
      ...(editForm.value.tournamentType === 'single elimination'
        ? { holdThirdPlaceMatch: editForm.value.holdThirdPlaceMatch }
        : {}),
      ...(editForm.value.tournamentType === 'double elimination'
        ? { grandFinalsModifier: editForm.value.grandFinalsModifier }
        : {}),
    };
    await bracketStore.updateChallongeTournament(currentSlug.value, payload);
  } finally {
    isSavingSettings.value = false;
  }
};

const confirmDeleteTournament = async () => {
  if (!currentSlug.value) return;
  const expectedName = details.value?.name || currentSlug.value;
  const confirmed = await confirmAction({
    title: t('challongeDeleteTournamentTitle'),
    message: t('challongeDeleteTournamentPrompt', { name: expectedName }),
    cancelLabel: t('cancel'),
    confirmLabel: t('challongeDeleteTournamentBtn'),
    destructive: true,
    promptMatch: expectedName,
  });
  if (!confirmed) return;

  isDeleting.value = true;
  try {
    await bracketStore.deleteChallongeTournament(currentSlug.value);
  } finally {
    isDeleting.value = false;
  }
};
</script>

<template>
  <div class="manage-tab row q-col-gutter-md">
    <div class="col-12 col-lg-6 column q-gutter-y-md">
      <QCard flat class="desk-surface-card card-accent-top">
        <QCardSection>
          <div class="row items-center justify-between q-mb-sm">
            <div class="row items-center q-gutter-x-sm">
              <QIcon name="tune" color="primary" size="20px" />
              <div class="text-subtitle1 text-weight-bold">
                {{ t('challongeTabStatus') }}
              </div>
            </div>
            <QBtn
              flat
              round
              dense
              size="sm"
              icon="refresh"
              :loading="bracketStore.loadingDetails"
              @click="bracketStore.fetchChallongeTournamentDetails(currentSlug)"
            />
          </div>

          <div class="lifecycle-bar q-my-md">
            <div
              v-for="(step, idx) in lifecycleSteps"
              :key="step.key"
              class="lifecycle-step"
              :class="{ 'is-active': step.active, 'is-done': step.done }"
            >
              <span class="lifecycle-step__index">
                <QIcon v-if="step.done && !step.active" name="check" size="12px" />
                <template v-else>{{ idx + 1 }}</template>
              </span>
              <span class="lifecycle-step__label ellipsis">{{ step.label }}</span>
            </div>
          </div>

          <div class="column q-gutter-y-sm">
            <div
              v-if="isCheckingIn"
              class="status-action-card row items-center justify-between q-pa-sm"
            >
              <div class="col q-pr-sm">
                <div class="text-subtitle2 text-weight-bold">
                  {{ t('challongeBtnProcessCheckIn') }}
                </div>
                <div class="text-caption text-grey-5">
                  {{ t('challongeDescProcessCheckIn') }}
                </div>
              </div>
              <div class="row q-gutter-xs col-auto">
                <QBtn
                  unelevated
                  dense
                  no-caps
                  color="primary"
                  icon="how_to_reg"
                  :label="t('challongeBtnProcessCheckIn')"
                  :loading="isChangingState"
                  @click="confirmChangeState('process_check_in')"
                />
                <QBtn
                  outline
                  dense
                  no-caps
                  color="warning"
                  icon="cancel"
                  :label="t('challongeBtnAbortCheckIn')"
                  :loading="isChangingState"
                  @click="confirmChangeState('abort_check_in')"
                />
              </div>
            </div>

            <div class="status-action-card row items-center justify-between q-pa-sm">
              <div class="col q-pr-sm">
                <div class="text-subtitle2 text-weight-bold">
                  {{ t('challongeBtnStartTournament') }}
                </div>
                <div class="text-caption text-grey-5">
                  {{ t('challongeDescStartTournament') }}
                </div>
              </div>
              <QBtn
                unelevated
                dense
                no-caps
                color="primary"
                icon="play_arrow"
                :label="t('challongeBtnStartTournament')"
                class="primary-action-btn col-auto"
                :loading="isChangingState"
                :disable="!isPending && !isCheckingIn"
                @click="confirmChangeState('start')"
              />
            </div>

            <div class="status-action-card row items-center justify-between q-pa-sm">
              <div class="col q-pr-sm">
                <div class="text-subtitle2 text-weight-bold">
                  {{ t('challongeBtnFinalizeTournament') }}
                </div>
                <div class="text-caption text-grey-5">
                  {{ t('challongeDescFinalizeTournament') }}
                </div>
              </div>
              <QBtn
                :unelevated="isAwaitingReview"
                :outline="!isAwaitingReview"
                dense
                no-caps
                :color="isAwaitingReview ? 'positive' : 'secondary'"
                icon="emoji_events"
                :label="t('challongeBtnFinalizeTournament')"
                class="col-auto"
                :loading="isChangingState"
                :disable="!isAwaitingReview && !isUnderway"
                @click="confirmChangeState('finalize')"
              />
            </div>
          </div>
        </QCardSection>
      </QCard>

      <QCard flat class="desk-surface-card danger-zone-card">
        <QCardSection>
          <div class="row items-center q-gutter-x-sm q-mb-sm">
            <QIcon name="warning_amber" color="negative" size="20px" />
            <div class="text-subtitle1 text-weight-bold text-negative">
              {{ t('challongeDangerZoneTitle') }}
            </div>
          </div>

          <div class="column q-gutter-y-sm">
            <div class="status-action-card row items-center justify-between q-pa-sm">
              <div class="col q-pr-sm">
                <div class="text-subtitle2 text-weight-bold">
                  {{ t('challongeBtnResetTournament') }}
                </div>
                <div class="text-caption text-grey-5">
                  {{ t('challongeDescResetTournament') }}
                </div>
              </div>
              <QBtn
                outline
                dense
                no-caps
                color="warning"
                icon="replay"
                :label="t('challongeBtnResetTournament')"
                class="col-auto"
                :loading="isChangingState"
                :disable="isPending"
                @click="confirmChangeState('reset')"
              />
            </div>

            <div class="status-action-card row items-center justify-between q-pa-sm">
              <div class="col q-pr-sm">
                <div class="text-subtitle2 text-weight-bold">
                  {{ t('challongeDeleteTournamentTitle') }}
                </div>
                <div class="text-caption text-grey-5">
                  {{ t('challongeDeleteTournamentDesc') }}
                </div>
              </div>
              <QBtn
                outline
                dense
                no-caps
                color="negative"
                icon="delete_forever"
                :label="t('challongeDeleteTournamentBtn')"
                class="col-auto"
                :loading="isDeleting"
                @click="confirmDeleteTournament"
              />
            </div>
          </div>
        </QCardSection>
      </QCard>
    </div>

    <div class="col-12 col-lg-6">
      <QCard flat class="desk-surface-card card-accent-top full-height">
        <QCardSection>
          <div class="row items-center q-gutter-x-sm q-mb-md">
            <QIcon name="edit_note" color="primary" size="22px" />
            <div>
              <div class="text-subtitle1 text-weight-bold">
                {{ t('challongeEditSettingsTitle') }}
              </div>
              <div class="text-caption text-grey-5">
                {{ t('challongeEditSettingsSubtitle') }}
              </div>
            </div>
          </div>

          <div class="column q-gutter-y-md">
            <QInput
              v-model="editForm.name"
              dense
              outlined
              color="primary"
              :label="t('challongeFieldName')"
              class="desk-field"
            />
            <QSelect
              v-model="editForm.tournamentType"
              :options="formatOptions"
              option-value="value"
              option-label="label"
              emit-value
              map-options
              dense
              options-dense
              outlined
              color="primary"
              :disable="!isPending"
              :label="t('challongeFieldFormat')"
              :hint="!isPending ? t('challongeFormatLockedHint') : undefined"
              popup-content-class="glass-panel glass-dropdown"
              class="desk-field"
            />
            <QInput
              v-model="editForm.gameName"
              dense
              outlined
              color="primary"
              :label="t('challongeFieldGame')"
              :placeholder="t('challongeFieldGamePlaceholder')"
              class="desk-field"
            />
            <QInput
              v-model="editForm.description"
              type="textarea"
              autogrow
              dense
              outlined
              color="primary"
              :label="t('challongeFieldDescription')"
              class="desk-field"
            />

            <div class="row q-col-gutter-sm items-center">
              <div class="col-12 col-sm-6">
                <QInput
                  v-model.number="editForm.checkInDuration"
                  type="number"
                  min="0"
                  dense
                  outlined
                  color="primary"
                  :label="t('challongeFieldCheckInMinutes')"
                  :hint="t('challongeFieldCheckInHint')"
                  class="desk-field"
                />
              </div>
              <div v-if="editForm.tournamentType === 'double elimination'" class="col-12 col-sm-6">
                <QSelect
                  v-model="editForm.grandFinalsModifier"
                  :options="grandFinalsOptions"
                  option-value="value"
                  option-label="label"
                  emit-value
                  map-options
                  dense
                  options-dense
                  outlined
                  color="primary"
                  :label="t('challongeFieldGfModifier')"
                  popup-content-class="glass-panel glass-dropdown"
                  class="desk-field"
                />
              </div>
            </div>

            <div class="row q-gutter-md">
              <QToggle
                v-model="editForm.openSignup"
                dense
                color="primary"
                :label="t('challongeFieldOpenSignup')"
              />
              <QToggle
                v-if="editForm.tournamentType === 'single elimination'"
                v-model="editForm.holdThirdPlaceMatch"
                dense
                color="primary"
                :label="t('challongeFieldThirdPlace')"
              />
            </div>

            <div class="row justify-end q-pt-sm">
              <QBtn
                unelevated
                no-caps
                color="primary"
                icon="save"
                :label="t('challongeSaveSettingsBtn')"
                class="primary-action-btn"
                :loading="isSavingSettings"
                :disable="!editForm.name.trim()"
                @click="handleSaveSettings"
              />
            </div>
          </div>
        </QCardSection>
      </QCard>
    </div>
  </div>
</template>

<style scoped lang="scss">
.manage-tab {
  width: 100%;
}

.desk-surface-card {
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  overflow: hidden;
}

.status-action-card {
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
}

.danger-zone-card {
  border-color: rgba(244, 67, 54, 0.32) !important;
}

.lifecycle-bar {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 6px;
  padding: 4px;
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
}

.lifecycle-step {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-width: 0;
  padding: 6px 8px;
  border-radius: 7px;
  border: 1px solid transparent;
  color: var(--text-muted);
  font-size: 0.72rem;
  font-weight: 600;

  &.is-done {
    background: rgba(76, 175, 80, 0.12);
    border-color: rgba(76, 175, 80, 0.3);
    color: #81c784;
  }

  &.is-active {
    background: var(--bg-primary-transparent);
    border-color: rgba(230, 107, 60, 0.45);
    color: var(--q-primary);
  }
}

.lifecycle-step__index {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 18px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.08);
  font-family: var(--font-mono);
  font-size: 0.66rem;
  font-weight: 700;
  flex-shrink: 0;
}

.lifecycle-step__label {
  min-width: 0;
}
</style>
