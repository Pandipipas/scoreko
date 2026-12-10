import { describe, expect, it } from 'vitest';
import { composeBracketRound, parseBracketRound, sanitizeTwitterHandle } from '../dashboard-panels';

describe('dashboard panel utilities', () => {
  it.each([
    ['', { bracketSide: '', stage: '', customText: '' }],
    ['Winners Semi-Finals', { bracketSide: 'Winners', stage: 'Semi-Finals', customText: '' }],
    ['Grand Final', { bracketSide: '', stage: 'Grand Final', customText: '' }],
    ['Top 8 Exhibition', { bracketSide: '', stage: '', customText: 'Top 8 Exhibition' }],
  ])('parseBracketRound(%j)', (input, expected) => {
    expect(parseBracketRound(input)).toEqual(expected);
  });

  it('composes bracket rounds and supports clearing to empty string', () => {
    expect(composeBracketRound('', '', '')).toBe('');
    expect(composeBracketRound('Losers', 'Round 2', '')).toBe('Losers Round 2');
    expect(composeBracketRound('', 'Grand Final', '')).toBe('Grand Final');
    expect(composeBracketRound('Winners', 'Pools', 'Money Match')).toBe('Money Match');
  });

  it('sanitizes Twitter handles after stripping leading @ and trimming whitespace', () => {
    expect(sanitizeTwitterHandle('  @123456789012345  ')).toBe('123456789012345');
    expect(sanitizeTwitterHandle('@@jchensor')).toBe('jchensor');
    expect(sanitizeTwitterHandle('@12345678901234567890')).toBe('123456789012345');
    expect(sanitizeTwitterHandle(null)).toBe('');
    expect(sanitizeTwitterHandle('')).toBe('');
  });
});
