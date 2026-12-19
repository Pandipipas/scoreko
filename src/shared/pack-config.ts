import type { PacksConfig } from '@/types/schemas';

export type { PacksConfig };

const getPackRawUrl = (config: PacksConfig, repoPath: string): string => {
  const cleanPath = repoPath.replace(/^\/+/, '');
  if (config.baseUrl.includes('github.com')) {
    return `https://raw.githubusercontent.com/${config.owner}/${config.repo}/${config.branch}/${cleanPath}`;
  }
  const baseUrl = config.baseUrl.replace(/\/+$/, '');
  return `${baseUrl}/${config.owner}/${config.repo}/raw/branch/${config.branch}/${cleanPath}`;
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

export const getAssistImageRepoUrl = (
  config: PacksConfig,
  packId: string,
  slug: string,
  ext: string,
): string => getPackRawUrl(config, `${packId}/assists/${slug}.${ext}`);
