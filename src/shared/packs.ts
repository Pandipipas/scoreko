import type {
  PackAssistLabel,
  PackCharacter,
  PackGameFormat,
  PackManifest,
  PackUpdateDiff,
  ResolvedPackGameFormat,
} from '@/types/packs';

export function appendAssetVersion(url: string, versionToken?: string): string {
  if (!url || !versionToken) return url;
  const separator = url.includes('?') ? '&' : '?';
  return `${url}${separator}v=${encodeURIComponent(versionToken)}`;
}

export function resolveAssistLabel(
  label: PackAssistLabel | undefined,
  fallback: PackAssistLabel,
): PackAssistLabel {
  const singular = label?.singular?.trim() || fallback.singular;
  const plural = label?.plural?.trim() || fallback.plural;
  return { singular, plural };
}

export function resolvePackFormat(format: PackGameFormat | undefined): ResolvedPackGameFormat {
  const rawChars = format?.charactersPerSide;
  const charactersPerSide =
    typeof rawChars === 'number' && Number.isFinite(rawChars)
      ? Math.min(4, Math.max(1, Math.floor(rawChars)))
      : 1;

  const rawMaxPlayers = format?.maxPlayersPerSide;
  const maxPlayersPerSide =
    typeof rawMaxPlayers === 'number' && Number.isFinite(rawMaxPlayers)
      ? Math.min(2, Math.max(1, Math.floor(rawMaxPlayers)))
      : 1;

  const rawDefaultPlayers = format?.defaultPlayersPerSide;
  const defaultPlayersPerSide =
    typeof rawDefaultPlayers === 'number' && Number.isFinite(rawDefaultPlayers)
      ? Math.min(maxPlayersPerSide, Math.max(1, Math.floor(rawDefaultPlayers)))
      : 1;

  return {
    charactersPerSide,
    maxPlayersPerSide,
    defaultPlayersPerSide,
  };
}

function diffCharacterLists(
  localList: PackCharacter[],
  remoteList: PackCharacter[],
): {
  added: PackCharacter[];
  updatedArt: PackCharacter[];
  removed: PackCharacter[];
} {
  const localBySlug = new Map<string, PackCharacter>();
  for (const char of localList) {
    localBySlug.set(char.slug, char);
  }

  const added: PackCharacter[] = [];
  const updatedArt: PackCharacter[] = [];

  for (const remoteChar of remoteList) {
    const localChar = localBySlug.get(remoteChar.slug);
    if (!localChar) {
      added.push(remoteChar);
      continue;
    }
    localBySlug.delete(remoteChar.slug);

    const shaChanged =
      Boolean(remoteChar.sha256 && localChar.sha256) &&
      remoteChar.sha256!.toLowerCase() !== localChar.sha256!.toLowerCase();
    const thumbShaChanged =
      Boolean(remoteChar.thumbSha256 && localChar.thumbSha256) &&
      remoteChar.thumbSha256!.toLowerCase() !== localChar.thumbSha256!.toLowerCase();
    const sizeChanged =
      remoteChar.sizeBytes > 0 &&
      localChar.sizeBytes > 0 &&
      remoteChar.sizeBytes !== localChar.sizeBytes;

    if (shaChanged || thumbShaChanged || sizeChanged) {
      updatedArt.push(remoteChar);
    }
  }

  return { added, updatedArt, removed: [...localBySlug.values()] };
}

export function computePackUpdateDiff(
  localManifest: PackManifest,
  remoteManifest: PackManifest,
): PackUpdateDiff {
  const localAssists = localManifest.assists ?? [];
  const remoteAssists = remoteManifest.assists ?? [];

  const charDiff = diffCharacterLists(localManifest.characters, remoteManifest.characters);
  const assistDiff = diffCharacterLists(localAssists, remoteAssists);

  const localTotal =
    localManifest.characters.reduce((sum, c) => sum + (c.sizeBytes || 0), 0) +
    localAssists.reduce((sum, c) => sum + (c.sizeBytes || 0), 0);
  const remoteTotal =
    remoteManifest.characters.reduce((sum, c) => sum + (c.sizeBytes || 0), 0) +
    remoteAssists.reduce((sum, c) => sum + (c.sizeBytes || 0), 0);

  return {
    added: charDiff.added,
    updatedArt: charDiff.updatedArt,
    removed: charDiff.removed,
    addedAssists: assistDiff.added,
    updatedArtAssists: assistDiff.updatedArt,
    removedAssists: assistDiff.removed,
    sizeDeltaBytes: remoteTotal - localTotal,
    fromVersion: localManifest.gameVersion,
    toVersion: remoteManifest.gameVersion,
  };
}

export function formatPackBytes(bytes: number): string {
  const abs = Math.abs(bytes);
  const sign = bytes < 0 ? '-' : '';
  if (abs < 1024) return `${sign}${abs} B`;
  if (abs < 1024 * 1024) return `${sign}${(abs / 1024).toFixed(1)} KB`;
  if (abs < 1024 * 1024 * 1024) return `${sign}${(abs / (1024 * 1024)).toFixed(1)} MB`;
  return `${sign}${(abs / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}
