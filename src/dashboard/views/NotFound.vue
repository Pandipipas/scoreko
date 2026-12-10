<script setup lang="ts">
import { useHead } from '@unhead/vue';
import { t } from '../i18n';

defineOptions({ name: 'NotFoundView' });

useHead(() => ({ title: t('notFoundTitle') }));
</script>

<template>
  <QPage class="flex flex-center q-pa-lg">
    <QCard class="glass-panel card-accent-top not-found-card text-center q-pa-xl">
      <QCardSection class="q-pb-none">
        <div class="not-found-code text-weight-bold q-mb-sm">404</div>
        <h1 class="text-h5 text-weight-semibold q-my-none q-mb-sm not-found-title">
          {{ t('notFoundHeading') }}
        </h1>
        <p class="text-body2 q-mb-lg not-found-desc">
          {{ t('notFoundDescription') }}
        </p>
      </QCardSection>

      <QCardActions align="center">
        <QBtn
          to="/"
          unelevated
          no-caps
          color="primary"
          icon="home"
          :label="t('notFoundBackHome')"
          class="primary-action-btn q-px-lg"
        />
      </QCardActions>
    </QCard>
  </QPage>
</template>

<style scoped>
.not-found-card {
  max-width: 460px;
  width: 100%;
  border-radius: 12px;
}

.not-found-code {
  font-family: var(--font-mono);
  font-size: 4rem;
  line-height: 1;
  color: var(--q-primary);
  letter-spacing: -0.04em;
}

.not-found-title {
  color: var(--text-base);
}

.not-found-desc {
  color: var(--text-muted);
}
</style>
