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

  const handleVisibilityChange = () => {
    if (!document.hidden && !isUnmounted) {
      refitAll();
    }
  };

  const observedElements = new Map<Element, Set<keyof T>>();
  const resizeObserver =
    typeof ResizeObserver !== 'undefined'
      ? new ResizeObserver((entries) => {
          if (isUnmounted) return;
          for (const entry of entries) {
            const keys = observedElements.get(entry.target);
            if (!keys) continue;
            for (const key of keys) {
              fit(key);
            }
          }
        })
      : null;

  const unobserveContainer = (el: HTMLElement | null | undefined, key: keyof T) => {
    if (!el || !resizeObserver) return;
    const keys = observedElements.get(el);
    if (!keys) return;
    keys.delete(key);
    if (keys.size === 0) {
      observedElements.delete(el);
      resizeObserver.unobserve(el);
    }
  };

  const observeContainer = (el: HTMLElement | null | undefined, key: keyof T) => {
    if (!el || !resizeObserver) return;
    let keys = observedElements.get(el);
    if (!keys) {
      keys = new Set();
      observedElements.set(el, keys);
      resizeObserver.observe(el);
    }
    keys.add(key);
  };

  onMounted(() => {
    window.addEventListener('resize', refitAll);
    document.addEventListener('visibilitychange', handleVisibilityChange);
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
    document.removeEventListener('visibilitychange', handleVisibilityChange);
    resizeObserver?.disconnect();
    observedElements.clear();
  });

  for (const key of Object.keys(targets) as Array<keyof T>) {
    const target = targets[key];
    if (!target) continue;

    if (resizeObserver) {
      watch(
        target.container,
        (nextEl, prevEl) => {
          if (prevEl) unobserveContainer(prevEl, key);
          if (nextEl) observeContainer(nextEl, key);
        },
        { immediate: true, flush: 'post' },
      );
    }

    const sources = target.watchSources;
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
