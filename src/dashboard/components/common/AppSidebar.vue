<script setup lang="ts">
import { computed } from 'vue';
import { RouterLink, useRoute } from 'vue-router';
import { wsConnectionStatus } from '@/bridge/client';
import { APP_BRAND } from '@/shared/brand';
import { useDashboardUi } from '../../composables/useDashboardUi';
import { t } from '../../i18n';
import { useBracketStore } from '../../stores/bracket';
import { usePacksStore } from '../../stores/packs';
import KeycapHint from './KeycapHint.vue';

defineOptions({ name: 'AppSidebar' });

interface Props {
  modelValue: boolean;
  isCollapsed: boolean;
  isMobile: boolean;
}

const props = defineProps<Props>();

const emit = defineEmits<{
  'update:modelValue': [value: boolean];
  'toggle-collapse': [];
}>();

const route = useRoute();
const ux = useDashboardUi();
const packRegistry = usePacksStore();
const bracketStore = useBracketStore();

const appVersion = import.meta.env.PACKAGE_VERSION as string | undefined;
const logoUrl = new URL('../../assets/logo.webp', import.meta.url).href;

const effectiveCollapsed = computed(() => !props.isMobile && props.isCollapsed);
const drawerWidth = computed(() => (effectiveCollapsed.value ? 60 : 220));
const updateCount = computed(() => packRegistry.updateCount);

const liveItems = computed(() => [
  { label: t('menuDashboard'), to: '/', icon: 'dashboard' },
  { label: t('menuTournament'), to: '/tournament', icon: 'account_tree' },
]);

const productionItems = computed(() => [
  { label: t('menuGraphics'), to: '/graphics', icon: 'collections' },
  { label: t('menuPacks'), to: '/packs', icon: 'sports_esports' },
  { label: t('menuPlayers'), to: '/players', icon: 'groups' },
]);

const navSections = computed(() => [
  { key: 'live', title: t('navSectionLive'), items: liveItems.value },
  { key: 'production', title: t('navSectionProduction'), items: productionItems.value },
]);

const pinnedTournamentLabel = computed(() => bracketStore.pinnedTournamentName);
const showSidebarTournamentChip = computed(
  () => Boolean(pinnedTournamentLabel.value) && route.path !== '/tournament',
);

const showWsStatusWarning = computed(
  () => wsConnectionStatus.value === 'reconnecting' || wsConnectionStatus.value === 'disconnected',
);

const wsStatusLabel = computed(() =>
  wsConnectionStatus.value === 'reconnecting'
    ? t('sidebarWsReconnecting')
    : t('sidebarWsDisconnected'),
);

const collapseButtonTooltip = computed(() =>
  effectiveCollapsed.value ? `${t('sidebarExpand')} (Ctrl+B)` : `${t('sidebarCollapse')} (Ctrl+B)`,
);

const isRouteActive = (targetPath: string): boolean => {
  if (targetPath === '/') return route.path === '/';
  return route.path === targetPath || route.path.startsWith(`${targetPath}/`);
};

const closeMobileDrawer = () => {
  if (props.isMobile) {
    emit('update:modelValue', false);
  }
};

const openCommandPalette = () => {
  closeMobileDrawer();
  ux.openCommandPalette();
};

const openQuickGuide = () => {
  closeMobileDrawer();
  ux.openQuickGuide();
};

const openSettings = () => {
  closeMobileDrawer();
  ux.openSettings();
};

const openAbout = () => {
  closeMobileDrawer();
  ux.openAbout();
};
</script>

<template>
  <QDrawer
    :model-value="modelValue"
    side="left"
    :width="drawerWidth"
    :breakpoint="700"
    :overlay="isMobile"
    :behavior="isMobile ? 'mobile' : 'desktop'"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <div class="column fit sidebar-inner glass-panel card-accent-top">
      <div class="sidebar-header" :class="{ 'is-collapsed': effectiveCollapsed }">
        <RouterLink
          to="/"
          class="sidebar-brand"
          :aria-label="t('menuDashboard')"
          @click="closeMobileDrawer"
        >
          <img :src="logoUrl" :alt="APP_BRAND.name" class="sidebar-logo" />

          <div v-if="!effectiveCollapsed" class="sidebar-title">
            <span class="title-text">{{ APP_BRAND.name }}</span>
            <span v-if="appVersion" class="title-version">v{{ appVersion }}</span>
          </div>
          <QTooltip
            v-if="effectiveCollapsed"
            anchor="center right"
            self="center left"
            :offset="[10, 0]"
            class="glass-tooltip"
          >
            {{ APP_BRAND.name }}{{ appVersion ? ` v${appVersion}` : '' }}
          </QTooltip>
        </RouterLink>

        <QBtn
          v-if="!isMobile"
          flat
          round
          dense
          size="sm"
          :icon="effectiveCollapsed ? 'chevron_right' : 'chevron_left'"
          :aria-label="effectiveCollapsed ? t('sidebarExpand') : t('sidebarCollapse')"
          class="collapse-btn"
          @click="emit('toggle-collapse')"
        >
          <QTooltip
            anchor="center right"
            self="center left"
            :offset="[10, 0]"
            class="glass-tooltip"
          >
            {{ collapseButtonTooltip }}
          </QTooltip>
        </QBtn>

        <QBtn
          v-else
          flat
          round
          dense
          size="sm"
          icon="close"
          :aria-label="t('sidebarCollapse')"
          class="collapse-btn"
          @click="emit('update:modelValue', false)"
        />
      </div>

      <div class="sidebar-scroll-area">
        <template v-for="(section, sectionIndex) in navSections" :key="section.key">
          <div v-if="!effectiveCollapsed" class="sidebar-section-title">
            {{ section.title }}
          </div>
          <div v-else-if="sectionIndex > 0" class="sidebar-collapsed-divider" />

          <QList class="sidebar-list">
            <QItem
              v-for="item in section.items"
              :key="item.to"
              clickable
              :to="item.to"
              class="sidebar-item"
              :class="{
                'sidebar-item-active': isRouteActive(item.to),
                'nav-item-collapsed': effectiveCollapsed,
              }"
              @click="closeMobileDrawer"
            >
              <QItemSection avatar class="sidebar-item-icon">
                <QIcon :name="item.icon" size="20px" />
              </QItemSection>
              <QItemSection v-if="!effectiveCollapsed" class="sidebar-label">
                <QItemLabel class="row no-wrap items-center justify-between">
                  <span class="sidebar-item-label">{{ item.label }}</span>
                  <span
                    v-if="item.to === '/packs' && updateCount > 0"
                    class="app-chip app-chip--primary app-chip--mono sidebar-update-chip"
                  >
                    {{ updateCount }}
                  </span>
                </QItemLabel>
              </QItemSection>
              <span
                v-if="effectiveCollapsed && item.to === '/packs' && updateCount > 0"
                class="sidebar-collapsed-count"
              >
                {{ updateCount }}
              </span>
              <QTooltip
                v-if="effectiveCollapsed"
                anchor="center right"
                self="center left"
                :offset="[10, 0]"
                class="glass-tooltip"
              >
                {{ item.label }}
                <template v-if="item.to === '/packs' && updateCount > 0">
                  ({{ t('packsStatusUpdateAvailable') }}: {{ updateCount }})
                </template>
              </QTooltip>
            </QItem>
          </QList>
        </template>
      </div>

      <div class="sidebar-footer">
        <div
          v-if="showWsStatusWarning"
          role="status"
          class="sidebar-ws-status"
          :class="{ 'sidebar-ws-status--collapsed': effectiveCollapsed }"
        >
          <QIcon name="sync_problem" size="16px" color="warning" />
          <span v-if="!effectiveCollapsed" class="sidebar-ws-status__text">
            {{ wsStatusLabel }}
          </span>
          <QTooltip
            v-if="effectiveCollapsed"
            anchor="center right"
            self="center left"
            :offset="[10, 0]"
            class="glass-tooltip"
          >
            {{ wsStatusLabel }}
          </QTooltip>
        </div>

        <div class="sidebar-footer-divider" />

        <QList class="sidebar-list sidebar-footer-list">
          <QItem
            clickable
            class="sidebar-item"
            :class="{ 'nav-item-collapsed': effectiveCollapsed }"
            @click="openCommandPalette"
          >
            <QItemSection avatar class="sidebar-item-icon">
              <QIcon name="search" size="20px" />
            </QItemSection>
            <QItemSection v-if="!effectiveCollapsed" class="sidebar-label">
              <QItemLabel class="row no-wrap items-center justify-between">
                <span class="sidebar-item-label">{{ t('navCommandPalette') }}</span>
                <KeycapHint keys="Ctrl+K" />
              </QItemLabel>
            </QItemSection>
            <QTooltip
              v-if="effectiveCollapsed"
              anchor="center right"
              self="center left"
              :offset="[10, 0]"
              class="glass-tooltip"
            >
              {{ t('navCommandPalette') }} (Ctrl+K)
            </QTooltip>
          </QItem>

          <QItem
            clickable
            class="sidebar-item"
            :class="{ 'nav-item-collapsed': effectiveCollapsed }"
            @click="openQuickGuide"
          >
            <QItemSection avatar class="sidebar-item-icon">
              <QIcon name="help_outline" size="20px" />
            </QItemSection>
            <QItemSection v-if="!effectiveCollapsed" class="sidebar-label">
              <QItemLabel class="row no-wrap items-center justify-between">
                <span class="sidebar-item-label">{{ t('navQuickGuide') }}</span>
                <KeycapHint keys="?" />
              </QItemLabel>
            </QItemSection>
            <QTooltip
              v-if="effectiveCollapsed"
              anchor="center right"
              self="center left"
              :offset="[10, 0]"
              class="glass-tooltip"
            >
              {{ t('navQuickGuide') }} (?)
            </QTooltip>
          </QItem>

          <QItem
            clickable
            class="sidebar-item"
            :class="{
              'sidebar-item-active': ux.settingsOpen.value,
              'nav-item-collapsed': effectiveCollapsed,
            }"
            @click="openSettings"
          >
            <QItemSection avatar class="sidebar-item-icon">
              <QIcon name="settings" size="20px" />
            </QItemSection>
            <QItemSection v-if="!effectiveCollapsed" class="sidebar-label">
              <QItemLabel class="row no-wrap items-center justify-between">
                <span class="sidebar-item-label">{{ t('menuSettings') }}</span>
                <KeycapHint keys="Ctrl+," />
              </QItemLabel>
            </QItemSection>
            <QTooltip
              v-if="effectiveCollapsed"
              anchor="center right"
              self="center left"
              :offset="[10, 0]"
              class="glass-tooltip"
            >
              {{ t('menuSettings') }} (Ctrl+,)
            </QTooltip>
          </QItem>

          <QItem
            clickable
            class="sidebar-item"
            :class="{
              'sidebar-item-active': ux.aboutOpen.value,
              'nav-item-collapsed': effectiveCollapsed,
            }"
            @click="openAbout"
          >
            <QItemSection avatar class="sidebar-item-icon">
              <QIcon name="info" size="20px" />
            </QItemSection>
            <QItemSection v-if="!effectiveCollapsed" class="sidebar-label">
              <QItemLabel class="row no-wrap items-center justify-between">
                <span class="sidebar-item-label">{{ t('menuAbout') }}</span>
              </QItemLabel>
            </QItemSection>
            <QTooltip
              v-if="effectiveCollapsed"
              anchor="center right"
              self="center left"
              :offset="[10, 0]"
              class="glass-tooltip"
            >
              {{ t('menuAbout') }}
            </QTooltip>
          </QItem>
        </QList>

        <div
          v-if="showSidebarTournamentChip"
          class="sidebar-context-footer"
          :class="{ 'is-collapsed': effectiveCollapsed }"
        >
          <RouterLink
            to="/tournament"
            class="sidebar-context-chip"
            :class="{ 'sidebar-context-chip--compact': effectiveCollapsed }"
            :aria-label="`${t('sidebarPinnedTournamentTooltip')}: ${pinnedTournamentLabel}`"
            @click="closeMobileDrawer"
          >
            <QIcon name="emoji_events" size="14px" color="primary" />
            <span v-if="!effectiveCollapsed" class="ellipsis">{{ pinnedTournamentLabel }}</span>
            <QTooltip
              v-if="effectiveCollapsed"
              anchor="center right"
              self="center left"
              :offset="[10, 0]"
              class="glass-tooltip"
            >
              {{ t('sidebarPinnedTournamentTooltip') }}: {{ pinnedTournamentLabel }}
            </QTooltip>
          </RouterLink>
        </div>
      </div>
    </div>
  </QDrawer>
</template>

<style scoped lang="scss">
.sidebar-inner.glass-panel {
  border-radius: 0 !important;
  border-width: 0 1px 0 0 !important;
  border-style: solid !important;
  border-color: var(--border-subtle) !important;
  box-shadow: none !important;
}

.sidebar-inner {
  padding: 6px 0 0 0;
}

.sidebar-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 12px 14px;
  margin-bottom: 4px;
  border-bottom: 1px solid var(--border-subtle);
  flex-shrink: 0;
  transition: padding 0.25s ease;
}

.sidebar-header.is-collapsed {
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 12px 8px;
}

.sidebar-brand {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
  text-decoration: none;
  color: inherit;
  border-radius: 8px;
  transition: opacity 0.2s ease;

  &:hover {
    opacity: 0.9;
  }
}

.sidebar-logo {
  width: 32px;
  height: 32px;
  object-fit: contain;
  flex-shrink: 0;
  border-radius: 6px;
}

.sidebar-title {
  display: flex;
  flex-direction: column;
  overflow: hidden;
  min-width: 0;
}

.title-text {
  font-size: 1.05rem;
  font-weight: 600;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  letter-spacing: -0.01em;
}

.title-version {
  font-family: var(--font-mono);
  font-size: 0.65rem;
  letter-spacing: 0.05em;
  color: var(--text-muted);
  margin-top: 2px;
}

.collapse-btn {
  flex-shrink: 0;
  color: var(--text-muted);
  opacity: 0.7;
  transition:
    opacity 0.2s ease,
    background 0.2s ease;

  &:hover {
    opacity: 1;
    background: var(--bg-subtle);
  }
}

.sidebar-scroll-area {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow-y: auto;
  overflow-x: hidden;
  padding-bottom: 6px;
}

.sidebar-scroll-area::-webkit-scrollbar {
  width: 4px;
}

.sidebar-scroll-area::-webkit-scrollbar-thumb {
  background: var(--border-subtle);
  border-radius: 4px;
}

.sidebar-section-title {
  font-size: 0.68rem;
  text-transform: uppercase;
  color: var(--text-muted);
  padding: 10px 20px 2px 20px;
  font-weight: 600;
  letter-spacing: 0.06em;
  opacity: 0.72;
}

.sidebar-collapsed-divider {
  height: 1px;
  margin: 6px 14px;
  background: var(--border-subtle);
}

.sidebar-footer {
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
}

.sidebar-footer-divider {
  height: 1px;
  background: var(--border-subtle);
  margin-bottom: 4px;
}

.sidebar-footer-list {
  padding-bottom: 4px;
}

.sidebar-context-footer {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 8px 12px;
  border-top: 1px solid var(--border-subtle);

  &.is-collapsed {
    align-items: center;
    padding: 8px 6px;
  }
}

.sidebar-context-chip {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 10px;
  border-radius: 8px;
  font-size: 0.72rem;
  font-weight: 500;
  text-decoration: none;
  color: var(--text-base);
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  min-width: 0;
  transition:
    border-color 0.14s ease,
    background-color 0.14s ease;

  &:hover {
    border-color: var(--border-medium);
    background: rgba(255, 255, 255, 0.05);
  }

  &--compact {
    width: 38px;
    height: 30px;
    padding: 0;
    justify-content: center;
    gap: 4px;
  }
}

.sidebar-list {
  padding: 0;
}

.sidebar-item {
  position: relative;
  margin: 3px 10px;
  border-radius: 8px;
  border: 1px solid transparent;
  min-height: 38px;
  padding: 0 12px;
  color: var(--text-muted);
  transition:
    background-color 0.14s ease,
    border-color 0.14s ease,
    color 0.14s ease;
  overflow: hidden;
  white-space: nowrap;
}

.sidebar-item:before {
  display: none;
}

.sidebar-item:hover {
  background: rgba(255, 255, 255, 0.045);
  color: var(--text-base);
}

.sidebar-item-active,
.sidebar-item-active:hover {
  background: var(--bg-primary-transparent);
  border-color: rgba(230, 107, 60, 0.4);
  color: var(--q-primary);
  font-weight: 600;
}

.sidebar-item-active:not(.nav-item-collapsed)::after {
  content: '';
  position: absolute;
  left: 0;
  top: 8px;
  bottom: 8px;
  width: 3px;
  border-radius: 0 3px 3px 0;
  background: var(--q-primary);
}

.sidebar-item-icon {
  min-width: unset;
  padding-right: 12px;
  opacity: 0.82;
  transition: opacity 0.2s ease;
}

.sidebar-item-active .sidebar-item-icon {
  opacity: 1;
}

.sidebar-item-label {
  font-size: 0.88rem;
}

.sidebar-label {
  min-width: 0;
  overflow: hidden;
}

.nav-item-collapsed {
  margin: 3px 8px;
  width: 44px;
  height: 42px;
  padding: 0;
  display: flex;
  align-items: center;
  justify-content: center !important;
  border-radius: 10px;
}

.nav-item-collapsed .sidebar-item-icon {
  padding-right: 0 !important;
  margin: 0 !important;
}

.sidebar-update-chip {
  font-size: 0.66rem;
  padding: 1px 6px;
  margin-left: 6px;
}

.sidebar-collapsed-count {
  position: absolute;
  top: 4px;
  right: 4px;
  min-width: 15px;
  height: 15px;
  padding: 0 3px;
  border-radius: 999px;
  background: var(--q-primary);
  color: #fff;
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
  font-size: 0.6rem;
  font-weight: 700;
  line-height: 15px;
  text-align: center;
}

.sidebar-ws-status {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0 10px 8px;
  padding: 6px 10px;
  border-radius: 8px;
  background: rgba(255, 193, 7, 0.12);
  border: 1px solid rgba(255, 193, 7, 0.28);
  color: #ffd54f;
  font-size: 11px;
  font-weight: 600;
}

.sidebar-ws-status--collapsed {
  justify-content: center;
  margin: 0 8px 8px;
  padding: 6px 0;
}

.sidebar-ws-status__text {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
</style>
