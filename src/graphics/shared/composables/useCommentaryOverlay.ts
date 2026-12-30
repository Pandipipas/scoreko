import { computed } from 'vue';
import { useReplicant } from '@/bridge/client';
import { SAMPLE_COMMENTARY_DATA } from '@/shared/graphics';
import type { Schemas } from '@/types';
import { isSamplePreviewMode } from '../fit-text';

export interface CommentaryOverlayOptions {
  defaultLeftName?: string;
  defaultRightName?: string;
}

const DEFAULT_COMMENTARY: Schemas.Commentary = {
  leftCommentator: '',
  leftCommentatorTwitter: '',
  rightCommentator: '',
  rightCommentatorTwitter: '',
};

export function formatTwitterHandle(handle?: string): string {
  if (!handle) return '';
  const trimmed = handle.trim();
  if (!trimmed) return '';
  return trimmed.startsWith('@') ? trimmed : `@${trimmed}`;
}

export function useCommentaryOverlay(options: CommentaryOverlayOptions = {}) {
  const defaultLeftName = options.defaultLeftName ?? 'COMMENTATOR 1';
  const defaultRightName = options.defaultRightName ?? 'COMMENTATOR 2';

  const samplePreview = isSamplePreviewMode();
  const commentaryReplicant = useReplicant<Schemas.Commentary>('commentary', { readOnly: true });

  const commentary = computed<Schemas.Commentary>(() =>
    samplePreview ? SAMPLE_COMMENTARY_DATA : (commentaryReplicant?.data ?? DEFAULT_COMMENTARY),
  );

  const hasAnyCommentator = computed(() =>
    Boolean(commentary.value.leftCommentator?.trim() || commentary.value.rightCommentator?.trim()),
  );

  const leftCommentator = computed(() => {
    const name = commentary.value.leftCommentator?.trim();
    if (name) return name;
    return hasAnyCommentator.value ? '' : defaultLeftName;
  });

  const rightCommentator = computed(() => {
    const name = commentary.value.rightCommentator?.trim();
    if (name) return name;
    return hasAnyCommentator.value ? '' : defaultRightName;
  });

  const leftCommentatorTwitter = computed(() =>
    leftCommentator.value ? formatTwitterHandle(commentary.value.leftCommentatorTwitter) : '',
  );

  const rightCommentatorTwitter = computed(() =>
    rightCommentator.value ? formatTwitterHandle(commentary.value.rightCommentatorTwitter) : '',
  );

  return {
    samplePreview,
    commentary,
    hasAnyCommentator,
    leftCommentator,
    rightCommentator,
    leftCommentatorTwitter,
    rightCommentatorTwitter,
  };
}
