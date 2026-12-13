import { describe, expect, it } from 'vitest';
import {
  DEFAULT_BANNER_PALETTE,
  getSideMatchProgress,
  getBannerCountryCode,
  getBannerPalette,
} from '../scoreboard-banner';

describe('scoreboard-banner utilities', () => {
  const samplePacks = [
    { name: 'Tekken 8', palette: { start: '#EF4444', end: '#3B82F6' } },
    { name: 'Street Fighter 6', palette: { start: '  ', end: '#A855F7' } },
  ];

  it('resolves pack palette case-insensitively with per-channel defaults', () => {
    expect(getBannerPalette('', samplePacks)).toEqual(DEFAULT_BANNER_PALETTE);
    expect(getBannerPalette('Tekken 8', undefined)).toEqual(DEFAULT_BANNER_PALETTE);
    expect(getBannerPalette('Unknown Game', samplePacks)).toEqual(DEFAULT_BANNER_PALETTE);
    expect(getBannerPalette('  tekken 8 ', samplePacks)).toEqual({
      start: '#EF4444',
      end: '#3B82F6',
    });
    expect(getBannerPalette('Street Fighter 6', samplePacks)).toEqual({
      start: DEFAULT_BANNER_PALETTE.start,
      end: '#A855F7',
    });
  });

  it.each([
    [0, 0, 2, { isLeading: false, isMatchPoint: false, isSetWon: false, pips: [false, false] }],
    [1, 0, 2, { isLeading: true, isMatchPoint: true, isSetWon: false, pips: [true, false] }],
    [1, 1, 2, { isLeading: false, isMatchPoint: true, isSetWon: false, pips: [true, false] }],
    [2, 1, 2, { isLeading: true, isMatchPoint: false, isSetWon: true, pips: [true, true] }],
    [2, 1, 3, { isLeading: true, isMatchPoint: true, isSetWon: false, pips: [true, true, false] }],
    [
      2,
      3,
      3,
      { isLeading: false, isMatchPoint: false, isSetWon: false, pips: [true, true, false] },
    ],
    [3, 1, 0, { isLeading: true, isMatchPoint: false, isSetWon: false, pips: [] }],
  ])('getSideMatchProgress(%i, %i, targetWins=%i)', (score, opp, target, expected) => {
    expect(getSideMatchProgress(score, opp, target)).toEqual(expected);
  });

  it('prefers override country over player country and resolves names/codes', () => {
    expect(getBannerCountryCode('jp', 'ES')).toBe('JP');
    expect(getBannerCountryCode('', 'Spain')).toBe('ES');
    expect(getBannerCountryCode('invalid-country', 'France')).toBe('FR');
    expect(getBannerCountryCode('', '')).toBe('');
  });
});
