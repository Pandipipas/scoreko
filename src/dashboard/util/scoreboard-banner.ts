import { resolveCountryCode } from '@/shared/countries';
import type { Schemas } from '@/types';
import type { PackRegistryEntry } from '@/types/packs';

export interface BannerPalette {
  start: string;
  end: string;
}

export interface SideMatchProgress {
  isLeading: boolean;
  isMatchPoint: boolean;
  isSetWon: boolean;
  pips: boolean[];
}

export const DEFAULT_BANNER_PALETTE: BannerPalette = {
  start: '#E66B3C',
  end: '#38BDF8',
};

const isNonEmptyColor = (value: string | undefined): value is string =>
  typeof value === 'string' && value.trim().length > 0;

export function findPackByGameName<T extends Pick<PackRegistryEntry, 'name'>>(
  gameName: string | undefined,
  packs: readonly T[] | undefined,
): T | undefined {
  const needle = (gameName ?? '').trim().toLowerCase();
  if (!needle || !packs?.length) {
    return undefined;
  }
  return packs.find((pack) => pack.name.trim().toLowerCase() === needle);
}

export function getBannerPalette(
  gameName: string | undefined,
  packs: readonly Pick<PackRegistryEntry, 'name' | 'palette'>[] | undefined,
): BannerPalette {
  const matched = findPackByGameName(gameName, packs);
  if (!matched?.palette) {
    return DEFAULT_BANNER_PALETTE;
  }

  return {
    start: isNonEmptyColor(matched.palette.start)
      ? matched.palette.start
      : DEFAULT_BANNER_PALETTE.start,
    end: isNonEmptyColor(matched.palette.end) ? matched.palette.end : DEFAULT_BANNER_PALETTE.end,
  };
}

export function getSideMatchProgress(
  score: number,
  opponentScore: number,
  targetWins: number,
): SideMatchProgress {
  const safeScore = Number.isFinite(score) ? Math.max(0, Math.floor(score)) : 0;
  const safeOpponent = Number.isFinite(opponentScore) ? Math.max(0, Math.floor(opponentScore)) : 0;
  const safeTarget = Number.isFinite(targetWins)
    ? Math.min(10, Math.max(0, Math.floor(targetWins)))
    : 0;

  const isSetWon = safeTarget > 0 && safeScore >= safeTarget && safeScore > safeOpponent;
  const isMatchPoint = safeTarget > 0 && safeScore === safeTarget - 1 && safeOpponent < safeTarget;
  const isLeading = safeScore > safeOpponent;
  const pips = Array.from({ length: safeTarget }, (_, index) => index < safeScore);

  return {
    isLeading,
    isMatchPoint,
    isSetWon,
    pips,
  };
}

export function getBannerCountryCode(
  overrideCountry?: string | null,
  playerCountry?: string | null,
): string {
  const fromOverride = resolveCountryCode(overrideCountry ?? undefined);
  if (fromOverride) return fromOverride;
  return resolveCountryCode(playerCountry ?? undefined);
}

export function getSidePlayerNumbers(
  side: 'left' | 'right',
  leftDuo: boolean,
): { primary: number; secondary: number } {
  const primary = side === 'left' ? 1 : leftDuo ? 3 : 2;
  return { primary, secondary: primary + 1 };
}

export function formatSideSlotTag(
  side: 'left' | 'right',
  leftDuo: boolean,
  rightDuo: boolean,
): string {
  const { primary, secondary } = getSidePlayerNumbers(side, leftDuo);
  const isDuo = side === 'left' ? leftDuo : rightDuo;
  return isDuo ? `P${primary} / P${secondary}` : `P${primary}`;
}

export function resolveSidePartnerIdentity(
  partner: Schemas.ScoreboardPartner | undefined,
  players: Schemas.Players,
): { name: string; team: string; country: string } {
  if (!partner) return { name: '', team: '', country: '' };
  const record = partner.playerId ? players[partner.playerId] : undefined;
  return {
    name: partner.nameOverride.trim() || record?.gamertag?.trim() || '',
    team: partner.teamOverride.trim() || record?.team?.trim() || '',
    country: getBannerCountryCode(partner.countryOverride, record?.country),
  };
}
