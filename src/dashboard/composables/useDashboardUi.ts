import { ref } from 'vue';
import type { AboutTab } from '@/shared/about-utils';
import { LS_KEYS } from '@/shared/constants';
import type { SettingsTab } from '@/shared/settings-utils';
import { readBooleanStorage, writeBooleanStorage } from '@/shared/storage';

const onboardingDismissed = ref(readBooleanStorage(LS_KEYS.ONBOARDING_DISMISSED, false));
const obsConfigured = ref(readBooleanStorage(LS_KEYS.OBS_OVERLAY_CONFIGURED, false));
const quickGuideOpen = ref(false);
const commandPaletteOpen = ref(false);
const settingsOpen = ref(false);
const settingsTab = ref<SettingsTab>('general');
const aboutOpen = ref(false);
const aboutTab = ref<AboutTab>('general');

export const useDashboardUi = () => {
  const dismissOnboarding = () => {
    onboardingDismissed.value = true;
    writeBooleanStorage(LS_KEYS.ONBOARDING_DISMISSED, true);
  };

  const restoreOnboarding = () => {
    onboardingDismissed.value = false;
    writeBooleanStorage(LS_KEYS.ONBOARDING_DISMISSED, false);
  };

  const setObsConfigured = (value: boolean) => {
    obsConfigured.value = value;
    writeBooleanStorage(LS_KEYS.OBS_OVERLAY_CONFIGURED, value);
  };

  const markObsConfigured = () => {
    if (!obsConfigured.value) {
      setObsConfigured(true);
    }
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
    onboardingDismissed,
    obsConfigured,
    quickGuideOpen,
    commandPaletteOpen,
    settingsOpen,
    settingsTab,
    aboutOpen,
    aboutTab,
    dismissOnboarding,
    restoreOnboarding,
    markObsConfigured,
    openQuickGuide,
    openCommandPalette,
    openSettings,
    closeSettings,
    openAbout,
    closeAbout,
  };
};
