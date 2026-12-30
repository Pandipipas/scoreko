<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import {
  getShortcutSummary,
  findShortcutConflicts,
  getConflictingActions,
} from '@/shared/settings';
import { t } from '../../i18n';
import {
  eventToShortcut,
  hasAltGrModifier,
  isValidShortcut,
  type ShortcutAction,
  useShortcutSettingsStore,
} from '../../stores/shortcut-settings';

defineOptions({ name: 'SettingsShortcutsTab' });

interface Props {
  active: boolean;
}

const props = defineProps<Props>();

const shortcutSettingsStore = useShortcutSettingsStore();
const recordingAction = ref<ShortcutAction | null>(null);
const shortcutsContainerRef = ref<HTMLElement | null>(null);
const validationError = ref('');

const isRecording = (action: ShortcutAction) => recordingAction.value === action;

const shortcutFields = computed<{ action: ShortcutAction; label: string; hint: string }[]>(() => [
  {
    action: 'leftIncrement',
    label: t('settingsShortcutLeftIncrementLabel'),
    hint: t('settingsShortcutLeftIncrementHint'),
  },
  {
    action: 'leftDecrement',
    label: t('settingsShortcutLeftDecrementLabel'),
    hint: t('settingsShortcutLeftDecrementHint'),
  },
  {
    action: 'rightIncrement',
    label: t('settingsShortcutRightIncrementLabel'),
    hint: t('settingsShortcutRightIncrementHint'),
  },
  {
    action: 'rightDecrement',
    label: t('settingsShortcutRightDecrementLabel'),
    hint: t('settingsShortcutRightDecrementHint'),
  },
  {
    action: 'swapSides',
    label: t('settingsShortcutSwapLabel'),
    hint: t('settingsShortcutSwapHint'),
  },
  {
    action: 'resetScores',
    label: t('settingsShortcutResetScoresLabel'),
    hint: t('settingsShortcutResetScoresHint'),
  },
  {
    action: 'clearScoreboard',
    label: t('settingsShortcutClearLabel'),
    hint: t('settingsShortcutClearHint'),
  },
  {
    action: 'openReport',
    label: t('settingsShortcutOpenReportLabel'),
    hint: t('settingsShortcutOpenReportHint'),
  },
]);

const shortcutLabelMap = computed<Record<ShortcutAction, string>>(() => {
  const map = {} as Record<ShortcutAction, string>;
  for (const field of shortcutFields.value) {
    map[field.action] = field.label;
  }
  return map;
});

const conflictingActions = computed(() => findShortcutConflicts(shortcutSettingsStore.shortcuts));

const altGrActions = computed(() => {
  const matches = new Set<ShortcutAction>();
  for (const [action, binding] of Object.entries(shortcutSettingsStore.shortcuts) as [
    ShortcutAction,
    string,
  ][]) {
    if (binding && hasAltGrModifier(binding)) {
      matches.add(action);
    }
  }
  return matches;
});

const shortcutErrorActions = computed(
  () => new Set(Object.keys(shortcutSettingsStore.shortcutStatus.errors) as ShortcutAction[]),
);

const registeredActionSet = computed(
  () => new Set(shortcutSettingsStore.shortcutStatus.registered),
);

const shortcutSummary = computed(() =>
  getShortcutSummary(shortcutSettingsStore.shortcuts, shortcutSettingsStore.shortcutStatus),
);

const formatConflictDetails = (action: ShortcutAction): string => {
  const conflicts = getConflictingActions(shortcutSettingsStore.shortcuts, action);
  if (conflicts.length === 0) return '';
  const names = conflicts.map((peer) => shortcutLabelMap.value[peer] ?? peer).join(', ');
  return t('settingsShortcutConflictWith', { actions: names });
};

const stopRecording = (resumeBackend = true) => {
  if (!recordingAction.value) return;
  recordingAction.value = null;
  if (resumeBackend) {
    void shortcutSettingsStore.setShortcutsPaused(false);
  }
  if (typeof document !== 'undefined') {
    delete document.body.dataset.shortcutRecording;
    document.removeEventListener('mousedown', onDocumentMousedown);
  }
  if (typeof window !== 'undefined') {
    window.removeEventListener('keydown', onRecordKeydown, true);
  }
};

const onRecordKeydown = (event: KeyboardEvent) => {
  const currentAction = recordingAction.value;
  if (!currentAction) return;
  if (event.key === 'Escape') {
    validationError.value = '';
    event.preventDefault();
    event.stopPropagation();
    stopRecording();
    return;
  }

  const shortcut = eventToShortcut(event);
  if (!shortcut) return;
  event.preventDefault();
  event.stopPropagation();
  if (!isValidShortcut(shortcut)) {
    validationError.value = t('settingsShortcutModifierRequired');
    return;
  }
  validationError.value = '';
  stopRecording(false);
  void shortcutSettingsStore.setShortcut(currentAction, shortcut);
};

const onDocumentMousedown = (event: MouseEvent) => {
  if (
    recordingAction.value &&
    shortcutsContainerRef.value &&
    !shortcutsContainerRef.value.contains(event.target as Node)
  ) {
    validationError.value = '';
    stopRecording();
  }
};

const startRecording = (action: ShortcutAction) => {
  if (isRecording(action)) {
    validationError.value = '';
    stopRecording();
    return;
  }
  stopRecording();
  validationError.value = '';
  recordingAction.value = action;
  void shortcutSettingsStore.setShortcutsPaused(true);
  if (typeof document !== 'undefined') {
    document.body.dataset.shortcutRecording = 'true';
    document.addEventListener('mousedown', onDocumentMousedown);
  }
  if (typeof window !== 'undefined') {
    window.addEventListener('keydown', onRecordKeydown, true);
  }
};

const onShortcutsToggle = (enabled: boolean) => {
  stopRecording();
  void shortcutSettingsStore.setShortcutsEnabled(enabled);
};

const clearSingleShortcut = (action: ShortcutAction) => {
  validationError.value = '';
  void shortcutSettingsStore.clearShortcut(action);
};

const resetSingleShortcut = (action: ShortcutAction) => {
  validationError.value = '';
  void shortcutSettingsStore.resetShortcut(action);
};

const resetAllShortcuts = () => {
  validationError.value = '';
  stopRecording();
  void shortcutSettingsStore.resetShortcuts();
};

watch(
  () => props.active,
  (isActive) => {
    if (!isActive) {
      validationError.value = '';
      stopRecording();
    }
  },
);

onBeforeUnmount(() => {
  stopRecording();
});
</script>

<template>
  <div ref="shortcutsContainerRef" class="row q-col-gutter-md">
    <div class="col-12 col-sm-6">
      <div class="desk-section-card card-accent-top settings-card full-height dashboard-stagger-1">
        <div class="desk-section-card__body row items-center justify-between no-wrap q-gutter-md">
          <div class="min-w-0">
            <div class="text-body2 text-weight-medium">
              {{ t('settingsShortcutsEnabledLabel') }}
            </div>
            <div class="text-caption text-grey-6">
              {{ t('settingsShortcutsEnabledHint') }}
            </div>
          </div>
          <QToggle
            :model-value="shortcutSettingsStore.shortcutsEnabled"
            color="primary"
            dense
            :disable="!shortcutSettingsStore.shortcutStatus.supported"
            @update:model-value="onShortcutsToggle"
          />
        </div>
      </div>
    </div>

    <div class="col-12 col-sm-6">
      <div class="desk-section-card card-accent-top settings-card full-height dashboard-stagger-1">
        <div class="desk-section-card__body row items-center justify-between no-wrap q-gutter-md">
          <div class="min-w-0">
            <div class="text-body2 text-weight-medium">
              {{ t('settingsShowShortcutHintsLabel') }}
            </div>
            <div class="text-caption text-grey-6">
              {{ t('settingsShowShortcutHintsHint') }}
            </div>
          </div>
          <QToggle
            :model-value="shortcutSettingsStore.showShortcutHints"
            color="primary"
            dense
            @update:model-value="shortcutSettingsStore.setShowShortcutHints"
          />
        </div>
      </div>
    </div>

    <div class="col-12">
      <div class="desk-section-card settings-card dashboard-stagger-2">
        <div class="desk-section-card__body">
          <div class="row items-center justify-between q-mb-sm q-gutter-sm">
            <div>
              <div class="row items-center q-gutter-x-sm">
                <div class="text-subtitle1 text-weight-medium">
                  {{ t('settingsShortcutsTitle') }}
                </div>
                <span
                  v-if="
                    shortcutSettingsStore.shortcutStatus.supported &&
                    shortcutSettingsStore.shortcutsEnabled &&
                    shortcutSummary.configured > 0
                  "
                  class="shortcut-status-chip"
                  :class="
                    shortcutSummary.failed > 0
                      ? 'shortcut-status-chip--error'
                      : 'shortcut-status-chip--ok'
                  "
                >
                  {{
                    t('settingsShortcutsRegisteredSummary', {
                      registered: shortcutSummary.registered,
                      total: shortcutSummary.configured,
                    })
                  }}
                </span>
              </div>
              <div class="text-caption text-grey-6">
                {{ t('settingsShortcutsSubtitle') }}
              </div>
            </div>
            <QBtn
              class="subtle-action-btn"
              icon="restart_alt"
              dense
              no-caps
              size="sm"
              :label="t('settingsShortcutsResetAll')"
              :disable="!shortcutSettingsStore.shortcutStatus.supported"
              @click="resetAllShortcuts"
            >
              <QTooltip class="glass-tooltip">
                {{ t('tooltipResetShortcuts') }}
              </QTooltip>
            </QBtn>
          </div>

          <QBanner
            v-if="!shortcutSettingsStore.shortcutStatus.supported"
            class="shortcut-banner shortcut-banner--info q-mt-sm"
            rounded
            dense
          >
            <template #avatar>
              <QIcon name="info" color="primary" />
            </template>
            {{ t('settingsShortcutsUnsupported') }}
          </QBanner>

          <QBanner
            v-if="recordingAction"
            class="shortcut-banner shortcut-banner--info q-mt-sm"
            rounded
            dense
          >
            <template #avatar>
              <QIcon name="pause_circle" color="primary" />
            </template>
            {{ t('settingsShortcutsPaused') }}
          </QBanner>

          <QBanner v-if="validationError" class="bg-negative text-white q-mt-sm" rounded dense>
            <template #avatar>
              <QIcon name="error" color="white" />
            </template>
            {{ validationError }}
          </QBanner>

          <QBanner
            v-if="conflictingActions.size > 0"
            class="shortcut-banner shortcut-banner--warn q-mt-sm"
            rounded
            dense
          >
            <template #avatar>
              <QIcon name="warning" color="warning" />
            </template>
            {{ t('settingsShortcutConflictWarning') }}
          </QBanner>

          <QBanner
            v-else-if="altGrActions.size > 0"
            class="shortcut-banner shortcut-banner--warn q-mt-sm"
            rounded
            dense
          >
            <template #avatar>
              <QIcon name="warning" color="warning" />
            </template>
            {{ t('settingsShortcutAltGrWarning') }}
          </QBanner>

          <QList separator class="q-mt-md">
            <QItem v-for="field in shortcutFields" :key="field.action" class="q-px-none q-py-sm">
              <QItemSection>
                <div class="row items-center q-gutter-x-xs">
                  <QItemLabel class="text-body2 text-weight-medium">
                    {{ field.label }}
                  </QItemLabel>
                  <span
                    v-if="
                      shortcutSettingsStore.shortcutsEnabled &&
                      shortcutSettingsStore.shortcuts[field.action] &&
                      shortcutSettingsStore.shortcutStatus.errors[field.action]
                    "
                    class="shortcut-status-chip shortcut-status-chip--error"
                  >
                    <QIcon name="error_outline" size="12px" />
                    <QTooltip class="glass-tooltip">
                      {{
                        t('settingsShortcutStatusError', {
                          error: shortcutSettingsStore.shortcutStatus.errors[field.action] ?? '',
                        })
                      }}
                    </QTooltip>
                  </span>
                  <span
                    v-else-if="
                      shortcutSettingsStore.shortcutsEnabled &&
                      shortcutSettingsStore.shortcuts[field.action] &&
                      registeredActionSet.has(field.action)
                    "
                    class="shortcut-status-chip shortcut-status-chip--ok"
                  >
                    <QIcon name="check_circle" size="12px" />
                    <QTooltip class="glass-tooltip">
                      {{ t('settingsShortcutStatusRegistered') }}
                    </QTooltip>
                  </span>
                </div>
                <QItemLabel
                  caption
                  :class="{
                    'text-negative': isRecording(field.action),
                    'text-warning':
                      !isRecording(field.action) && conflictingActions.has(field.action),
                  }"
                >
                  {{
                    isRecording(field.action)
                      ? t('settingsShortcutRecordingHint')
                      : conflictingActions.has(field.action)
                        ? formatConflictDetails(field.action)
                        : field.hint
                  }}
                </QItemLabel>
              </QItemSection>
              <QItemSection side>
                <QInput
                  :model-value="shortcutSettingsStore.shortcuts[field.action]"
                  :placeholder="t('settingsShortcutPlaceholder')"
                  :disable="!shortcutSettingsStore.shortcutStatus.supported"
                  :color="
                    isRecording(field.action)
                      ? 'negative'
                      : shortcutErrorActions.has(field.action) ||
                          conflictingActions.has(field.action)
                        ? 'warning'
                        : 'primary'
                  "
                  readonly
                  dense
                  outlined
                  class="desk-field desk-field--compact shortcut-key-input"
                  style="min-width: 230px"
                >
                  <template #append>
                    <QBtn
                      flat
                      round
                      dense
                      :icon="isRecording(field.action) ? 'stop_circle' : 'keyboard'"
                      :color="isRecording(field.action) ? 'negative' : 'primary'"
                      :disable="!shortcutSettingsStore.shortcutStatus.supported"
                      :aria-label="
                        isRecording(field.action)
                          ? t('settingsShortcutStopRecording')
                          : t('settingsShortcutStartRecording')
                      "
                      @click="startRecording(field.action)"
                    />
                    <QBtn
                      v-if="shortcutSettingsStore.shortcuts[field.action]"
                      flat
                      round
                      dense
                      icon="close"
                      color="grey-5"
                      :disable="!shortcutSettingsStore.shortcutStatus.supported"
                      :aria-label="t('settingsShortcutClear')"
                      @click="clearSingleShortcut(field.action)"
                    >
                      <QTooltip class="glass-tooltip">
                        {{ t('settingsShortcutClear') }}
                      </QTooltip>
                    </QBtn>
                    <QBtn
                      flat
                      round
                      dense
                      icon="restart_alt"
                      color="grey-5"
                      :disable="!shortcutSettingsStore.shortcutStatus.supported"
                      :aria-label="t('settingsShortcutResetSingle')"
                      @click="resetSingleShortcut(field.action)"
                    >
                      <QTooltip class="glass-tooltip">
                        {{ t('settingsShortcutResetSingle') }}
                      </QTooltip>
                    </QBtn>
                  </template>
                </QInput>
              </QItemSection>
            </QItem>
          </QList>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.desk-section-card {
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  overflow: hidden;
}

.desk-section-card__body {
  padding: 14px 16px;
}

.settings-card {
  width: 100%;
}

.shortcut-key-input :deep(.q-field__native) {
  font-family: var(--font-mono);
  font-size: 0.78rem;
}

.shortcut-status-chip {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 2px 7px;
  border-radius: 999px;
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
  font-size: 0.68rem;
  font-weight: 600;
  line-height: 1.2;
}

.shortcut-status-chip--ok {
  background: rgba(33, 186, 69, 0.14);
  color: var(--q-positive);
  border: 1px solid rgba(33, 186, 69, 0.35);
}

.shortcut-status-chip--error {
  background: rgba(244, 67, 54, 0.14);
  color: var(--q-negative);
  border: 1px solid rgba(244, 67, 54, 0.35);
}

.shortcut-banner {
  border: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.22);
  color: var(--text-base);
}

.shortcut-banner--info {
  border-color: rgba(230, 107, 60, 0.35);
}

.shortcut-banner--warn {
  border-color: rgba(255, 193, 7, 0.35);
  background: rgba(255, 193, 7, 0.1);
}
</style>
