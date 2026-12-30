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

const detectSystemLocale = (): Locale =>
  typeof navigator !== 'undefined' && navigator.language?.toLowerCase().startsWith('es')
    ? 'es'
    : 'en';

const isExplicitLocale = (value?: unknown): value is Locale => value === 'en' || value === 'es';

const normalizeLocale = (value?: unknown): Locale => {
  if (value === 'es') return 'es';
  return 'en';
};

const getStoredLocale = (): Locale => {
  const stored = readStorage(STORAGE_KEY);
  return isExplicitLocale(stored) ? stored : detectSystemLocale();
};

export const locale = ref<Locale>(getStoredLocale());
let pendingLocale: Locale | null = null;

watch(
  () => [graphicsSettingsReplicant?.data, graphicsSettingsReplicant?.data?.locale] as const,
  ([data, newLocale]) => {
    if (data && pendingLocale !== null) {
      const target = pendingLocale;
      pendingLocale = null;
      if (data.locale !== target) {
        data.locale = target;
        graphicsSettingsReplicant.save?.(true);
      }
      if (locale.value !== target) {
        locale.value = target;
      }
      return;
    }

    if (isExplicitLocale(newLocale)) {
      if (newLocale !== locale.value) {
        locale.value = newLocale;
      }
      writeStorage(STORAGE_KEY, newLocale);
    } else if (newLocale === 'auto' && !isExplicitLocale(readStorage(STORAGE_KEY))) {
      const detected = detectSystemLocale();
      if (detected !== locale.value) {
        locale.value = detected;
      }
    }
  },
);

export const setLocale = (value: Locale) => {
  const normalized = normalizeLocale(value);
  locale.value = normalized;
  writeStorage(STORAGE_KEY, normalized);
  if (graphicsSettingsReplicant?.data) {
    pendingLocale = null;
    graphicsSettingsReplicant.data.locale = normalized;
    graphicsSettingsReplicant.save?.(true);
  } else {
    pendingLocale = normalized;
  }
};

export const t = (key: keyof Translations, params?: Record<string, string | number>): string => {
  const currentLocale = locale.value;
  const bundle = messages[currentLocale] || messages.en;
  let text = bundle[key] || messages.en[key] || key;
  if (params) {
    text = text.replace(/\{([^{}]+)\}/g, (match, paramKey: string) =>
      Object.prototype.hasOwnProperty.call(params, paramKey) ? String(params[paramKey]) : match,
    );
  }
  return text;
};
