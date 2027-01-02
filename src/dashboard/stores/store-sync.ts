import { watch, type Ref } from 'vue';
import { isEqual } from '@/bridge/client';
import { readJsonStorage, writeStorage } from '@/shared/storage';

interface ReplicantLike<T> {
  data: T | undefined;
  save: (immediate?: boolean) => void;
}

// flush scores, toggles, and dropdown picks right away; only debounce typing
const isDiscreteChange = (prev: unknown, next: unknown): boolean => {
  if (typeof prev !== typeof next) return true;
  if (typeof prev === 'number' || typeof prev === 'boolean') return true;
  if (Array.isArray(prev) || Array.isArray(next)) return true;
  if (typeof prev === 'object' && prev !== null && typeof next === 'object' && next !== null) {
    const prevObj = prev as Record<string, unknown>;
    const nextObj = next as Record<string, unknown>;
    const allKeys = new Set([...Object.keys(prevObj), ...Object.keys(nextObj)]);
    for (const key of allKeys) {
      const v1 = prevObj[key];
      const v2 = nextObj[key];
      if (isEqual(v1, v2)) continue;
      if (typeof v1 === 'number' || typeof v2 === 'number') return true;
      if (typeof v1 === 'boolean' || typeof v2 === 'boolean') return true;
      if (Array.isArray(v1) || Array.isArray(v2)) return true;
      if (key.endsWith('Partner') && isDiscreteChange(v1, v2)) {
        return true;
      }
      if (
        key === 'game' ||
        key.endsWith('Id') ||
        key.endsWith('Status') ||
        key === 'character' ||
        key.endsWith('Character') ||
        key === 'assist' ||
        key.endsWith('Assist')
      ) {
        return true;
      }
    }
  }
  return false;
};

export const readStorageSnapshot = <T>(
  storageKey: string,
  normalize: (input: unknown) => T,
): T | null => {
  const parsed = readJsonStorage<unknown>(storageKey);
  if (parsed === null) {
    return null;
  }
  try {
    return normalize(parsed);
  } catch {
    return null;
  }
};

export const syncStateWithReplicant = <T>(
  state: Ref<T>,
  replicant: ReplicantLike<T> | undefined,
  normalize: (input: unknown) => T,
  storageKey?: string,
): void => {
  let lastPersistedJson: string | null = null;

  const persistSnapshot = (value: T): void => {
    if (!storageKey) {
      return;
    }
    try {
      const serialized = JSON.stringify(value);
      if (serialized === lastPersistedJson) {
        return;
      }
      lastPersistedJson = serialized;
      writeStorage(storageKey, serialized);
    } catch {
      // ignore non-serializable snapshots
    }
  };

  watch(
    () => replicant?.data,
    (value) => {
      if (!value) {
        return;
      }

      const normalized = normalize(value);

      if (!isEqual(normalized, state.value)) {
        state.value = normalized;
      }

      persistSnapshot(state.value);
    },
    { deep: true, immediate: true },
  );

  watch(
    state,
    (value) => {
      persistSnapshot(value);

      if (!replicant) {
        return;
      }

      const normalized = normalize(value);

      if (!isEqual(normalized, replicant.data)) {
        const isDiscrete = isDiscreteChange(replicant.data, normalized);
        replicant.data = normalized;
        replicant.save(isDiscrete);
      }
    },
    { deep: true },
  );
};
