<script setup lang="ts">
import { useHead } from '@unhead/vue';
import { computed, defineAsyncComponent, onMounted, onUnmounted, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { APP_BRAND } from '@/shared/brand';
import { LS_KEYS } from '@/shared/constants';
import { readBooleanStorage, writeBooleanStorage } from '@/shared/storage';
import AppSidebar from './components/common/AppSidebar.vue';
import ErrorBoundary from './components/common/ErrorBoundary.vue';
import { useDashboardUi } from './composables/useDashboardUi';
import { locale, t } from './i18n';
import { clearNavigationError, navigationError } from './router';
import { useBracketStore } from './stores/bracket';
import { useShortcutSettingsStore } from './stores/shortcut-settings';

const AboutDialog = defineAsyncComponent(() => import('./components/about/AboutDialog.vue'));
const CommandPaletteDialog = defineAsyncComponent(
  () => import('./components/common/CommandPaletteDialog.vue'),
);
const OnboardingTour = defineAsyncComponent(() => import('./components/common/OnboardingTour.vue'));
const QuickGuideDialog = defineAsyncComponent(
  () => import('./components/common/QuickGuideDialog.vue'),
);
const SettingsDialog = defineAsyncComponent(
  () => import('./components/settings/SettingsDialog.vue'),
);

useHead(() => ({
  htmlAttrs: {
    lang: locale.value,
  },
  titleTemplate: (title?: string) =>
    title ? `${title} | ${APP_BRAND.name}` : `${APP_BRAND.name} Control Panel`,
  meta: [
    { name: 'description', content: t('appMetaDescription') },
    { property: 'og:title', content: `${APP_BRAND.name} Control Panel` },
    { property: 'og:description', content: t('appMetaDescription') },
  ],
}));

const MOBILE_BREAKPOINT = 700;
const COMPACT_BREAKPOINT = 1024;

const windowWidth = ref(typeof window !== 'undefined' ? window.innerWidth : 1280);
const userCollapsed = ref(readBooleanStorage(LS_KEYS.SIDEBAR_COLLAPSED, false));
const manualCompactOverride = ref<boolean | null>(null);

const isMobile = computed(() => windowWidth.value < MOBILE_BREAKPOINT);
const isCompactViewport = computed(
  () => windowWidth.value >= MOBILE_BREAKPOINT && windowWidth.value < COMPACT_BREAKPOINT,
);

const isCollapsed = computed(() => {
  if (isCompactViewport.value) {
    return manualCompactOverride.value ?? true;
  }
  return userCollapsed.value;
});

const drawerOpen = ref(!isMobile.value);

watch(isMobile, (mobile) => {
  drawerOpen.value = !mobile;
});

watch(isCompactViewport, (compact) => {
  if (!compact) {
    manualCompactOverride.value = null;
  }
});

const toggleSidebar = () => {
  if (isMobile.value) {
    drawerOpen.value = !drawerOpen.value;
    return;
  }

  if (isCompactViewport.value) {
    manualCompactOverride.value = !isCollapsed.value;
    return;
  }

  userCollapsed.value = !userCollapsed.value;
  writeBooleanStorage(LS_KEYS.SIDEBAR_COLLAPSED, userCollapsed.value);
};

const onWindowResize = () => {
  windowWidth.value = window.innerWidth;
};

const ux = useDashboardUi();
const route = useRoute();
const router = useRouter();
const bracketStore = useBracketStore();
const shortcutSettingsStore = useShortcutSettingsStore();

const onboardingTourMounted = ref(false);
const quickGuideMounted = ref(false);
const commandPaletteMounted = ref(false);
const settingsMounted = ref(false);
const aboutMounted = ref(false);

watch(
  ux.isTourOpen,
  (open) => {
    if (open) onboardingTourMounted.value = true;
  },
  { immediate: true },
);

watch(
  ux.quickGuideOpen,
  (open) => {
    if (open) quickGuideMounted.value = true;
  },
  { immediate: true },
);
watch(
  ux.commandPaletteOpen,
  (open) => {
    if (open) commandPaletteMounted.value = true;
  },
  { immediate: true },
);
watch(
  ux.settingsOpen,
  (open) => {
    if (open) settingsMounted.value = true;
  },
  { immediate: true },
);
watch(
  ux.aboutOpen,
  (open) => {
    if (open) aboutMounted.value = true;
  },
  { immediate: true },
);

watch(
  () => route.fullPath,
  () => {
    if (isMobile.value) {
      drawerOpen.value = false;
    }
  },
);

const isEditableTarget = (target: EventTarget | null): boolean => {
  if (!(target instanceof HTMLElement)) return false;
  return (
    target.isContentEditable ||
    ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName) ||
    Boolean(target.closest('[contenteditable="true"]'))
  );
};

const triggerOpenReport = () => {
  if (!bracketStore.activeMatch) return;
  if (route.path !== '/') {
    void router.push('/').then(() => bracketStore.requestOpenActiveMatchReport());
  } else {
    bracketStore.requestOpenActiveMatchReport();
  }
};

const onShortcutAction = (event: Event) => {
  const detail = (event as CustomEvent<{ action?: string }>).detail;
  if (detail?.action === 'openReport') {
    triggerOpenReport();
  }
};

const onShortcutPress = (event: KeyboardEvent) => {
  if (document.body.dataset.shortcutRecording === 'true') return;
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
    event.preventDefault();
    ux.commandPaletteOpen.value = !ux.commandPaletteOpen.value;
    return;
  }
  if ((event.ctrlKey || event.metaKey) && event.key === ',') {
    event.preventDefault();
    ux.settingsOpen.value = !ux.settingsOpen.value;
    return;
  }
  if (isEditableTarget(event.target)) return;
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'b') {
    event.preventDefault();
    toggleSidebar();
    return;
  }
  if (event.key === '?' || (event.shiftKey && event.key === '/')) {
    if (ux.isTourOpen.value) return;
    event.preventDefault();
    ux.quickGuideOpen.value = !ux.quickGuideOpen.value;
  }
};

onMounted(() => {
  window.addEventListener('resize', onWindowResize);
  window.addEventListener('keydown', onShortcutPress);
  window.addEventListener('app:shortcut-action', onShortcutAction);
  void shortcutSettingsStore.syncShortcutsToBackend();
});

onUnmounted(() => {
  window.removeEventListener('resize', onWindowResize);
  window.removeEventListener('keydown', onShortcutPress);
  window.removeEventListener('app:shortcut-action', onShortcutAction);
});
</script>

<template>
  <QLayout view="lHh LpR fFf">
    <AppSidebar
      v-model="drawerOpen"
      :is-collapsed="isCollapsed"
      :is-mobile="isMobile"
      @toggle-collapse="toggleSidebar"
    />

    <QBtn
      v-if="isMobile && !drawerOpen"
      round
      dense
      icon="menu"
      color="primary"
      :aria-label="t('sidebarOpenMenu')"
      class="mobile-sidebar-fab glass-panel"
      @click="drawerOpen = true"
    >
      <QTooltip class="glass-tooltip"> {{ t('sidebarOpenMenu') }} (Ctrl+B) </QTooltip>
    </QBtn>

    <QPageContainer>
      <ErrorBoundary :external-error="navigationError" @reset="clearNavigationError">
        <RouterView />
      </ErrorBoundary>
    </QPageContainer>

    <OnboardingTour
      v-if="onboardingTourMounted"
      :is-mobile="isMobile"
      :drawer-open="drawerOpen"
      @set-drawer="drawerOpen = $event"
    />
    <QuickGuideDialog v-if="quickGuideMounted" />
    <CommandPaletteDialog v-if="commandPaletteMounted" />
    <SettingsDialog v-if="settingsMounted" />
    <AboutDialog v-if="aboutMounted" />
  </QLayout>
</template>

<style lang="scss">
@use './styles/theme.scss';
@use './styles/glass-panel.scss';
</style>

<style scoped>
:deep(aside.q-drawer) {
  background: transparent !important;
  transition: width 0.25s cubic-bezier(0.4, 0, 0.2, 1) !important;
  overflow-x: hidden;
}

:deep(.q-page-container) {
  transition: padding-left 0.25s cubic-bezier(0.4, 0, 0.2, 1) !important;
}

.mobile-sidebar-fab {
  position: fixed;
  top: 12px;
  left: 12px;
  z-index: 1900;
}

:global(body.q-body--prevent-scroll) {
  position: relative !important;
  top: 0 !important;
  left: 0 !important;
}
</style>
