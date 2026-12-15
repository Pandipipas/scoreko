import { computed, ref } from 'vue';
import type { AboutTab } from '@/shared/about';
import { LS_KEYS } from '@/shared/constants';
import type { SettingsTab } from '@/shared/settings';
import {
  readBooleanStorage,
  readJsonStorage,
  writeBooleanStorage,
  writeJsonStorage,
} from '@/shared/storage';
import {
  TOUR_DEFINITIONS,
  getTourIdForRoute,
  isTourId,
  type TourId,
} from '../util/onboarding-tour';

const loadCompletedTours = (): TourId[] => {
  const stored = readJsonStorage<unknown>(LS_KEYS.COMPLETED_TOURS);
  if (Array.isArray(stored)) {
    return Array.from(new Set(stored.filter(isTourId)));
  }
  if (readBooleanStorage(LS_KEYS.ONBOARDING_DISMISSED, false)) {
    return ['dashboard'];
  }
  return [];
};

const completedTours = ref<TourId[]>(loadCompletedTours());
const activeTourId = ref<TourId | null>(null);
const tourStepIndex = ref(0);
const quickGuideOpen = ref(false);
const commandPaletteOpen = ref(false);
const settingsOpen = ref(false);
const settingsTab = ref<SettingsTab>('general');
const aboutOpen = ref(false);
const aboutTab = ref<AboutTab>('general');

const persistCompletedTours = (tours: TourId[]) => {
  completedTours.value = tours;
  writeJsonStorage(LS_KEYS.COMPLETED_TOURS, tours);
  writeBooleanStorage(LS_KEYS.ONBOARDING_DISMISSED, tours.includes('dashboard'));
};

export const useDashboardUi = () => {
  const isTourOpen = computed(() => activeTourId.value !== null);

  const activeTourStepId = computed<string | null>(() => {
    const id = activeTourId.value;
    if (!id) return null;
    return TOUR_DEFINITIONS[id][tourStepIndex.value]?.id ?? null;
  });

  const hasCompletedTour = (id: TourId): boolean => completedTours.value.includes(id);

  const hasBlockingModalOpen = (): boolean =>
    quickGuideOpen.value || commandPaletteOpen.value || settingsOpen.value || aboutOpen.value;

  const startTour = (id: TourId) => {
    tourStepIndex.value = 0;
    activeTourId.value = id;
  };

  const startTourForRoute = (path: string, navigateHome: () => Promise<unknown>) => {
    const routeTour = getTourIdForRoute(path);
    if (routeTour !== null) {
      setTimeout(() => startTour(routeTour), 180);
      return;
    }
    void navigateHome().then(() => {
      setTimeout(() => startTour('dashboard'), 260);
    });
  };

  const maybeAutoStartTour = (id: TourId) => {
    if (hasCompletedTour(id) || activeTourId.value !== null || hasBlockingModalOpen()) {
      return;
    }
    startTour(id);
  };

  const closeTour = (markCompleted = true) => {
    const currentId = activeTourId.value;
    activeTourId.value = null;
    tourStepIndex.value = 0;
    if (markCompleted && currentId && !completedTours.value.includes(currentId)) {
      persistCompletedTours([...completedTours.value, currentId]);
    }
  };

  const resetAllTours = () => {
    activeTourId.value = null;
    tourStepIndex.value = 0;
    persistCompletedTours([]);
  };

  const openQuickGuide = () => {
    quickGuideOpen.value = true;
  };

  const openCommandPalette = () => {
    commandPaletteOpen.value = true;
  };

  const openSettings = (tab: SettingsTab = 'general') => {
    settingsTab.value = tab;
    settingsOpen.value = true;
  };

  const closeSettings = () => {
    settingsOpen.value = false;
  };

  const openAbout = (tab: AboutTab = 'general') => {
    aboutTab.value = tab;
    aboutOpen.value = true;
  };

  const closeAbout = () => {
    aboutOpen.value = false;
  };

  return {
    completedTours,
    activeTourId,
    activeTourStepId,
    tourStepIndex,
    isTourOpen,
    quickGuideOpen,
    commandPaletteOpen,
    settingsOpen,
    settingsTab,
    aboutOpen,
    aboutTab,
    hasCompletedTour,
    startTour,
    startTourForRoute,
    maybeAutoStartTour,
    closeTour,
    resetAllTours,
    openQuickGuide,
    openCommandPalette,
    openSettings,
    closeSettings,
    openAbout,
    closeAbout,
  };
};
