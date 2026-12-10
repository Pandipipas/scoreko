import { defineStore } from 'pinia';
import { computed, ref } from 'vue';
import { commentaryReplicant } from '@/bridge/replicants';
import type { Schemas } from '@/types';
import { syncStateWithReplicant } from './store-sync';

type Commentary = Schemas.Commentary;

const defaultCommentary: Commentary = {
  leftCommentator: '',
  leftCommentatorTwitter: '',
  rightCommentator: '',
  rightCommentatorTwitter: '',
};

const normalizeCommentary = (input: unknown): Commentary => {
  const candidate =
    typeof input === 'object' && input !== null ? (input as Record<string, unknown>) : {};
  return {
    leftCommentator: typeof candidate.leftCommentator === 'string' ? candidate.leftCommentator : '',
    leftCommentatorTwitter:
      typeof candidate.leftCommentatorTwitter === 'string' ? candidate.leftCommentatorTwitter : '',
    rightCommentator:
      typeof candidate.rightCommentator === 'string' ? candidate.rightCommentator : '',
    rightCommentatorTwitter:
      typeof candidate.rightCommentatorTwitter === 'string'
        ? candidate.rightCommentatorTwitter
        : '',
  };
};

export const useCommentaryStore = defineStore('commentary', () => {
  const commentary = ref<Commentary>({ ...defaultCommentary });
  syncStateWithReplicant(commentary, commentaryReplicant, normalizeCommentary);

  const field = <K extends keyof Commentary>(key: K) =>
    computed({
      get: () => commentary.value[key],
      set: (value: Commentary[K]) => {
        commentary.value = { ...commentary.value, [key]: value };
      },
    });

  const leftCommentator = field('leftCommentator');
  const leftCommentatorTwitter = field('leftCommentatorTwitter');
  const rightCommentator = field('rightCommentator');
  const rightCommentatorTwitter = field('rightCommentatorTwitter');

  const swapCommentators = () => {
    commentary.value = {
      leftCommentator: commentary.value.rightCommentator,
      leftCommentatorTwitter: commentary.value.rightCommentatorTwitter,
      rightCommentator: commentary.value.leftCommentator,
      rightCommentatorTwitter: commentary.value.leftCommentatorTwitter,
    };
  };

  return {
    commentary,
    leftCommentator,
    leftCommentatorTwitter,
    rightCommentator,
    rightCommentatorTwitter,
    swapCommentators,
  };
});
