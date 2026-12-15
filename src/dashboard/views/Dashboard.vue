<script setup lang="ts">
import { useHead } from '@unhead/vue';
import { computed, onMounted, onUnmounted, provide } from 'vue';
import { useDashboardUi } from '../composables/useDashboardUi';
import { t } from '../i18n';
import { useCharacterGame, CHARACTER_GAME_KEY } from '../composables/useCharacterGame';
import { usePacksStore } from '../stores/packs';
import { useScoreboardStore } from '../stores/scoreboard';
import { getBannerPalette } from '../util/scoreboard-banner';
import ScoreboardBanner from '../components/scoreboard/ScoreboardBanner.vue';
import ActiveMatchBanner from '../components/scoreboard/ActiveMatchBanner.vue';
import BracketPanel from '../components/scoreboard/BracketPanel.vue';
import CommentaryPanel from '../components/scoreboard/CommentaryPanel.vue';
import PlayerSidePanel from '../components/scoreboard/PlayerSidePanel.vue';
import ScoreCenterPanel from '../components/scoreboard/ScoreCenterPanel.vue';
import QuickMatchesPanel from '../components/tournament/QuickMatchesPanel.vue';

defineOptions({ name: 'DashboardView' });

useHead(() => ({ title: t('menuDashboard') }));

const characterGame = useCharacterGame();
provide(CHARACTER_GAME_KEY, characterGame);

const scoreboardStore = useScoreboardStore();
const packRegistry = usePacksStore();
const ux = useDashboardUi();

let tourTimer: ReturnType<typeof setTimeout> | null = null;

onMounted(() => {
  if (!ux.hasCompletedTour('dashboard')) {
    tourTimer = setTimeout(() => {
      tourTimer = null;
      ux.maybeAutoStartTour('dashboard');
    }, 350);
  }
});

onUnmounted(() => {
  if (tourTimer !== null) {
    clearTimeout(tourTimer);
    tourTimer = null;
  }
});

const dashboardPalette = computed(() =>
  getBannerPalette(scoreboardStore.scoreboard.game, packRegistry.registry?.packs),
);

const dashboardAccentStyle = computed(() => ({
  '--banner-accent-left': dashboardPalette.value.start,
  '--banner-accent-right': dashboardPalette.value.end,
}));
</script>

<template>
  <QPage class="app-page">
    <div class="app-page__inner dashboard-grid" :style="dashboardAccentStyle">
      <div class="dashboard-banner-row dashboard-stagger-1" data-tour="scoreboard-banner">
        <ScoreboardBanner />
      </div>

      <ActiveMatchBanner />

      <div class="dashboard-controls-row dashboard-stagger-2">
        <QCard
          class="dashboard-panel-card dashboard-panel-card--left glass-panel"
          data-tour="scoreboard-players"
        >
          <QCardSection class="dashboard-panel-content">
            <PlayerSidePanel side="left" />
          </QCardSection>
        </QCard>

        <QCard
          class="dashboard-panel-card dashboard-panel-card--center glass-panel"
          data-tour="scoreboard-center"
        >
          <QCardSection class="dashboard-panel-content">
            <ScoreCenterPanel />
          </QCardSection>
        </QCard>

        <QCard
          class="dashboard-panel-card dashboard-panel-card--right glass-panel"
          data-tour="scoreboard-players"
        >
          <QCardSection class="dashboard-panel-content">
            <PlayerSidePanel side="right" />
          </QCardSection>
        </QCard>
      </div>

      <div class="dashboard-bottom-row dashboard-stagger-3">
        <QCard class="dashboard-panel-card glass-panel" data-tour="scoreboard-commentary">
          <QCardSection class="dashboard-panel-content">
            <CommentaryPanel />
          </QCardSection>
        </QCard>

        <QCard class="dashboard-panel-card glass-panel" data-tour="scoreboard-bracket">
          <QCardSection class="dashboard-panel-content">
            <BracketPanel />
          </QCardSection>
        </QCard>

        <QCard class="dashboard-panel-card glass-panel" data-tour="scoreboard-quick-matches">
          <QCardSection class="dashboard-panel-content">
            <QuickMatchesPanel />
          </QCardSection>
        </QCard>
      </div>
    </div>
  </QPage>
</template>

<style scoped lang="scss">
.dashboard-grid {
  --dashboard-columns: minmax(0, 1.12fr) minmax(290px, 0.88fr) minmax(0, 1.12fr);
  --dashboard-gap: clamp(14px, 1.8vw, 22px);

  display: flex;
  flex-direction: column;
  gap: clamp(14px, 1.8vw, 20px);
}

.dashboard-banner-row {
  width: 100%;
  position: relative;
  z-index: 1;
  overflow: visible;
}

.dashboard-controls-row {
  display: grid;
  grid-template-columns: var(--dashboard-columns);
  gap: var(--dashboard-gap);

  .dashboard-panel-card {
    height: 100%;
  }
}

.dashboard-bottom-row {
  display: grid;
  grid-template-columns: var(--dashboard-columns);
  gap: var(--dashboard-gap);
  align-items: start;

  .dashboard-panel-card {
    height: auto;
  }
}

.dashboard-panel-card {
  position: relative;
  display: flex;
  flex-direction: column;
  transition: box-shadow 0.45s cubic-bezier(0.4, 0, 0.2, 1);

  &::before {
    content: '';
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: 2px;
    opacity: 0;
    pointer-events: none;
    transition: opacity 0.25s ease;
  }

  &--left {
    background:
      radial-gradient(
        ellipse 85% 42% at 0% 0%,
        color-mix(in srgb, var(--banner-accent-left, #e66b3c) 11%, transparent) 0%,
        transparent 72%
      ),
      var(--glass-bg);
  }

  &--left::before {
    background: linear-gradient(90deg, var(--banner-accent-left, #e66b3c) 0%, transparent 85%);
    opacity: 0.85;
  }

  &--right {
    background:
      radial-gradient(
        ellipse 85% 42% at 100% 0%,
        color-mix(in srgb, var(--banner-accent-right, #38bdf8) 11%, transparent) 0%,
        transparent 72%
      ),
      var(--glass-bg);
  }

  &--right::before {
    background: linear-gradient(270deg, var(--banner-accent-right, #38bdf8) 0%, transparent 85%);
    opacity: 0.85;
  }

  &--center::before {
    background: linear-gradient(
      90deg,
      var(--banner-accent-left, #e66b3c) 0%,
      rgba(255, 255, 255, 0.16) 50%,
      var(--banner-accent-right, #38bdf8) 100%
    );
    opacity: 0.55;
  }
}

.dashboard-panel-content {
  padding: 20px;
  display: flex;
  flex-direction: column;
  flex: 1;
}

@media (max-width: 1200px) {
  .dashboard-controls-row {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .dashboard-panel-card--center {
    grid-column: 1 / -1;
    order: 3;
    height: auto;
  }

  .dashboard-panel-card--left {
    order: 1;
  }

  .dashboard-panel-card--right {
    order: 2;
  }

  .dashboard-bottom-row {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .dashboard-bottom-row > :last-child {
    grid-column: 1 / -1;
  }
}

@media (max-width: 860px) {
  .dashboard-controls-row {
    grid-template-columns: 1fr;
  }

  .dashboard-panel-card--center,
  .dashboard-panel-card--left,
  .dashboard-panel-card--right {
    grid-column: auto;
    order: initial;
  }

  .dashboard-bottom-row {
    grid-template-columns: 1fr;
  }

  .dashboard-bottom-row > :last-child {
    grid-column: auto;
  }
}
</style>
