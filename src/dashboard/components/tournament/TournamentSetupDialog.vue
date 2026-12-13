<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import challongeIcoUrl from '../../assets/challonge.ico';
import startggSvgUrl from '../../assets/startgg.svg';
import { useDashboardUi } from '../../composables/useDashboardUi';
import type { useIntegration } from '../../composables/useIntegration';
import { useNotify } from '../../composables/useNotify';
import { t } from '../../i18n';
import { useBracketStore } from '../../stores/bracket';
import TournamentSearchSelect from './TournamentSearchSelect.vue';

defineOptions({ name: 'TournamentSetupDialog' });

type IntegrationInstance = ReturnType<typeof useIntegration>;

interface Props {
  modelValue: boolean;
  startgg: IntegrationInstance;
  challonge: IntegrationInstance;
  startggSlug: string;
  challongeSlug: string;
}

const props = defineProps<Props>();

const emit = defineEmits<{
  'update:modelValue': [value: boolean];
  'update:startggSlug': [value: string];
  'update:challongeSlug': [value: string];
  pinned: [];
}>();

const bracketStore = useBracketStore();
const ux = useDashboardUi();
const { notifyError, notifyWarning } = useNotify();

const isOpen = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value),
});

const setupStep = ref(1);
const challongeMode = ref<'fetch' | 'create'>('fetch');
const showCreateAdvanced = ref(false);
const isCreatingTournament = ref(false);
const isImportingPlayers = ref(false);

const createForm = ref<{
  name: string;
  tournamentType: 'double elimination' | 'single elimination' | 'round robin' | 'swiss';
  url: string;
  gameName: string;
  description: string;
  openSignup: boolean;
  checkInDuration: number | null;
  holdThirdPlaceMatch: boolean;
  grandFinalsModifier: '' | 'single match' | 'skip';
}>({
  name: '',
  tournamentType: 'double elimination',
  url: '',
  gameName: '',
  description: '',
  openSignup: false,
  checkInDuration: null,
  holdThirdPlaceMatch: false,
  grandFinalsModifier: '',
});

watch(isOpen, (open) => {
  if (open) {
    setupStep.value = 1;
    challongeMode.value = 'fetch';
    showCreateAdvanced.value = false;
    createForm.value = {
      name: '',
      tournamentType: 'double elimination',
      url: '',
      gameName: '',
      description: '',
      openSignup: false,
      checkInDuration: null,
      holdThirdPlaceMatch: false,
      grandFinalsModifier: '',
    };
  }
});

const challongeFormatOptions = computed(() => [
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

const startggSelectedSlug = computed({
  get: () => props.startggSlug,
  set: (val: string) => emit('update:startggSlug', val),
});

const challongeSelectedSlug = computed({
  get: () => props.challongeSlug,
  set: (val: string) => emit('update:challongeSlug', val),
});

const setProvider = (prov: 'startgg' | 'challonge') => {
  bracketStore.provider = prov;
  challongeMode.value = 'fetch';
};

const handleCreateChallongeTournament = async () => {
  if (!createForm.value.name.trim()) {
    notifyWarning(t('challongeFieldNameRequired'));
    return;
  }
  isCreatingTournament.value = true;
  try {
    const created = await bracketStore.createChallongeTournament({
      name: createForm.value.name.trim(),
      tournamentType: createForm.value.tournamentType,
      url: createForm.value.url.trim() || undefined,
      gameName: createForm.value.gameName.trim() || undefined,
      description: createForm.value.description.trim() || undefined,
      openSignup: createForm.value.openSignup || undefined,
      checkInDuration:
        createForm.value.checkInDuration && createForm.value.checkInDuration > 0
          ? createForm.value.checkInDuration
          : undefined,
      holdThirdPlaceMatch:
        createForm.value.tournamentType === 'single elimination'
          ? createForm.value.holdThirdPlaceMatch
          : undefined,
      grandFinalsModifier:
        createForm.value.tournamentType === 'double elimination' &&
        createForm.value.grandFinalsModifier
          ? createForm.value.grandFinalsModifier
          : undefined,
    });
    if (created) {
      challongeSelectedSlug.value = created.slug;
      await props.challonge.loadRecentTournaments();
      setupStep.value = 4;
    }
  } finally {
    isCreatingTournament.value = false;
  }
};

const onContinueStep1 = () => {
  if (!bracketStore.provider) {
    notifyWarning(t('tournamentProviderRequired'));
    return;
  }
  if (bracketStore.provider === 'startgg' && !props.startgg.hasTokenConfigured) {
    notifyError(t('tournamentStartggNotConnected'), {
      actions: [
        {
          label: t('menuSettings'),
          handler: () => {
            ux.openSettings('integrations');
          },
        },
      ],
    });
    return;
  }
  if (bracketStore.provider === 'challonge' && !props.challonge.hasTokenConfigured) {
    notifyError(t('tournamentChallongeNotConnected'), {
      actions: [
        {
          label: t('menuSettings'),
          handler: () => {
            ux.openSettings('integrations');
          },
        },
      ],
    });
    return;
  }
  setupStep.value = 2;
};

const onContinueStep2 = () => {
  if (bracketStore.provider === 'startgg') {
    if (!props.startgg.selectedTournamentSlug) {
      notifyWarning(t('playersSelectTournamentFirst'));
      return;
    }
    setupStep.value = 3;
  } else if (bracketStore.provider === 'challonge') {
    setupStep.value = 3;
  }
};

const onContinueChallongeFetch = () => {
  if (!props.challonge.selectedTournamentSlug) {
    notifyWarning(t('playersSelectTournamentFirst'));
    return;
  }
  setupStep.value = 4;
};

const onContinueStep3 = () => {
  if (!bracketStore.startggGroupId) {
    notifyWarning(t('tournamentSelectPoolGroup'));
    return;
  }
  setupStep.value = 4;
};

const finishPinTournament = () => {
  if (
    bracketStore.provider === 'challonge' &&
    props.challonge.selectedTournamentSlug &&
    bracketStore.challongeTournamentSlug !== props.challonge.selectedTournamentSlug
  ) {
    bracketStore.challongeTournamentSlug = props.challonge.selectedTournamentSlug;
    void bracketStore.fetchChallongeMatches(props.challonge.selectedTournamentSlug);
  }
  const selectedName =
    bracketStore.provider === 'startgg'
      ? props.startgg.selectedTournamentOption?.name || bracketStore.startggTournamentSlug
      : props.challonge.selectedTournamentOption?.name || bracketStore.challongeTournamentSlug;
  bracketStore.attachTournament(selectedName || undefined);
  setupStep.value = 1;
  emit('pinned');
  isOpen.value = false;
};

const onImportAndPin = async () => {
  isImportingPlayers.value = true;
  try {
    if (bracketStore.provider === 'startgg' && props.startgg.selectedTournamentOption) {
      await props.startgg.autoImportAllPlayers(props.startgg.selectedTournamentOption);
    } else if (bracketStore.provider === 'challonge' && props.challonge.selectedTournamentOption) {
      await props.challonge.autoImportAllPlayers(props.challonge.selectedTournamentOption);
    }
  } catch {
    notifyWarning(t('bracketAttachPartial'));
  } finally {
    isImportingPlayers.value = false;
  }
  finishPinTournament();
};
</script>

<template>
  <QDialog
    v-model="isOpen"
    :persistent="isCreatingTournament || isImportingPlayers"
    backdrop-filter="blur(4px) brightness(60%)"
  >
    <QCard flat bordered class="glass-panel card-accent-top setup-dialog">
      <div class="setup-dialog__header">
        <div>
          <div class="text-subtitle1 text-weight-bold text-primary row items-center">
            <QIcon name="account_tree" size="sm" class="q-mr-xs" />
            {{ t('tournamentSetupDialogTitle') }}
          </div>
          <div class="text-caption text-grey-5">
            {{ t('tournamentSetupDialogSubtitle') }}
          </div>
        </div>
        <QBtn v-close-popup icon="close" flat round dense size="sm" color="grey-5" />
      </div>
      <QStepper v-model="setupStep" vertical color="primary" animated flat class="bg-transparent">
        <QStep :name="1" :title="t('bracketProvider')" icon="settings" :done="setupStep > 1">
          <div class="row q-gutter-sm">
            <QBtn
              flat
              no-caps
              class="select-toggle-btn"
              :class="{ 'active-selection': bracketStore.provider === 'startgg' }"
              @click="setProvider('startgg')"
            >
              <img
                :src="startggSvgUrl"
                alt="start.gg"
                style="width: 16px; height: 16px; margin-right: 8px"
              />
              start.gg
            </QBtn>
            <QBtn
              flat
              no-caps
              class="select-toggle-btn"
              :class="{ 'active-selection': bracketStore.provider === 'challonge' }"
              @click="setProvider('challonge')"
            >
              <img
                :src="challongeIcoUrl"
                alt="Challonge"
                style="width: 16px; height: 16px; margin-right: 8px"
              />
              Challonge
            </QBtn>
          </div>
          <QStepperNavigation>
            <QBtn
              unelevated
              no-caps
              color="primary"
              :label="t('tournamentBtnContinue')"
              class="primary-action-btn"
              @click="onContinueStep1"
            />
          </QStepperNavigation>
        </QStep>

        <QStep
          v-if="bracketStore.provider === 'startgg'"
          :name="2"
          :title="t('bracketTournament')"
          icon="search"
          :done="setupStep > 2"
        >
          <TournamentSearchSelect
            v-model="startggSelectedSlug"
            provider="startgg"
            :integration="startgg"
            show-admin-warning
          />

          <QStepperNavigation>
            <QBtn
              unelevated
              no-caps
              color="primary"
              :label="t('tournamentBtnContinue')"
              class="primary-action-btn"
              @click="onContinueStep2"
            />
            <QBtn
              flat
              no-caps
              color="primary"
              :label="t('tournamentBtnBack')"
              class="flat-back-btn q-ml-sm"
              @click="setupStep = 1"
            />
          </QStepperNavigation>
        </QStep>

        <QStep
          v-else-if="bracketStore.provider === 'challonge'"
          :name="2"
          :title="t('tournamentStepAction')"
          icon="tune"
          :done="setupStep > 2"
        >
          <div class="column q-gutter-sm">
            <div class="text-caption text-grey-5 q-mb-xs">
              {{ t('tournamentActionPrompt') }}
            </div>
            <QBtn
              flat
              no-caps
              align="left"
              class="select-toggle-btn"
              :class="{ 'active-selection': challongeMode === 'fetch' }"
              @click="challongeMode = 'fetch'"
            >
              <div class="row items-center q-gutter-md full-width">
                <QIcon name="search" size="20px" color="primary" />
                <div class="column">
                  <div class="text-weight-medium">
                    {{ t('tournamentActionFetch') }}
                  </div>
                  <div class="text-caption text-grey-5">
                    {{ t('tournamentActionFetchDesc') }}
                  </div>
                </div>
              </div>
            </QBtn>
            <QBtn
              flat
              no-caps
              align="left"
              class="select-toggle-btn"
              :class="{ 'active-selection': challongeMode === 'create' }"
              @click="challongeMode = 'create'"
            >
              <div class="row items-center q-gutter-md full-width">
                <QIcon name="add_circle_outline" size="20px" color="primary" />
                <div class="column">
                  <div class="text-weight-medium">
                    {{ t('tournamentActionCreate') }}
                  </div>
                  <div class="text-caption text-grey-5">
                    {{ t('tournamentActionCreateDesc') }}
                  </div>
                </div>
              </div>
            </QBtn>
          </div>
          <QStepperNavigation>
            <QBtn
              unelevated
              no-caps
              color="primary"
              :label="t('tournamentBtnContinue')"
              class="primary-action-btn"
              @click="onContinueStep2"
            />
            <QBtn
              flat
              no-caps
              color="primary"
              :label="t('tournamentBtnBack')"
              class="flat-back-btn q-ml-sm"
              @click="setupStep = 1"
            />
          </QStepperNavigation>
        </QStep>

        <QStep
          v-if="bracketStore.provider === 'startgg'"
          :name="3"
          :title="t('tournamentStepSelectBracket')"
          icon="account_tree"
          :done="setupStep > 3"
        >
          <div class="column q-gutter-md">
            <QSelect
              v-if="bracketStore.events.length"
              v-model="bracketStore.startggEventId"
              :options="bracketStore.events"
              option-value="id"
              option-label="name"
              emit-value
              map-options
              dense
              options-dense
              outlined
              color="primary"
              :label="t('bracketEvent')"
              class="desk-field"
              popup-content-class="glass-panel glass-dropdown"
              @update:model-value="bracketStore.fetchStartggPhases"
            />

            <QSelect
              v-if="bracketStore.phases.length"
              v-model="bracketStore.startggPhaseId"
              :options="bracketStore.phases"
              option-value="id"
              option-label="name"
              emit-value
              map-options
              dense
              options-dense
              outlined
              color="primary"
              :label="t('bracketPhase')"
              class="desk-field"
              popup-content-class="glass-panel glass-dropdown"
              @update:model-value="bracketStore.fetchStartggGroups"
            />

            <QSelect
              v-if="bracketStore.groups.length"
              v-model="bracketStore.startggGroupId"
              :options="bracketStore.groups"
              option-value="id"
              option-label="name"
              emit-value
              map-options
              dense
              options-dense
              outlined
              color="primary"
              :label="t('bracketPool')"
              class="desk-field"
              popup-content-class="glass-panel glass-dropdown"
              @update:model-value="bracketStore.fetchStartggSets"
            />
          </div>
          <QStepperNavigation>
            <QBtn
              unelevated
              no-caps
              color="primary"
              :label="t('tournamentBtnContinue')"
              class="primary-action-btn"
              @click="onContinueStep3"
            />
            <QBtn
              flat
              no-caps
              color="primary"
              :label="t('tournamentBtnBack')"
              class="flat-back-btn q-ml-sm"
              @click="setupStep = 2"
            />
          </QStepperNavigation>
        </QStep>

        <QStep
          v-else-if="bracketStore.provider === 'challonge'"
          :name="3"
          :title="challongeMode === 'create' ? t('challongeCreateTitle') : t('bracketTournament')"
          :icon="challongeMode === 'create' ? 'add_circle' : 'search'"
          :done="setupStep > 3"
        >
          <div v-if="challongeMode === 'fetch'" class="column q-gutter-md">
            <TournamentSearchSelect
              v-model="challongeSelectedSlug"
              provider="challonge"
              :integration="challonge"
              show-admin-warning
            />

            <QStepperNavigation>
              <QBtn
                unelevated
                no-caps
                color="primary"
                :label="t('tournamentBtnContinue')"
                class="primary-action-btn"
                @click="onContinueChallongeFetch"
              />
              <QBtn
                flat
                no-caps
                color="primary"
                :label="t('tournamentBtnBack')"
                class="flat-back-btn q-ml-sm"
                @click="setupStep = 2"
              />
            </QStepperNavigation>
          </div>

          <div v-else class="column q-gutter-sm">
            <div class="text-caption text-grey-5">
              {{ t('challongeCreateSubtitle') }}
            </div>
            <QInput
              v-model="createForm.name"
              dense
              outlined
              color="primary"
              :label="t('challongeFieldName') + ' *'"
              class="desk-field"
            />
            <QSelect
              v-model="createForm.tournamentType"
              :options="challongeFormatOptions"
              option-value="value"
              option-label="label"
              emit-value
              map-options
              dense
              options-dense
              outlined
              color="primary"
              :label="t('challongeFieldFormat')"
              class="desk-field"
              popup-content-class="glass-panel glass-dropdown"
            />
            <QInput
              v-model="createForm.url"
              dense
              outlined
              color="primary"
              :label="t('challongeFieldUrl')"
              :placeholder="t('challongeFieldUrlPlaceholder')"
              class="desk-field"
            />
            <QInput
              v-model="createForm.gameName"
              dense
              outlined
              color="primary"
              :label="t('challongeFieldGame')"
              :placeholder="t('challongeFieldGamePlaceholder')"
              class="desk-field"
            />
            <QInput
              v-model="createForm.description"
              dense
              outlined
              color="primary"
              type="textarea"
              autogrow
              :label="t('challongeFieldDescription')"
              class="desk-field"
            />

            <QBtn
              flat
              dense
              no-caps
              size="sm"
              color="grey-5"
              :icon="showCreateAdvanced ? 'expand_less' : 'expand_more'"
              :label="t('challongeCreateAdvancedToggle')"
              class="self-start q-mt-xs"
              @click="showCreateAdvanced = !showCreateAdvanced"
            />

            <div
              v-if="showCreateAdvanced"
              class="setup-dialog__advanced column q-gutter-sm q-pa-sm"
            >
              <QInput
                v-model.number="createForm.checkInDuration"
                type="number"
                min="0"
                dense
                outlined
                color="primary"
                :label="t('challongeFieldCheckInMinutes')"
                :hint="t('challongeFieldCheckInHint')"
                class="desk-field"
              />
              <QSelect
                v-if="createForm.tournamentType === 'double elimination'"
                v-model="createForm.grandFinalsModifier"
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
                class="desk-field"
                popup-content-class="glass-panel glass-dropdown"
              />
              <QToggle
                v-model="createForm.openSignup"
                dense
                color="primary"
                :label="t('challongeFieldOpenSignup')"
              />
              <QToggle
                v-if="createForm.tournamentType === 'single elimination'"
                v-model="createForm.holdThirdPlaceMatch"
                dense
                color="primary"
                :label="t('challongeFieldThirdPlace')"
              />
            </div>

            <QStepperNavigation>
              <QBtn
                unelevated
                no-caps
                color="primary"
                icon="add_circle"
                :label="t('challongeBtnCreate')"
                class="primary-action-btn"
                :loading="isCreatingTournament"
                @click="handleCreateChallongeTournament"
              />
              <QBtn
                flat
                no-caps
                color="primary"
                :label="t('tournamentBtnBack')"
                class="flat-back-btn q-ml-sm"
                @click="setupStep = 2"
              />
            </QStepperNavigation>
          </div>
        </QStep>

        <QStep :name="4" :title="t('tournamentStepReadyTitle')" icon="check">
          <div class="q-mb-md text-grey-4 text-body2">
            {{ t('tournamentStepReadyDesc') }}
          </div>
          <QStepperNavigation class="column q-gutter-y-sm">
            <QBtn
              unelevated
              no-caps
              color="primary"
              icon="group_add"
              :label="t('tournamentStepImportAndPin')"
              class="primary-action-btn full-width"
              :loading="isImportingPlayers"
              @click="onImportAndPin"
            />
            <QBtn
              outline
              no-caps
              color="grey-4"
              icon="push_pin"
              :label="t('tournamentStepPinOnly')"
              class="subtle-action-btn full-width"
              :disable="isImportingPlayers"
              @click="finishPinTournament"
            />
            <QBtn
              flat
              no-caps
              color="primary"
              :label="t('tournamentBtnBack')"
              class="flat-back-btn full-width"
              :disable="isImportingPlayers"
              @click="setupStep = 3"
            />
          </QStepperNavigation>
        </QStep>
      </QStepper>
    </QCard>
  </QDialog>
</template>

<style scoped lang="scss">
.setup-dialog {
  width: min(500px, 92vw);
  border-radius: 12px !important;
}

.setup-dialog__header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 10px;
  padding: 16px 18px 12px;
  border-bottom: 1px solid var(--border-subtle);
}

.setup-dialog__advanced {
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
}
</style>
