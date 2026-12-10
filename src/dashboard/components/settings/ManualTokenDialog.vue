<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { t } from '../../i18n';

defineOptions({ name: 'ManualTokenDialog' });

interface Props {
  modelValue: boolean;
  provider: 'startgg' | 'challonge';
  hasTokenConfigured: boolean;
  saving?: boolean;
}

const props = withDefaults(defineProps<Props>(), {
  saving: false,
});

const emit = defineEmits<{
  'update:modelValue': [value: boolean];
  save: [token: string];
  delete: [];
}>();

const tokenDraft = ref('');
const showToken = ref(false);

const titleText = computed(() =>
  props.provider === 'startgg'
    ? t('settingsStartggManualTitle')
    : t('settingsChallongeManualTitle'),
);

const descText = computed(() =>
  props.provider === 'startgg' ? t('settingsStartggManualDesc') : t('settingsChallongeManualDesc'),
);

const pasteLabel = computed(() =>
  props.provider === 'startgg'
    ? t('settingsStartggManualPaste')
    : t('settingsChallongeManualPaste'),
);

const submitToken = () => {
  const trimmed = tokenDraft.value.trim();
  if (props.saving || !trimmed) return;
  emit('save', trimmed);
};

watch(
  () => props.modelValue,
  (open) => {
    if (open) {
      tokenDraft.value = '';
      showToken.value = false;
    }
  },
);
</script>

<template>
  <QDialog
    :model-value="modelValue"
    :persistent="saving"
    backdrop-filter="blur(4px) brightness(60%)"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <QCard class="settings-dialog glass-panel card-accent-top">
      <div class="token-dialog__header">
        <div class="text-subtitle1 text-weight-bold">
          {{ titleText }}
        </div>
        <QBtn
          flat
          round
          dense
          size="sm"
          icon="close"
          color="grey-5"
          :disable="saving"
          @click="emit('update:modelValue', false)"
        />
      </div>

      <div class="token-dialog__body">
        <div class="text-body2 text-grey-3 q-mb-sm">
          {{ descText }}
        </div>
        <div class="token-steps-box q-mb-md">
          <ol v-if="provider === 'startgg'" class="q-pl-md q-ma-none settings-token-steps">
            <li>{{ t('settingsStartggManualStep1') }}</li>
            <li>{{ t('settingsStartggManualStep2') }}</li>
            <!-- eslint-disable-next-line vue/no-v-html -->
            <li v-html="t('settingsStartggManualStep3')" />
            <li>{{ t('settingsStartggManualStep4') }}</li>
            <li>{{ t('settingsStartggManualStep5') }}</li>
          </ol>
          <ol v-else class="q-pl-md q-ma-none settings-token-steps">
            <li>{{ t('settingsChallongeManualStep1') }}</li>
            <li>{{ t('settingsChallongeManualStep2') }}</li>
            <!-- eslint-disable-next-line vue/no-v-html -->
            <li v-html="t('settingsChallongeManualStep3')" />
            <li>{{ t('settingsChallongeManualStep4') }}</li>
          </ol>
        </div>

        <QInput
          v-model="tokenDraft"
          :label="pasteLabel"
          :type="showToken ? 'text' : 'password'"
          :disable="saving"
          dense
          outlined
          color="primary"
          autofocus
          class="desk-field"
          @keyup.enter="submitToken"
        >
          <template #append>
            <QBtn
              flat
              round
              dense
              size="sm"
              color="grey-5"
              :icon="showToken ? 'visibility_off' : 'visibility'"
              :aria-label="showToken ? t('settingsHideToken') : t('settingsShowToken')"
              @click="showToken = !showToken"
            />
          </template>
        </QInput>
      </div>

      <div class="token-dialog__footer">
        <QBtn
          class="subtle-action-btn"
          flat
          no-caps
          :disable="saving"
          :label="t('settingsManualCancel')"
          color="grey-5"
          @click="emit('update:modelValue', false)"
        />
        <div class="row items-center q-gutter-xs">
          <QBtn
            v-if="hasTokenConfigured"
            class="subtle-action-btn"
            flat
            no-caps
            color="negative"
            :disable="saving"
            :label="t('settingsManualDelete')"
            @click="emit('delete')"
          />
          <QBtn
            class="primary-action-btn"
            unelevated
            color="primary"
            no-caps
            :loading="saving"
            :disable="!tokenDraft.trim()"
            :label="t('settingsManualSave')"
            @click="submitToken"
          />
        </div>
      </div>
    </QCard>
  </QDialog>
</template>

<style scoped>
.settings-dialog {
  min-width: 320px;
  width: min(560px, 90vw);
  border-radius: 12px !important;
}

.token-dialog__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 14px 18px 12px;
  border-bottom: 1px solid var(--border-subtle);
}

.token-dialog__body {
  padding: 16px 18px;
}

.token-steps-box {
  padding: 10px 14px;
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
}

.token-dialog__footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 12px 18px 16px;
  border-top: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.16);
}

.settings-token-steps {
  line-height: 1.6;
  font-size: 0.82rem;
  color: var(--text-muted);
}
</style>
