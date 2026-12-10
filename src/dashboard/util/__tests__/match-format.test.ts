import { describe, expect, it } from 'vitest';
import {
  detectGrandFinalStage,
  getIncompleteScoreWarning,
  isTopFinalsRound,
  resolveMatchFormat,
  type MatchFormatPreference,
} from '../match-format';

describe('match-format helpers', () => {
  it.each([
    ['Grand Final', { isGrandFinal: true, isGrandFinalReset: false }],
    ['Grand Finals', { isGrandFinal: true, isGrandFinalReset: false }],
    ['Grand Final Reset', { isGrandFinal: true, isGrandFinalReset: true }],
    ['Winners Semi-Final', { isGrandFinal: false, isGrandFinalReset: false }],
  ])('detectGrandFinalStage(%j)', (round, expected) => {
    expect(detectGrandFinalStage(round)).toEqual(expected);
  });

  it('identifies Top Cut Finals rounds for Bo5 auto-detection', () => {
    expect(isTopFinalsRound('Winners Final')).toBe(true);
    expect(isTopFinalsRound('Losers Final')).toBe(true);
    expect(isTopFinalsRound('Grand Final')).toBe(true);
    expect(isTopFinalsRound('Grand Final Reset')).toBe(true);
    expect(isTopFinalsRound('Winners Quarter-Final')).toBe(false);
    expect(isTopFinalsRound('Losers Semi-Final')).toBe(false);
    expect(isTopFinalsRound('Winners Round 2')).toBe(false);
  });

  it.each<[string, MatchFormatPreference, Record<string, unknown>]>([
    [
      'Winners Round 1',
      'auto',
      { bestOf: 3, targetWins: 2, isGrandFinal: false, source: 'default' },
    ],
    [
      'Winners Final',
      'auto',
      { bestOf: 5, targetWins: 3, isTopCutFinal: true, source: 'bracket_rule' },
    ],
    [
      'Grand Final Reset',
      'auto',
      {
        bestOf: 5,
        targetWins: 3,
        isGrandFinal: true,
        isGrandFinalReset: true,
        source: 'bracket_rule',
      },
    ],
    ['Winners Round 1', 'bo5', { bestOf: 5, targetWins: 3, source: 'manual' }],
    ['Grand Final', 'bo3', { bestOf: 3, targetWins: 2, isGrandFinal: true, source: 'manual' }],
    ['Exhibition', 'bo9', { bestOf: 9, targetWins: 5, source: 'manual' }],
    ['Exhibition', 'bo13', { bestOf: 13, targetWins: 7, source: 'manual' }],
    ['Money Match', 'bo19', { bestOf: 19, targetWins: 10, source: 'manual' }],
  ])('resolveMatchFormat(%j, %j)', (fullRoundText, pref, expected) => {
    expect(resolveMatchFormat({ fullRoundText }, pref)).toMatchObject(expected);
  });

  it('warns on incomplete numeric scores and skips DQs, ties, and valid finishes', () => {
    const bo5 = resolveMatchFormat({ fullRoundText: 'Grand Final' }, 'auto');
    expect(getIncompleteScoreWarning(2, 1, bo5)).toEqual({
      expectedBestOf: 5,
      targetWins: 3,
      reportedScore: '2-1',
    });
    expect(getIncompleteScoreWarning(3, 1, bo5)).toBeNull();
    expect(getIncompleteScoreWarning(2, 2, bo5)).toBeNull();
    expect(getIncompleteScoreWarning('DQ', 0, bo5)).toBeNull();
    expect(getIncompleteScoreWarning(0, 0, bo5)).toBeNull();

    const bo3 = resolveMatchFormat({ fullRoundText: 'Pools Round 1' }, 'auto');
    expect(getIncompleteScoreWarning(1, 0, bo3)).toEqual({
      expectedBestOf: 3,
      targetWins: 2,
      reportedScore: '1-0',
    });
    expect(getIncompleteScoreWarning(2, 1, bo3)).toBeNull();

    const ft10 = resolveMatchFormat({ fullRoundText: 'Exhibition' }, 'bo19');
    expect(getIncompleteScoreWarning(8, 5, ft10)).toEqual({
      expectedBestOf: 19,
      targetWins: 10,
      reportedScore: '8-5',
    });
    expect(getIncompleteScoreWarning(10, 7, ft10)).toBeNull();
  });
});
