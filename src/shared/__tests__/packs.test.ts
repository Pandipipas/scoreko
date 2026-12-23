import { describe, expect, it } from 'vitest';
import { appendAssetVersion, computePackUpdateDiff, formatPackBytes } from '@/shared/packs';
import { getCharacterImageRepoUrl, getPackLogoUrl } from '@/shared/pack-config';
import {
  getCharactersByGame,
  registerInstalledPack,
  unregisterInstalledPack,
} from '@/shared/characters';
import type { PackManifest } from '@/types/packs';

const makeManifest = (overrides: Partial<PackManifest> = {}): PackManifest => ({
  id: 'sf6',
  name: 'Street Fighter 6',
  gameVersion: '1.0.0',
  palette: { start: '#111111', end: '#222222' },
  characters: [
    {
      name: 'Ryu',
      slug: 'ryu',
      dlc: false,
      sizeBytes: 1000,
      sha256: 'aaa',
      thumbSha256: 't-aaa',
    },
    {
      name: 'Ken',
      slug: 'ken',
      dlc: false,
      sizeBytes: 2000,
      sha256: 'bbb',
      thumbSha256: 't-bbb',
    },
    {
      name: 'Luke',
      slug: 'luke',
      dlc: false,
      sizeBytes: 1500,
      sha256: 'ccc',
      thumbSha256: 't-ccc',
    },
  ],
  ...overrides,
});

describe('packs & characters cache busting', () => {
  it('computes added, updated art, removed characters, and size delta', () => {
    const local = makeManifest();
    const remote = makeManifest({
      gameVersion: '2.1.0',
      characters: [
        local.characters[0]!,
        {
          name: 'Ken',
          slug: 'ken',
          dlc: false,
          sizeBytes: 2600,
          sha256: 'bbb-new',
          thumbSha256: 't-bbb',
        },
        {
          name: 'Akuma',
          slug: 'akuma',
          dlc: true,
          sizeBytes: 3000,
          sha256: 'ddd',
          thumbSha256: 't-ddd',
        },
      ],
    });

    const diff = computePackUpdateDiff(local, remote);
    expect(diff.fromVersion).toBe('1.0.0');
    expect(diff.toVersion).toBe('2.1.0');
    expect(diff.added.map((c) => c.slug)).toEqual(['akuma']);
    expect(diff.updatedArt.map((c) => c.slug)).toEqual(['ken']);
    expect(diff.removed.map((c) => c.slug)).toEqual(['luke']);
    // remote = 1000 + 2600 + 3000 = 6600; local = 1000 + 2000 + 1500 = 4500 -> +2100
    expect(diff.sizeDeltaBytes).toBe(2100);
  });

  it('appends cache-busting version query parameter cleanly', () => {
    expect(appendAssetVersion('/packs/sf6/logo.webp', '2.0.0')).toBe(
      '/packs/sf6/logo.webp?v=2.0.0',
    );
    expect(appendAssetVersion('/packs/sf6/logo.webp?foo=1', '2.0.0')).toBe(
      '/packs/sf6/logo.webp?foo=1&v=2.0.0',
    );
    expect(appendAssetVersion('/packs/sf6/logo.webp', '')).toBe('/packs/sf6/logo.webp');
  });

  it('registers installed pack characters with cache-busting version token and updates on re-register', () => {
    const v1 = makeManifest({ gameVersion: '1.0.0' });
    registerInstalledPack(v1, '1.0.0');
    expect(getCharactersByGame('Street Fighter 6')[0]?.image).toBe(
      '/packs/sf6/characters/ryu.webp?v=1.0.0',
    );

    const v2 = makeManifest({
      gameVersion: '2.0.0',
      characters: [...v1.characters, { name: 'Akuma', slug: 'akuma', dlc: true, sizeBytes: 1200 }],
    });
    registerInstalledPack(v2, '2.0.0-12345');
    const updatedChars = getCharactersByGame('Street Fighter 6');
    expect(updatedChars).toHaveLength(4);
    expect(updatedChars[3]).toMatchObject({
      label: 'Akuma',
      value: 'akuma',
      dlc: true,
      image: '/packs/sf6/characters/akuma.webp?v=2.0.0-12345',
    });

    unregisterInstalledPack('Street Fighter 6');
    expect(getCharactersByGame('Street Fighter 6')).toEqual([]);
  });

  it('formats byte sizes accurately', () => {
    expect(formatPackBytes(512)).toBe('512 B');
    expect(formatPackBytes(2048)).toBe('2.0 KB');
    expect(formatPackBytes(5 * 1024 * 1024)).toBe('5.0 MB');
    expect(formatPackBytes(-1024)).toBe('-1.0 KB');
  });

  it('builds remote Gitea and GitHub pack URLs without double slashes', () => {
    const giteaWithSlash = {
      baseUrl: 'https://gitea.panver.cloud/',
      owner: 'Pandipipas',
      repo: 'scoreko-packs',
      branch: 'main',
    };
    const giteaWithoutSlash = {
      ...giteaWithSlash,
      baseUrl: 'https://gitea.panver.cloud',
    };
    const github = {
      ...giteaWithSlash,
      baseUrl: 'https://github.com/',
    };

    expect(getPackLogoUrl(giteaWithSlash, 'sf6')).toBe(
      'https://gitea.panver.cloud/Pandipipas/scoreko-packs/raw/branch/main/sf6/logo.webp',
    );
    expect(getCharacterImageRepoUrl(giteaWithoutSlash, 'sf6', 'ryu', 'webp')).toBe(
      'https://gitea.panver.cloud/Pandipipas/scoreko-packs/raw/branch/main/sf6/characters/ryu.webp',
    );
    expect(getPackLogoUrl(github, 'sf6')).toBe(
      'https://raw.githubusercontent.com/Pandipipas/scoreko-packs/main/sf6/logo.webp',
    );
  });
});
