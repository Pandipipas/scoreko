export type PackAssetKind = 'character' | 'assist';

export interface PackAssistLabel {
  singular: string;
  plural: string;
}

export interface PackGameFormat {
  charactersPerSide?: number;
  maxPlayersPerSide?: number;
  defaultPlayersPerSide?: number;
}

export interface ResolvedPackGameFormat {
  charactersPerSide: number;
  maxPlayersPerSide: number;
  defaultPlayersPerSide: number;
}

export interface PackCharacter {
  name: string;
  slug: string;
  dlc?: boolean;
  sizeBytes: number;
  sha256?: string;
  thumbSha256?: string;
}

export interface PackDefaultPair {
  left: string;
  right: string;
  leftTag?: string[];
  rightTag?: string[];
  leftAssist?: string;
  rightAssist?: string;
}

export interface PackRegistryEntry {
  id: string;
  name: string;
  gameVersion: string;
  totalSizeBytes: number;
  logoPath: string;
  characterCount: number;
  assistCount?: number;
  assistLabel?: PackAssistLabel;
  format?: PackGameFormat;
  palette: { start: string; end: string };
}

export interface PackManifest {
  id: string;
  name: string;
  gameVersion: string;
  palette: { start: string; end: string };
  format?: PackGameFormat;
  assistLabel?: PackAssistLabel;
  defaultPair?: PackDefaultPair;
  characters: PackCharacter[];
  assists?: PackCharacter[];
}

export interface PackRegistry {
  schemaVersion: number;
  updatedAt: string;
  packs: PackRegistryEntry[];
}

export interface PackDownloadState {
  status: 'idle' | 'fetching-manifest' | 'downloading' | 'done' | 'error';
  progress: number;
  error?: string;
}

export interface GameSelectOption {
  label: string;
  value: string;
  available: boolean;
  registryEntry: PackRegistryEntry;
  updateInfo?: { installedVersion: string; latestVersion: string };
}

export interface PackIntegrityReport {
  packId: string;
  valid: boolean;
  manifestValid: boolean;
  checkedCharacters: number;
  checkedAssists: number;
  missingFiles: string[];
  corruptedFiles: string[];
  diskSizeBytes: number;
  checkedAtMs: number;
}

export interface PacksStorageInfo {
  packsDir: string;
  totalBytes: number;
  packs: Record<string, number>;
}

export interface PackUpdateDiff {
  added: PackCharacter[];
  updatedArt: PackCharacter[];
  removed: PackCharacter[];
  addedAssists: PackCharacter[];
  updatedArtAssists: PackCharacter[];
  removedAssists: PackCharacter[];
  sizeDeltaBytes: number;
  fromVersion: string;
  toVersion: string;
}

export type PackSortMode = 'default' | 'name' | 'size' | 'characters';
export type PackRosterFilter = 'all' | 'base' | 'dlc';
