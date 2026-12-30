import { computed, ref, watch } from 'vue';
import { appBridge } from '@/bridge/client';
import type { PackCharacter, PackManifest } from '@/types/packs';
import { usePacksStore } from '../stores/packs';
import { TOUR_DEMO_SCOREBOARD } from '../util/tour-demo-data';
import { useDashboardUi } from './useDashboardUi';

const cachedManifest = ref<PackManifest | null>(null);
let fetchInFlight = false;

const findCharacterMatch = (
  characters: PackCharacter[] | undefined,
  needle: string,
): PackCharacter | undefined => {
  if (!characters?.length) return undefined;
  const lower = needle.toLowerCase();
  return characters.find(
    (c) => c.slug.toLowerCase().includes(lower) || c.name.toLowerCase().includes(lower),
  );
};

export const useTourDemoAssets = () => {
  const packRegistry = usePacksStore();
  const ux = useDashboardUi();

  const packId = computed(() => {
    const entry = packRegistry.registry?.packs.find(
      (p) =>
        p.name.toLowerCase() === TOUR_DEMO_SCOREBOARD.game.toLowerCase() ||
        p.id.toLowerCase() === TOUR_DEMO_SCOREBOARD.packIdFallback,
    );
    return entry?.id || TOUR_DEMO_SCOREBOARD.packIdFallback;
  });

  const isPackInstalled = computed(() => packRegistry.installedPackIds.includes(packId.value));

  const ensureManifestLoaded = () => {
    if (cachedManifest.value || fetchInFlight) return;
    fetchInFlight = true;
    void appBridge
      .sendMessage<PackManifest>('getPackManifest', packId.value)
      .then((manifest) => {
        if (manifest?.characters?.length) {
          cachedManifest.value = manifest;
        }
      })
      .catch(() => {
        // fallback slugs are used if the remote manifest cannot be reached
      })
      .finally(() => {
        fetchInFlight = false;
      });
  };

  watch(
    () => ux.activeTourId.value === 'dashboard',
    (active) => {
      if (active) {
        ensureManifestLoaded();
      }
    },
    { immediate: true },
  );

  const leftChar = computed(() => findCharacterMatch(cachedManifest.value?.characters, 'xiaoyu'));
  const rightChar = computed(() => findCharacterMatch(cachedManifest.value?.characters, 'roger'));

  const buildCharUrl = (
    char: PackCharacter | undefined,
    fallbackSlug: string,
    isThumb: boolean,
  ) => {
    const slug = char?.slug || fallbackSlug;
    if (isPackInstalled.value) {
      return packRegistry.getLocalCharacterImageUrl(packId.value, slug, isThumb);
    }
    const fileSlug = isThumb ? `${slug}-thumb` : slug;
    return packRegistry.getCharacterImageRepoUrl(packId.value, fileSlug, 'webp');
  };

  const heroUrl = computed(() =>
    isPackInstalled.value
      ? packRegistry.getLocalHeroUrl(packId.value)
      : packRegistry.getPackHeroUrl(packId.value),
  );

  const logoUrl = computed(() =>
    isPackInstalled.value
      ? packRegistry.getLocalLogoUrl(packId.value)
      : packRegistry.getPackLogoUrl(packId.value),
  );

  const leftCharacterLabel = computed(
    () => leftChar.value?.name || TOUR_DEMO_SCOREBOARD.leftCharacterFallbackName,
  );
  const rightCharacterLabel = computed(
    () => rightChar.value?.name || TOUR_DEMO_SCOREBOARD.rightCharacterFallbackName,
  );

  const leftCharacterImage = computed(() =>
    buildCharUrl(leftChar.value, TOUR_DEMO_SCOREBOARD.leftCharacterFallbackSlug, false),
  );
  const rightCharacterImage = computed(() =>
    buildCharUrl(rightChar.value, TOUR_DEMO_SCOREBOARD.rightCharacterFallbackSlug, false),
  );

  const leftCharacterThumb = computed(() =>
    buildCharUrl(leftChar.value, TOUR_DEMO_SCOREBOARD.leftCharacterFallbackSlug, true),
  );
  const rightCharacterThumb = computed(() =>
    buildCharUrl(rightChar.value, TOUR_DEMO_SCOREBOARD.rightCharacterFallbackSlug, true),
  );

  return {
    heroUrl,
    logoUrl,
    leftCharacterLabel,
    rightCharacterLabel,
    leftCharacterImage,
    rightCharacterImage,
    leftCharacterThumb,
    rightCharacterThumb,
  };
};
