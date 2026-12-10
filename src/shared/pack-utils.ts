import type { PackCharacter, PackManifest, PackUpdateDiff } from '@/types/pack-types';

export function appendAssetVersion(url: string, versionToken?: string): string {
  if (!url || !versionToken) return url;
  const separator = url.includes('?') ? '&' : '?';
  return `${url}${separator}v=${encodeURIComponent(versionToken)}`;
}

export function computePackUpdateDiff(
  localManifest: PackManifest,
  remoteManifest: PackManifest,
): PackUpdateDiff {
  const localBySlug = new Map<string, PackCharacter>();
  for (const char of localManifest.characters) {
    localBySlug.set(char.slug, char);
  }

  const remoteBySlug = new Map<string, PackCharacter>();
  for (const char of remoteManifest.characters) {
    remoteBySlug.set(char.slug, char);
  }

  const added: PackCharacter[] = [];
  const updatedArt: PackCharacter[] = [];
  const removed: PackCharacter[] = [];

  for (const remoteChar of remoteManifest.characters) {
    const localChar = localBySlug.get(remoteChar.slug);
    if (!localChar) {
      added.push(remoteChar);
      continue;
    }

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

  for (const localChar of localManifest.characters) {
    if (!remoteBySlug.has(localChar.slug)) {
      removed.push(localChar);
    }
  }

  const localTotal = localManifest.characters.reduce((sum, c) => sum + (c.sizeBytes || 0), 0);
  const remoteTotal = remoteManifest.characters.reduce((sum, c) => sum + (c.sizeBytes || 0), 0);

  return {
    added,
    updatedArt,
    removed,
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
