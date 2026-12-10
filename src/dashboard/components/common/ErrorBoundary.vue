<script setup lang="ts">
import { computed, onErrorCaptured, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { t } from '../../i18n';

defineOptions({ name: 'ErrorBoundary' });

const props = withDefaults(
  defineProps<{
    externalError?: Error | null;
  }>(),
  {
    externalError: null,
  },
);

const emit = defineEmits<{
  reset: [];
}>();

const route = useRoute();
const router = useRouter();

const capturedError = ref<Error | null>(null);
const renderKey = ref(0);

const activeError = computed(() => props.externalError ?? capturedError.value);

onErrorCaptured((err) => {
  console.error('[ErrorBoundary] Captured UI error:', err);
  capturedError.value = err instanceof Error ? err : new Error(String(err));
  return false;
});

watch(
  () => route.fullPath,
  () => {
    if (capturedError.value) {
      capturedError.value = null;
    }
  },
);

const handleRetry = (): void => {
  capturedError.value = null;
  renderKey.value += 1;
  emit('reset');
};

const handleGoHome = (): void => {
  capturedError.value = null;
  renderKey.value += 1;
  emit('reset');
  if (route.path !== '/') {
    void router.push('/');
  }
};

const handleReload = (): void => {
  window.location.reload();
};
</script>

<template>
  <div v-if="activeError" class="flex flex-center q-pa-lg error-boundary-wrapper">
    <QCard class="glass-panel card-accent-top error-boundary-card text-center q-pa-xl">
      <QCardSection class="q-pb-none">
        <QIcon name="error_outline" size="3.5rem" color="negative" class="q-mb-md" />
        <h1 class="text-h5 text-weight-semibold q-my-none q-mb-sm error-boundary-title">
          {{ t('errorBoundaryTitle') }}
        </h1>
        <p class="text-body2 q-mb-md error-boundary-desc">
          {{ t('errorBoundaryDescription') }}
        </p>
        <div class="error-boundary-details q-pa-sm q-mb-lg text-caption text-left">
          <div class="text-weight-medium q-mb-xs">
            {{ t('errorBoundaryDetails') }}
          </div>
          <code>{{ activeError.message }}</code>
        </div>
      </QCardSection>

      <QCardActions align="center" class="q-gutter-sm">
        <QBtn
          unelevated
          no-caps
          color="primary"
          icon="refresh"
          :label="t('errorBoundaryRetry')"
          class="primary-action-btn"
          @click="handleRetry"
        />
        <QBtn
          flat
          no-caps
          color="grey-4"
          icon="home"
          :label="t('errorBoundaryGoHome')"
          class="subtle-action-btn"
          @click="handleGoHome"
        />
        <QBtn
          flat
          no-caps
          color="grey-5"
          icon="restart_alt"
          :label="t('errorBoundaryReloadApp')"
          class="subtle-action-btn"
          @click="handleReload"
        />
      </QCardActions>
    </QCard>
  </div>
  <div v-else :key="renderKey" class="error-boundary-content">
    <slot />
  </div>
</template>

<style scoped>
.error-boundary-wrapper {
  min-height: calc(100vh - 48px);
}

.error-boundary-card {
  max-width: 540px;
  width: 100%;
  border-radius: 12px;
}

.error-boundary-title {
  color: var(--text-base);
}

.error-boundary-desc {
  color: var(--text-muted);
}

.error-boundary-details {
  font-family: var(--font-mono);
  background: rgba(255, 82, 82, 0.08);
  border: 1px solid rgba(255, 82, 82, 0.25);
  border-radius: 8px;
  color: var(--text-muted);
  word-break: break-word;
}

.error-boundary-content {
  display: contents;
}
</style>
