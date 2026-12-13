import { ref, watch } from 'vue';
import en from './locales/en';
import es from './locales/es';
import { graphicsSettingsReplicant } from '@/bridge/replicants';
import { LS_KEYS } from '@/shared/constants';
import { readStorage, writeStorage } from '@/shared/storage';

export type Locale = 'en' | 'es';

type Translations = typeof en;

const STORAGE_KEY = LS_KEYS.LANGUAGE;

const messages: Record<Locale, Translations> = {
  en,
  es,
};

const normalizeLocale = (value?: unknown): Locale => {
  if (value === 'es') return 'es';
  return 'en';
};

const getStoredLocale = (): Locale => {
  return normalizeLocale(readStorage(STORAGE_KEY));
};

export const locale = ref<Locale>(getStoredLocale());

watch(
  () => graphicsSettingsReplicant?.data?.locale,
  (newLocale) => {
    if (newLocale && newLocale !== locale.value) {
      locale.value = normalizeLocale(newLocale);
    }
  },
);

export const setLocale = (value: Locale) => {
  locale.value = normalizeLocale(value);
  writeStorage(STORAGE_KEY, locale.value);
  if (graphicsSettingsReplicant && graphicsSettingsReplicant.data) {
    graphicsSettingsReplicant.data.locale = locale.value;
  }
};

export const t = (key: keyof Translations, params?: Record<string, string | number>): string => {
  const currentLocale = locale.value;
  const bundle = messages[currentLocale] || messages.en;
  let text = bundle[key] || messages.en[key] || key;
  if (params) {
    for (const [paramKey, paramValue] of Object.entries(params)) {
      text = text.replace(new RegExp(`\\{${paramKey}\\}`, 'g'), String(paramValue));
    }
  }
  return text;
};
