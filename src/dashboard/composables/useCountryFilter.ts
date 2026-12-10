import { computed, ref, watch } from 'vue';
import { getCountryLabel, getCountryOptions } from '@/shared/countries';
import { locale } from '../i18n';
import { useClearableSelectFilter } from './useClearableSelectFilter';

export function useCountryOptions() {
  const countryOptions = computed(() => getCountryOptions(locale.value));
  const filteredCountryOptions = ref(countryOptions.value);

  watch(countryOptions, (opts) => {
    filteredCountryOptions.value = opts;
  });

  const filterCountries = (value: string, update: (fn: () => void) => void) => {
    update(() => {
      const needle = value.toLowerCase().trim();
      filteredCountryOptions.value = needle
        ? countryOptions.value.filter((c) => c.label.toLowerCase().includes(needle))
        : countryOptions.value;
    });
  };

  return { countryOptions, filteredCountryOptions, filterCountries };
}

export function useCountryFilter(getOverride: () => string, onClear: () => void) {
  const { filteredCountryOptions: filteredOptions, filterCountries } = useCountryOptions();
  const countryInput = ref('');

  watch(
    [getOverride, locale],
    ([value, currentLocale]) => {
      countryInput.value = getCountryLabel(value, currentLocale);
    },
    { immediate: true },
  );

  const { onFocus, onBlur, onFilter } = useClearableSelectFilter(filterCountries, onClear);

  return { countryInput, filteredOptions, onFilter, onFocus, onBlur };
}
