import type {
  PackAssistLabel,
  PackCharacter,
  PackManifest,
  ResolvedPackGameFormat,
} from '@/types/packs';
import { appendAssetVersion, resolvePackFormat } from './packs';

export interface FightingCharacterOption {
  label: string;
  value: string;
  image: string;
  thumb: string;
  dlc?: boolean;
}

export interface PackGameDefaults {
  leftCharacter: string;
  rightCharacter: string;
  leftTag: string[];
  rightTag: string[];
  leftAssist: string;
  rightAssist: string;
}

interface InstalledPackData {
  characters: FightingCharacterOption[];
  assists: FightingCharacterOption[];
  assistLabel?: PackAssistLabel;
  format: ResolvedPackGameFormat;
  defaults?: PackGameDefaults;
}

const DEFAULT_GAME_FORMAT: ResolvedPackGameFormat = {
  charactersPerSide: 1,
  maxPlayersPerSide: 1,
  defaultPlayersPerSide: 1,
};

const installedPacks = new Map<string, InstalledPackData>();

const mapPackEntries = (
  packId: string,
  folder: 'characters' | 'assists',
  entries: PackCharacter[],
  versionToken?: string,
): FightingCharacterOption[] =>
  entries.map((entry: PackCharacter) => {
    const fullUrl = appendAssetVersion(
      `/packs/${packId}/${folder}/${entry.slug}.webp`,
      versionToken,
    );
    return {
      label: entry.name,
      value: entry.slug,
      image: fullUrl,
      thumb: entry.thumbSha256
        ? appendAssetVersion(`/packs/${packId}/${folder}/${entry.slug}-thumb.webp`, versionToken)
        : fullUrl,
      dlc: entry.dlc ?? false,
    };
  });

export const registerInstalledPack = (manifest: PackManifest, cacheBustToken?: string): void => {
  const { id, name, characters, assists, assistLabel, format, defaultPair, gameVersion } = manifest;
  const versionToken = cacheBustToken ?? gameVersion;

  installedPacks.set(name, {
    characters: mapPackEntries(id, 'characters', characters, versionToken),
    assists: mapPackEntries(id, 'assists', assists ?? [], versionToken),
    assistLabel,
    format: resolvePackFormat(format),
    defaults: defaultPair
      ? {
          leftCharacter: defaultPair.left,
          rightCharacter: defaultPair.right,
          leftTag: Array.isArray(defaultPair.leftTag) ? [...defaultPair.leftTag] : [],
          rightTag: Array.isArray(defaultPair.rightTag) ? [...defaultPair.rightTag] : [],
          leftAssist: defaultPair.leftAssist ?? '',
          rightAssist: defaultPair.rightAssist ?? '',
        }
      : undefined,
  });
};

export const unregisterInstalledPack = (gameName: string): void => {
  installedPacks.delete(gameName);
};

export const getCharactersByGame = (game: string): FightingCharacterOption[] =>
  installedPacks.get(game)?.characters ?? [];

export const getAssistsByGame = (game: string): FightingCharacterOption[] =>
  installedPacks.get(game)?.assists ?? [];

export const getAssistLabelByGame = (game: string): PackAssistLabel | undefined =>
  installedPacks.get(game)?.assistLabel;

export const getGameFormatByGame = (game: string): ResolvedPackGameFormat =>
  installedPacks.get(game)?.format ?? DEFAULT_GAME_FORMAT;

export const getDefaultCharactersByGame = (game: string): PackGameDefaults | undefined => {
  const defaults = installedPacks.get(game)?.defaults;
  if (!defaults) return undefined;
  return {
    ...defaults,
    leftTag: [...defaults.leftTag],
    rightTag: [...defaults.rightTag],
  };
};
