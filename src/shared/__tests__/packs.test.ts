import { afterEach, describe, expect, it } from 'vitest';
import { getCharacterImageRepoUrl, getPackLogoUrl } from '@/shared/pack-config';
import {
  appendAssetVersion,
  computePackUpdateDiff,
  formatPackBytes,
  resolveAssistLabel,
  resolvePackFormat,
} from '@/shared/packs';
import {
  getAssistLabelByGame,
  getAssistsByGame,
  getCharactersByGame,
  getDefaultCharactersByGame,
  getGameFormatByGame,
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
  afterEach(() => {
    unregisterInstalledPack('Mortal Kombat 1');
    unregisterInstalledPack('2XKO');
    unregisterInstalledPack('Street Fighter 6');
  });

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
    expect(diff.addedAssists).toEqual([]);
    expect(diff.updatedArtAssists).toEqual([]);
    expect(diff.removedAssists).toEqual([]);
    // remote = 1000 + 2600 + 3000 = 6600; local = 1000 + 2000 + 1500 = 4500 -> +2100
    expect(diff.sizeDeltaBytes).toBe(2100);
  });

  it('computes assist diffs and size delta alongside playable characters', () => {
    const local = makeManifest({
      id: 'mk1',
      name: 'Mortal Kombat 1',
      assistLabel: { singular: 'Kameo', plural: 'Kameos' },
      characters: [
        { name: 'Sub-Zero', slug: 'sub-zero', dlc: false, sizeBytes: 1000, sha256: 'c1' },
      ],
      assists: [
        { name: 'Sub-Zero', slug: 'sub-zero', dlc: false, sizeBytes: 800, sha256: 'a1' },
        { name: 'Kung Lao', slug: 'kung-lao', dlc: false, sizeBytes: 700, sha256: 'a2' },
      ],
    });
    const remote = makeManifest({
      id: 'mk1',
      name: 'Mortal Kombat 1',
      gameVersion: '1.2.0',
      assistLabel: { singular: 'Kameo', plural: 'Kameos' },
      characters: local.characters,
      assists: [
        { name: 'Sub-Zero', slug: 'sub-zero', dlc: false, sizeBytes: 900, sha256: 'a1-new' },
        { name: 'Ferra', slug: 'ferra', dlc: true, sizeBytes: 1100, sha256: 'a3' },
      ],
    });

    const diff = computePackUpdateDiff(local, remote);
    expect(diff.added).toEqual([]);
    expect(diff.addedAssists.map((c) => c.slug)).toEqual(['ferra']);
    expect(diff.updatedArtAssists.map((c) => c.slug)).toEqual(['sub-zero']);
    expect(diff.removedAssists.map((c) => c.slug)).toEqual(['kung-lao']);
    expect(diff.sizeDeltaBytes).toBe(500);
  });

  it('registers assists, format, and defaults without slug collisions between playable and assist rosters', () => {
    const mk1 = makeManifest({
      id: 'mk1',
      name: 'Mortal Kombat 1',
      assistLabel: { singular: 'Kameo', plural: 'Kameos' },
      format: { charactersPerSide: 1, maxPlayersPerSide: 1 },
      defaultPair: {
        left: 'sub-zero',
        right: 'scorpion',
        leftAssist: 'sub-zero',
        rightAssist: 'kung-lao',
      },
      characters: [
        { name: 'Sub-Zero', slug: 'sub-zero', dlc: false, sizeBytes: 1000, thumbSha256: 't1' },
      ],
      assists: [
        { name: 'Sub-Zero', slug: 'sub-zero', dlc: false, sizeBytes: 800, thumbSha256: 't2' },
        { name: 'Ferra', slug: 'ferra', dlc: true, sizeBytes: 900 },
      ],
    });

    registerInstalledPack(mk1, '1.0.0');
    expect(getAssistsByGame('Mortal Kombat 1').length).toBeGreaterThan(0);
    expect(getAssistLabelByGame('Mortal Kombat 1')).toEqual({
      singular: 'Kameo',
      plural: 'Kameos',
    });
    expect(getCharactersByGame('Mortal Kombat 1')[0]?.image).toBe(
      '/packs/mk1/characters/sub-zero.webp?v=1.0.0',
    );
    expect(getAssistsByGame('Mortal Kombat 1')[0]).toMatchObject({
      label: 'Sub-Zero',
      value: 'sub-zero',
      image: '/packs/mk1/assists/sub-zero.webp?v=1.0.0',
      thumb: '/packs/mk1/assists/sub-zero-thumb.webp?v=1.0.0',
    });
    expect(getDefaultCharactersByGame('Mortal Kombat 1')).toMatchObject({
      leftCharacter: 'sub-zero',
      rightCharacter: 'scorpion',
      leftAssist: 'sub-zero',
      rightAssist: 'kung-lao',
    });

    const twoXko = makeManifest({
      id: '2xko',
      name: '2XKO',
      format: { charactersPerSide: 2, maxPlayersPerSide: 2, defaultPlayersPerSide: 1 },
      defaultPair: {
        left: 'ahri',
        right: 'yasuo',
        leftTag: ['ekko'],
        rightTag: ['darius'],
      },
    });
    registerInstalledPack(twoXko, '1.0.0');
    expect(getGameFormatByGame('2XKO')).toEqual({
      charactersPerSide: 2,
      maxPlayersPerSide: 2,
      defaultPlayersPerSide: 1,
    });
    expect(getDefaultCharactersByGame('2XKO')).toMatchObject({
      leftCharacter: 'ahri',
      rightCharacter: 'yasuo',
      leftTag: ['ekko'],
      rightTag: ['darius'],
    });

    registerInstalledPack({ ...mk1, assists: [], defaultPair: undefined }, '2.0.0');
    expect(getAssistsByGame('Mortal Kombat 1')).toEqual([]);
    expect(getDefaultCharactersByGame('Mortal Kombat 1')).toBeUndefined();

    unregisterInstalledPack('Mortal Kombat 1');
    unregisterInstalledPack('2XKO');
    expect(getAssistsByGame('Mortal Kombat 1')).toEqual([]);
    expect(getGameFormatByGame('2XKO')).toEqual({
      charactersPerSide: 1,
      maxPlayersPerSide: 1,
      defaultPlayersPerSide: 1,
    });
  });

  it('normalizes pack format bounds and assist label fallbacks', () => {
    expect(resolvePackFormat(undefined)).toEqual({
      charactersPerSide: 1,
      maxPlayersPerSide: 1,
      defaultPlayersPerSide: 1,
    });
    expect(
      resolvePackFormat({
        charactersPerSide: 9,
        maxPlayersPerSide: 5,
        defaultPlayersPerSide: 4,
      }),
    ).toEqual({
      charactersPerSide: 4,
      maxPlayersPerSide: 2,
      defaultPlayersPerSide: 2,
    });
    expect(
      resolvePackFormat({
        charactersPerSide: 2.9,
        maxPlayersPerSide: 1,
        defaultPlayersPerSide: 2,
      }),
    ).toEqual({
      charactersPerSide: 2,
      maxPlayersPerSide: 1,
      defaultPlayersPerSide: 1,
    });
    expect(
      resolvePackFormat({
        charactersPerSide: 0,
        maxPlayersPerSide: Number.NaN,
        defaultPlayersPerSide: -3,
      }),
    ).toEqual({
      charactersPerSide: 1,
      maxPlayersPerSide: 1,
      defaultPlayersPerSide: 1,
    });
    expect(
      resolveAssistLabel({ singular: '  ', plural: '' }, { singular: 'Assist', plural: 'Assists' }),
    ).toEqual({ singular: 'Assist', plural: 'Assists' });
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
