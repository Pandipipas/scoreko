import { ref } from 'vue';

export function useClearableSelectFilter(
  baseFilter: (value: string, update: (fn: () => void) => void) => void,
  onClear: () => void,
) {
  const justFocused = ref(false);
  const manuallyCleared = ref(false);

  const onFocus = () => {
    justFocused.value = true;
    manuallyCleared.value = false;
  };

  const onBlur = () => {
    if (manuallyCleared.value) {
      onClear();
      manuallyCleared.value = false;
    }
  };

  const onFilter = (val: string, update: (fn: () => void) => void) => {
    baseFilter(val, (fn) => {
      update(() => {
        if (justFocused.value) {
          justFocused.value = false;
          if (val === '') {
            fn();
            return;
          }
        }

        manuallyCleared.value = val === '';
        fn();
      });
    });
  };

  return { onFocus, onBlur, onFilter };
}
