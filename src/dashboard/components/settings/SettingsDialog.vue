<script setup lang="ts">
import { useDashboardUi } from '../../composables/useDashboardUi';
import { t } from '../../i18n';
import SettingsGeneralTab from './SettingsGeneralTab.vue';
import SettingsIntegrationsTab from './SettingsIntegrationsTab.vue';
import SettingsShortcutsTab from './SettingsShortcutsTab.vue';

defineOptions({ name: 'SettingsDialog' });

const ux = useDashboardUi();
</script>

<template>
  <QDialog v-model="ux.settingsOpen.value" backdrop-filter="blur(4px) brightness(60%)">
    <QCard class="glass-panel card-accent-top settings-dialog-card">
      <div class="settings-dialog__header">
        <div class="row items-center q-gutter-x-sm">
          <QIcon name="settings" color="primary" size="22px" />
          <div class="text-subtitle1 text-weight-bold">
            {{ t('settingsTitle') }}
          </div>
        </div>
        <QBtn flat round dense size="sm" icon="close" color="grey-5" @click="ux.closeSettings()" />
      </div>

      <div class="settings-dialog__tabs-wrap">
        <div class="settings-segmented" role="tablist">
          <button
            type="button"
            role="tab"
            :aria-selected="ux.settingsTab.value === 'general'"
            class="settings-segmented__btn"
            :class="{ 'is-active': ux.settingsTab.value === 'general' }"
            @click="ux.settingsTab.value = 'general'"
          >
            <QIcon name="tune" size="15px" />
            <span>{{ t('settingsCategoryGeneral') }}</span>
          </button>
          <button
            type="button"
            role="tab"
            :aria-selected="ux.settingsTab.value === 'shortcuts'"
            class="settings-segmented__btn"
            :class="{ 'is-active': ux.settingsTab.value === 'shortcuts' }"
            @click="ux.settingsTab.value = 'shortcuts'"
          >
            <QIcon name="keyboard" size="15px" />
            <span>{{ t('settingsTabShortcuts') }}</span>
          </button>
          <button
            type="button"
            role="tab"
            :aria-selected="ux.settingsTab.value === 'integrations'"
            class="settings-segmented__btn"
            :class="{ 'is-active': ux.settingsTab.value === 'integrations' }"
            @click="ux.settingsTab.value = 'integrations'"
          >
            <QIcon name="hub" size="15px" />
            <span>{{ t('settingsCategoryIntegrations') }}</span>
          </button>
        </div>
      </div>

      <div class="settings-scroll-body">
        <SettingsGeneralTab v-if="ux.settingsTab.value === 'general'" />
        <SettingsShortcutsTab
          v-else-if="ux.settingsTab.value === 'shortcuts'"
          :active="ux.settingsOpen.value && ux.settingsTab.value === 'shortcuts'"
        />
        <SettingsIntegrationsTab v-else />
      </div>
    </QCard>
  </QDialog>
</template>

<style scoped lang="scss">
.settings-dialog-card {
  width: min(920px, 94vw);
  max-width: 94vw;
  border-radius: 12px !important;
}

.settings-dialog__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 14px 18px 12px;
  border-bottom: 1px solid var(--border-subtle);
}

.settings-dialog__tabs-wrap {
  padding: 10px 18px;
  border-bottom: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.14);
}

.settings-segmented {
  display: inline-grid;
  grid-template-columns: repeat(3, auto);
  gap: 4px;
  padding: 3px;
  border-radius: 9px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
}

.settings-segmented__btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 30px;
  padding: 0 11px;
  border-radius: 6px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-muted);
  font-size: 0.76rem;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition:
    background-color 0.14s ease,
    color 0.14s ease,
    border-color 0.14s ease;

  &:hover:not(.is-active) {
    background: rgba(255, 255, 255, 0.05);
    color: var(--text-base);
  }

  &.is-active {
    background: var(--bg-primary-transparent);
    border-color: rgba(230, 107, 60, 0.45);
    color: var(--q-primary);
  }
}

.settings-scroll-body {
  padding: 16px 18px;
  max-height: 72vh;
  overflow-y: auto;
}
</style>
