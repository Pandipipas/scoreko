export interface OverlaySkinAdaptationMeta {
  id: string;
  // Matches the game's pack ID in scoreko-packs (e.g. 'tekken-8') and the folder under adaptations/
  slug: string;
  name: string;
  author?: string;
  description?: string;
}

export interface OverlaySkinMeta {
  id: string;
  name: string;
  author?: string;
  description?: string;
  adaptations?: readonly OverlaySkinAdaptationMeta[];
}

export interface ResolvedOverlaySkin {
  skin: OverlaySkinMeta;
  adaptation: OverlaySkinAdaptationMeta | null;
  resolvedId: string;
}

export const SKIN_ID_PATTERN = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;

export const getAllOverlaySkinIds = (skins: readonly OverlaySkinMeta[]): string[] =>
  skins.flatMap((skin) => [
    skin.id,
    ...(skin.adaptations?.map((adaptation) => adaptation.id) ?? []),
  ]);

export const isValidOverlaySkinId = (skins: readonly OverlaySkinMeta[], skinId: string): boolean =>
  getAllOverlaySkinIds(skins).includes(skinId);

export const resolveOverlaySkin = (
  skins: readonly OverlaySkinMeta[],
  skinId: string,
): ResolvedOverlaySkin | null => {
  for (const skin of skins) {
    if (skin.id === skinId) {
      return { skin, adaptation: null, resolvedId: skin.id };
    }
    const adaptation = skin.adaptations?.find((item) => item.id === skinId);
    if (adaptation) {
      return { skin, adaptation, resolvedId: adaptation.id };
    }
  }
  return null;
};
