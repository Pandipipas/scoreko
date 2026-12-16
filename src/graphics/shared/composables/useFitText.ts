import { nextTick, onBeforeUnmount, onMounted, watch, type Ref, type WatchSource } from 'vue';
import { fitText } from '../fit-text';

export interface FitTextTarget {
  container: Ref<HTMLElement | null>;
  text: Ref<HTMLElement | null>;
  maxSize: number;
  minSize?: number;
  watchSources?: WatchSource<unknown>[];
}

export function useFitText<T extends Record<string, FitTextTarget>>(targets: T) {
  const fit = (key: keyof T) => {
    const target = targets[key];
    if (!target) return;
    fitText(target.container.value, target.text.value, target.maxSize, target.minSize ?? 1);
  };

  const refitAll = () => {
    for (const key of Object.keys(targets) as Array<keyof T>) {
      fit(key);
    }
  };

  const scheduleFit = (callback: () => void = refitAll) => {
    void nextTick(() => {
      callback();
    });
  };

  let isUnmounted = false;

  onMounted(() => {
    window.addEventListener('resize', refitAll);
    scheduleFit();
    // re-measure once bundled web fonts finish loading in OBS Browser Source
    void document.fonts?.ready.then(() => {
      if (!isUnmounted) {
        refitAll();
      }
    });
  });

  onBeforeUnmount(() => {
    isUnmounted = true;
    window.removeEventListener('resize', refitAll);
  });

  for (const key of Object.keys(targets) as Array<keyof T>) {
    const sources = targets[key]?.watchSources;
    if (sources && sources.length > 0) {
      watch(sources, () => scheduleFit(() => fit(key)));
    }
  }

  return {
    fit,
    refitAll,
    scheduleFit,
  };
}
