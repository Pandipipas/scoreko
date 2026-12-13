<script setup lang="ts">
import { ref, watch } from 'vue';
import { useDashboardUi } from '../../composables/useDashboardUi';
import type { IntegrationHandle } from '../../composables/useIntegration';
import { useNotify } from '../../composables/useNotify';
import { t } from '../../i18n';
import challongeIcoUrl from '../../assets/challonge.ico';
import startggSvgUrl from '../../assets/startgg.svg';
import TournamentSearchSelect from '../tournament/TournamentSearchSelect.vue';

defineOptions({ name: 'PlayerTournamentImportDialog' });

export interface Props {
  modelValue: boolean;
  startgg: IntegrationHandle;
  challonge: IntegrationHandle;
  startggSlug?: string;
  challongeSlug?: string;
}

const props = withDefaults(defineProps<Props>(), {
  startggSlug: '',
  challongeSlug: '',
});

const emit = defineEmits<{
  'update:modelValue': [value: boolean];
  'update:startggSlug': [value: string];
  'update:challongeSlug': [value: string];
}>();

const { notifyWarning, notifyError } = useNotify();
const ux = useDashboardUi();

const setupStep = ref(1);
const provider = ref<'startgg' | 'challonge' | null>(null);

watch(
  () => props.modelValue,
  (open) => {
    if (open) {
      setupStep.value = 1;
      provider.value = null;
    }
  },
);

const setProvider = (prov: 'startgg' | 'challonge') => {
  provider.value = prov;
};

const onContinueStep1 = () => {
  if (!provider.value) {
    notifyWarning(t('tournamentProviderRequired'));
    return;
  }
  if (provider.value === 'startgg' && !props.startgg.hasTokenConfigured) {
    notifyError(t('playersStartggNotConnected'), {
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
  if (provider.value === 'challonge' && !props.challonge.hasTokenConfigured) {
    notifyError(t('playersChallongeNotConnected'), {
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
  if (provider.value === 'startgg' && !props.startggSlug) {
    notifyWarning(t('playersSelectTournamentFirst'));
    return;
  }
  if (provider.value === 'challonge' && !props.challongeSlug) {
    notifyWarning(t('playersSelectTournamentFirst'));
    return;
  }
  if (provider.value === 'startgg') {
    props.startgg.openSelectedTournamentImportDialog();
  } else {
    props.challonge.openSelectedTournamentImportDialog();
  }
  emit('update:modelValue', false);
};
</script>

<template>
  <QDialog
    :model-value="modelValue"
    backdrop-filter="blur(4px) brightness(60%)"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <QCard flat bordered class="glass-panel card-accent-top tournament-import-card">
      <div class="tournament-import__header">
        <div>
          <div class="text-subtitle1 text-weight-bold row items-center">
            <QIcon name="emoji_events" size="20px" class="q-mr-xs text-primary" />
            {{ t('playersTournamentImportHeader') }}
          </div>
          <div class="text-caption text-grey-5 q-mt-xs">
            {{ t('playersTournamentImportSubtitle') }}
          </div>
        </div>
        <QBtn v-close-popup flat round dense size="sm" icon="close" color="grey-5" />
      </div>
      <QStepper
        v-model="setupStep"
        vertical
        color="primary"
        animated
        flat
        class="transparent-stepper"
      >
        <QStep :name="1" :title="t('bracketProvider')" icon="settings" :done="setupStep > 1">
          <div class="row q-gutter-x-sm">
            <QBtn
              flat
              no-caps
              class="select-toggle-btn col"
              :class="{ 'active-selection': provider === 'startgg' }"
              @click="setProvider('startgg')"
            >
              <img
                :src="startggSvgUrl"
                alt="start.gg"
                style="width: 16px; height: 16px; margin-right: 8px"
              />
              <span>start.gg</span>
              <QIcon
                :name="startgg.hasTokenConfigured ? 'check_circle' : 'radio_button_unchecked'"
                :color="startgg.hasTokenConfigured ? 'positive' : 'grey-6'"
                size="14px"
                class="q-ml-xs"
              />
            </QBtn>
            <QBtn
              flat
              no-caps
              class="select-toggle-btn col"
              :class="{ 'active-selection': provider === 'challonge' }"
              @click="setProvider('challonge')"
            >
              <img
                :src="challongeIcoUrl"
                alt="Challonge"
                style="width: 16px; height: 16px; margin-right: 8px; transform: scale(1.15)"
              />
              <span>Challonge</span>
              <QIcon
                :name="challonge.hasTokenConfigured ? 'check_circle' : 'radio_button_unchecked'"
                :color="challonge.hasTokenConfigured ? 'positive' : 'grey-6'"
                size="14px"
                class="q-ml-xs"
              />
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

        <QStep :name="2" :title="t('bracketTournament')" icon="emoji_events" :done="setupStep > 2">
          <TournamentSearchSelect
            v-if="provider === 'startgg'"
            :model-value="startggSlug"
            provider="startgg"
            :integration="startgg"
            @update:model-value="emit('update:startggSlug', $event)"
          />

          <TournamentSearchSelect
            v-if="provider === 'challonge'"
            :model-value="challongeSlug"
            provider="challonge"
            :integration="challonge"
            @update:model-value="emit('update:challongeSlug', $event)"
          />

          <QStepperNavigation>
            <QBtn
              unelevated
              no-caps
              color="primary"
              :label="t('playersSelectPlayersBtn')"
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
      </QStepper>
    </QCard>
  </QDialog>
</template>

<style scoped>
.tournament-import-card {
  width: min(540px, 92vw);
  border-radius: 12px !important;
}

.tournament-import__header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 10px;
  padding: 14px 18px 12px;
  border-bottom: 1px solid var(--border-subtle);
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
</style>
