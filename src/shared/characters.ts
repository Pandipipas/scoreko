import type { PackManifest, PackCharacter } from '@/types/pack-types';
import { appendAssetVersion } from './pack-utils';

export interface FightingCharacterOption {
  label: string;
  value: string;
  image: string;
  thumb: string;
  dlc?: boolean;
}

const installedPackCharacters: Record<string, FightingCharacterOption[]> = {};
const installedPackDefaults: Record<string, { leftCharacter: string; rightCharacter: string }> = {};

export const registerInstalledPack = (manifest: PackManifest, cacheBustToken?: string): void => {
  const { id, name, characters, defaultPair, gameVersion } = manifest;
  const versionToken = cacheBustToken ?? gameVersion;

  installedPackCharacters[name] = characters.map((char: PackCharacter) => {
    const fullUrl = appendAssetVersion(`/packs/${id}/characters/${char.slug}.webp`, versionToken);
    return {
      label: char.name,
      value: char.slug,
      image: fullUrl,
      thumb: char.thumbSha256
        ? appendAssetVersion(`/packs/${id}/characters/${char.slug}-thumb.webp`, versionToken)
        : fullUrl,
      dlc: char.dlc ?? false,
    };
  });

  if (defaultPair) {
    installedPackDefaults[name] = {
      leftCharacter: defaultPair.left,
      rightCharacter: defaultPair.right,
    };
  }
};

export const unregisterInstalledPack = (gameName: string): void => {
  delete installedPackCharacters[gameName];
  delete installedPackDefaults[gameName];
};

export const getCharactersByGame = (game: string): FightingCharacterOption[] =>
  installedPackCharacters[game] ?? [];

export const getDefaultCharactersByGame = (
  game: string,
): { leftCharacter: string; rightCharacter: string } | undefined => installedPackDefaults[game];
