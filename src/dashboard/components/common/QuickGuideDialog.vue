<script setup lang="ts">
import { computed, ref } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useDashboardUi } from '../../composables/useDashboardUi';
import { t } from '../../i18n';
import { type ShortcutAction, useShortcutSettingsStore } from '../../stores/shortcut-settings';
import KeycapHint from './KeycapHint.vue';

defineOptions({ name: 'QuickGuideDialog' });

const shortcutSettingsStore = useShortcutSettingsStore();
const ux = useDashboardUi();
const route = useRoute();
const router = useRouter();

const activeTab = ref<'shortcuts' | 'workflow' | 'tips'>('shortcuts');

const actionRows = computed<{ action: ShortcutAction; label: string }[]>(() => [
  { action: 'leftIncrement', label: t('settingsShortcutLeftIncrementLabel') },
  { action: 'leftDecrement', label: t('settingsShortcutLeftDecrementLabel') },
  { action: 'rightIncrement', label: t('settingsShortcutRightIncrementLabel') },
  { action: 'rightDecrement', label: t('settingsShortcutRightDecrementLabel') },
  { action: 'swapSides', label: t('settingsShortcutSwapLabel') },
  { action: 'resetScores', label: t('settingsShortcutResetScoresLabel') },
  { action: 'clearScoreboard', label: t('settingsShortcutClearLabel') },
  { action: 'openReport', label: t('settingsShortcutOpenReportLabel') },
]);

const platformRows = [
  { key: 'quickGuidePlatformsShared', startgg: true, challonge: true },
  { key: 'quickGuidePlatformsMultiEvent', startgg: true, challonge: false },
  { key: 'quickGuidePlatformsStreamQueue', startgg: true, challonge: false },
  { key: 'quickGuidePlatformsManage', startgg: false, challonge: true },
  { key: 'quickGuidePlatformsRoster', startgg: false, challonge: true },
] as const;

const replayInteractiveTour = () => {
  ux.quickGuideOpen.value = false;
  ux.startTourForRoute(route.path, () => router.push('/'));
};

const openShortcutSettings = () => {
  ux.quickGuideOpen.value = false;
  ux.openSettings('shortcuts');
};
</script>

<template>
  <QDialog v-model="ux.quickGuideOpen.value" backdrop-filter="blur(4px) brightness(60%)">
    <QCard class="glass-panel card-accent-top guide-dialog-card">
      <div class="guide-dialog__header">
        <div class="row items-center q-gutter-x-sm min-w-0">
          <QIcon name="help_outline" color="primary" size="22px" />
          <div class="min-w-0">
            <div class="text-subtitle1 text-weight-bold">
              {{ t('quickGuideTitle') }}
            </div>
            <div class="text-caption text-grey-5">
              {{ t('quickGuideSubtitle') }}
            </div>
          </div>
        </div>
        <QBtn
          flat
          round
          dense
          size="sm"
          icon="close"
          color="grey-5"
          @click="ux.quickGuideOpen.value = false"
        />
      </div>

      <div class="guide-dialog__tabs-wrap">
        <div class="guide-segmented" role="tablist">
          <button
            type="button"
            role="tab"
            :aria-selected="activeTab === 'shortcuts'"
            class="guide-segmented__btn"
            :class="{ 'is-active': activeTab === 'shortcuts' }"
            @click="activeTab = 'shortcuts'"
          >
            <QIcon name="keyboard" size="15px" />
            <span>{{ t('quickGuideTabShortcuts') }}</span>
          </button>
          <button
            type="button"
            role="tab"
            :aria-selected="activeTab === 'workflow'"
            class="guide-segmented__btn"
            :class="{ 'is-active': activeTab === 'workflow' }"
            @click="activeTab = 'workflow'"
          >
            <QIcon name="timeline" size="15px" />
            <span>{{ t('quickGuideTabWorkflow') }}</span>
          </button>
          <button
            type="button"
            role="tab"
            :aria-selected="activeTab === 'tips'"
            class="guide-segmented__btn"
            :class="{ 'is-active': activeTab === 'tips' }"
            @click="activeTab = 'tips'"
          >
            <QIcon name="tips_and_updates" size="15px" />
            <span>{{ t('quickGuideTabTips') }}</span>
          </button>
        </div>
      </div>

      <div class="guide-scroll-body">
        <div v-if="activeTab === 'shortcuts'">
          <div class="text-subtitle2 text-weight-bold q-mb-sm">
            {{ t('quickGuideShortcutsTitle') }}
          </div>
          <QBanner
            v-if="!shortcutSettingsStore.shortcutsEnabled"
            class="guide-muted-banner q-mb-sm"
            rounded
            dense
          >
            <div class="text-caption">
              {{ t('quickGuideShortcutsDisabledHint') }}
            </div>
          </QBanner>
          <div class="column q-gutter-y-xs">
            <div
              v-for="row in actionRows"
              :key="`guide-shortcut-${row.action}`"
              class="guide-shortcut-row"
            >
              <span class="text-body2">{{ row.label }}</span>
              <KeycapHint :keys="shortcutSettingsStore.shortcuts[row.action] || '—'" force />
            </div>
          </div>
        </div>

        <div v-else-if="activeTab === 'workflow'" class="column q-gutter-sm">
          <div v-for="stepNum in [1, 2, 3, 4]" :key="stepNum" class="guide-step-box">
            <div class="row items-center q-gutter-x-sm">
              <span class="guide-step-num">{{ stepNum }}</span>
              <div class="text-subtitle2 text-weight-bold text-primary">
                {{ t(`quickGuideFlowStep${stepNum}Title`) }}
              </div>
            </div>
            <div class="text-body2 text-grey-4 q-mt-xs">
              {{ t(`quickGuideFlowStep${stepNum}Desc`) }}
            </div>
          </div>
        </div>

        <div v-else class="column q-gutter-sm">
          <div
            v-for="tipNum in [1, 2, 3]"
            :key="tipNum"
            class="guide-step-box row items-start no-wrap q-gutter-x-sm"
          >
            <QIcon name="auto_awesome" color="primary" size="18px" class="q-mt-xs" />
            <div class="text-body2 text-grey-3">
              {{ t(`quickGuideTip${tipNum}`) }}
            </div>
          </div>

          <div class="guide-step-box guide-platforms">
            <div class="guide-platforms__head">
              <span class="text-caption text-weight-bold text-grey-3">
                {{ t('quickGuidePlatformsTitle') }}
              </span>
              <span class="guide-platforms__col">start.gg</span>
              <span class="guide-platforms__col">Challonge</span>
            </div>
            <div v-for="row in platformRows" :key="row.key" class="guide-platforms__row">
              <span class="text-caption text-grey-4">{{ t(row.key) }}</span>
              <QIcon
                :name="row.startgg ? 'check' : 'remove'"
                :color="row.startgg ? 'positive' : 'grey-7'"
                size="15px"
                class="guide-platforms__col"
              />
              <QIcon
                :name="row.challonge ? 'check' : 'remove'"
                :color="row.challonge ? 'positive' : 'grey-7'"
                size="15px"
                class="guide-platforms__col"
              />
            </div>
          </div>
        </div>
      </div>

      <div class="guide-dialog__footer">
        <QBtn
          flat
          no-caps
          size="sm"
          color="grey-4"
          icon="explore"
          :label="t('quickGuideStartTour')"
          class="subtle-action-btn"
          @click="replayInteractiveTour"
        />
        <QBtn
          outline
          no-caps
          size="sm"
          color="primary"
          icon="tune"
          :label="t('menuSettings')"
          class="subtle-action-btn"
          @click="openShortcutSettings"
        />
      </div>
    </QCard>
  </QDialog>
</template>

<style scoped lang="scss">
.guide-dialog-card {
  width: min(760px, 92vw);
  max-width: 92vw;
  border-radius: 12px !important;
}

.guide-dialog__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 14px 18px 12px;
  border-bottom: 1px solid var(--border-subtle);
}

.guide-dialog__tabs-wrap {
  padding: 10px 18px;
  border-bottom: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.14);
}

.guide-segmented {
  display: inline-grid;
  grid-template-columns: repeat(3, auto);
  gap: 4px;
  padding: 3px;
  border-radius: 9px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
}

.guide-segmented__btn {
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

.guide-scroll-body {
  padding: 16px 18px;
  max-height: 62vh;
  overflow-y: auto;
}

.guide-dialog__footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 12px 18px 14px;
  border-top: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.16);
}

.guide-muted-banner {
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  color: var(--text-muted);
}

.guide-shortcut-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 9px 12px;
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
}

.guide-step-box {
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
  padding: 12px 14px;
}

.guide-platforms {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.guide-platforms__head,
.guide-platforms__row {
  display: grid;
  grid-template-columns: 1fr 68px 68px;
  align-items: center;
  gap: 8px;
}

.guide-platforms__head {
  padding-bottom: 6px;
  border-bottom: 1px solid var(--border-subtle);
  font-size: 0.72rem;
  font-weight: 700;
  color: var(--text-muted);
}

.guide-platforms__col {
  justify-self: center;
  text-align: center;
}

.guide-step-num {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 20px;
  height: 20px;
  border-radius: 999px;
  background: var(--bg-primary-transparent);
  border: 1px solid rgba(230, 107, 60, 0.45);
  color: var(--q-primary);
  font-family: var(--font-mono);
  font-size: 0.7rem;
  font-weight: 700;
  flex-shrink: 0;
}

.min-w-0 {
  min-width: 0;
}
</style>
