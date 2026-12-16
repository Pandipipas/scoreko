import { ref, watch, type Ref } from 'vue';
import { resolveCountryCode } from '@/shared/countries';

const flagModules = import.meta.glob('/node_modules/flag-icons/flags/4x3/*.svg', {
  import: 'default',
  query: '?url',
}) as Record<string, () => Promise<string>>;

const flagUrlCache: Record<string, string> = {};

export async function loadFlagUrl(country?: string): Promise<string> {
  const code = resolveCountryCode(country)?.toLowerCase();
  if (!code) {
    return '';
  }

  const cached = flagUrlCache[code];
  if (cached) {
    return cached;
  }

  const moduleLoader = flagModules[`/node_modules/flag-icons/flags/4x3/${code}.svg`];
  if (!moduleLoader) {
    return '';
  }

  const url = await moduleLoader();
  flagUrlCache[code] = url;
  return url;
}

export function useFlagUrl(countrySource: () => string | undefined): Ref<string> {
  const flagUrl = ref('');

  watch(
    countrySource,
    async (country, _previousCountry, onCleanup) => {
      let cancelled = false;
      onCleanup(() => {
        cancelled = true;
      });
      const url = await loadFlagUrl(country);
      if (!cancelled) {
        flagUrl.value = url;
      }
    },
    { immediate: true },
  );

  return flagUrl;
}
