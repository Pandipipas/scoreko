// @vitest-environment happy-dom
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { nextTick, reactive, ref } from 'vue';
import { readStorageSnapshot, syncStateWithReplicant } from '../store-sync';

interface SampleState {
  name: string;
  score: number;
}

const normalizeSample = (input: unknown): SampleState => {
  const obj = typeof input === 'object' && input !== null ? (input as Partial<SampleState>) : {};
  return {
    name: typeof obj.name === 'string' ? obj.name : '',
    score: typeof obj.score === 'number' ? obj.score : 0,
  };
};

describe('store-sync', () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it('reads and normalizes valid snapshots from localStorage', () => {
    localStorage.setItem('test_sync_key', JSON.stringify({ name: 'Ryu', score: 2 }));
    expect(readStorageSnapshot('test_sync_key', normalizeSample)).toEqual({
      name: 'Ryu',
      score: 2,
    });

    localStorage.setItem('test_sync_key', '{bad-json');
    expect(readStorageSnapshot('test_sync_key', normalizeSample)).toBeNull();
  });

  it('syncs state bidirectionally and flushes discrete numeric changes immediately', async () => {
    const state = ref<SampleState>({ name: 'P1', score: 0 });
    const save = vi.fn();
    const replicant = reactive<{
      data: SampleState | undefined;
      save: (immediate?: boolean) => void;
    }>({
      data: { name: 'Initial', score: 1 },
      save,
    });

    syncStateWithReplicant(state, replicant, normalizeSample, 'test_sync_key');
    expect(state.value).toEqual({ name: 'Initial', score: 1 });

    state.value.score = 2;
    await nextTick();
    expect(replicant.data).toEqual({ name: 'Initial', score: 2 });
    expect(save).toHaveBeenLastCalledWith(true);

    state.value.name = 'Ken';
    await nextTick();
    expect(replicant.data).toEqual({ name: 'Ken', score: 2 });
    expect(save).toHaveBeenLastCalledWith(false);
  });

  it('flushes assist, tag array, duo toggle, and partner ID picks immediately while debouncing partner typing', async () => {
    interface FormatState {
      leftAssist: string;
      leftSecondaryCharacters: string[];
      leftDuoEnabled: boolean;
      leftPartner: { playerId: string; nameOverride: string };
    }
    const normalize = (input: unknown): FormatState => {
      const obj = (input ?? {}) as Partial<FormatState>;
      return {
        leftAssist: obj.leftAssist ?? '',
        leftSecondaryCharacters: Array.isArray(obj.leftSecondaryCharacters)
          ? [...obj.leftSecondaryCharacters]
          : [],
        leftDuoEnabled: Boolean(obj.leftDuoEnabled),
        leftPartner: {
          playerId: obj.leftPartner?.playerId ?? '',
          nameOverride: obj.leftPartner?.nameOverride ?? '',
        },
      };
    };

    const state = ref<FormatState>(normalize({}));
    const save = vi.fn();
    const replicant = reactive<{
      data: FormatState | undefined;
      save: (immediate?: boolean) => void;
    }>({
      data: normalize({}),
      save,
    });

    syncStateWithReplicant(state, replicant, normalize);

    state.value.leftAssist = 'sub-zero';
    await nextTick();
    expect(save).toHaveBeenLastCalledWith(true);

    state.value.leftSecondaryCharacters = ['ekko'];
    await nextTick();
    expect(save).toHaveBeenLastCalledWith(true);

    state.value.leftDuoEnabled = true;
    await nextTick();
    expect(save).toHaveBeenLastCalledWith(true);

    state.value.leftPartner = { playerId: 'p2', nameOverride: '' };
    await nextTick();
    expect(save).toHaveBeenLastCalledWith(true);

    state.value.leftPartner = { playerId: 'p2', nameOverride: 'TypedName' };
    await nextTick();
    expect(save).toHaveBeenLastCalledWith(false);
  });
});
