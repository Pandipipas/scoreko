import type { PacksConfig } from '@/types/schemas';

export type { PacksConfig };

const getPackRawUrl = (config: PacksConfig, repoPath: string): string => {
  if (config.baseUrl.includes('github.com')) {
    return `https://raw.githubusercontent.com/${config.owner}/${config.repo}/${config.branch}/${repoPath}`;
  }
  return `${config.baseUrl}/${config.owner}/${config.repo}/raw/branch/${config.branch}/${repoPath}`;
};

export const getPackLogoUrl = (config: PacksConfig, packId: string): string =>
  getPackRawUrl(config, `${packId}/logo.webp`);

export const getPackHeroUrl = (config: PacksConfig, packId: string): string =>
  getPackRawUrl(config, `${packId}/hero.webp`);

export const getPackHeaderUrl = (config: PacksConfig, packId: string): string =>
  getPackRawUrl(config, `${packId}/header.webp`);

export const getPackIngameUrl = (config: PacksConfig, packId: string): string =>
  getPackRawUrl(config, `${packId}/ingame.webp`);

export const getCharacterImageRepoUrl = (
  config: PacksConfig,
  packId: string,
  slug: string,
  ext: string,
): string => getPackRawUrl(config, `${packId}/characters/${slug}.${ext}`);
