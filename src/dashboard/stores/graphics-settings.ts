import { defineStore } from 'pinia';
import { computed, ref } from 'vue';
import { graphicsSettingsReplicant } from '@/bridge/replicants';
import { readStorageSnapshot, syncStateWithReplicant } from './store-sync';
import type { Schemas } from '@/types';
import { isValidOverlaySkinId } from '@/shared/overlay-skins';
import { scoreboardSkins } from '@/shared/scoreboard-skins';
import { commentarySkins } from '@/shared/commentary-skins';
import { LS_KEYS } from '@/shared/constants';

export const useGraphicsSettingsStore = defineStore('graphicsSettings', () => {
  const normalizeSettings = (input: unknown): Schemas.GraphicsSettings => {
    const data = input as Partial<Schemas.GraphicsSettings> | undefined;

    let safeScoreboardSkin = data?.scoreboardSkin ?? '';
    if (!isValidOverlaySkinId(scoreboardSkins, safeScoreboardSkin)) {
      safeScoreboardSkin = scoreboardSkins[0]?.id ?? 'opeik-runback';
    }

    let safeCommentarySkin = data?.commentarySkin ?? '';
    if (!isValidOverlaySkinId(commentarySkins, safeCommentarySkin)) {
      safeCommentarySkin = commentarySkins[0]?.id ?? 'opeik-commentary';
    }

    const safeLocale =
      data?.locale === 'auto' || data?.locale === 'en' || data?.locale === 'es'
        ? data.locale
        : 'auto';
    const safeDefaultCountry = data?.defaultCountry ?? 'ES';

    return {
      scoreboardSkin: safeScoreboardSkin,
      commentarySkin: safeCommentarySkin,
      locale: safeLocale,
      defaultCountry: safeDefaultCountry,
    };
  };

  const settings = ref<Schemas.GraphicsSettings>(
    readStorageSnapshot(LS_KEYS.GRAPHICS_SETTINGS, normalizeSettings) ?? {
      scoreboardSkin: 'opeik-runback',
      commentarySkin: 'opeik-commentary',
      locale: 'auto',
      defaultCountry: 'ES',
    },
  );

  syncStateWithReplicant(
    settings,
    graphicsSettingsReplicant,
    normalizeSettings,
    LS_KEYS.GRAPHICS_SETTINGS,
  );

  const scoreboardSkin = computed({
    get: () => settings.value.scoreboardSkin ?? '',
    set: (val: string) => {
      if (val) settings.value.scoreboardSkin = val;
    },
  });

  const commentarySkin = computed({
    get: () => settings.value.commentarySkin ?? '',
    set: (val: string) => {
      if (val) settings.value.commentarySkin = val;
    },
  });

  const defaultCountry = computed({
    get: () => settings.value.defaultCountry ?? '',
    set: (val: string) => {
      settings.value.defaultCountry = val;
    },
  });

  return {
    scoreboardSkin,
    commentarySkin,
    defaultCountry,
  };
});
