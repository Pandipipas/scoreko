import { describe, expect, it } from 'vitest';
import { parseChallongeUrl, parseStartggUrl, safeExternalUrl } from '../tournament-url';

describe('tournament-url parsers', () => {
  it.each([
    [
      'https://www.start.gg/tournament/evo-2026/events',
      { slug: 'tournament/evo-2026', error: false },
    ],
    [
      'https://smash.gg/tournament/combo-breaker/details',
      { slug: 'tournament/combo-breaker', error: false },
    ],
    ['tournament/local-weekly', { slug: 'tournament/local-weekly', error: false }],
    ['https://example.com/tournament/foo', { slug: null, error: true }],
  ])('parseStartggUrl(%s)', (input, expected) => {
    expect(parseStartggUrl(input)).toEqual(expected);
  });

  it.each([
    ['https://challonge.com/my_bracket', { slug: 'my_bracket', error: false }],
    ['https://myorg.challonge.com/weekly_12', { slug: 'myorg-weekly_12', error: false }],
    ['https://www.challonge.com/open_cup', { slug: 'open_cup', error: false }],
    ['https://challonge.com/es/my_bracket', { slug: 'my_bracket', error: false }],
    [
      'https://challonge.com/zh_CN/tournaments/my_bracket?ref=1',
      { slug: 'my_bracket', error: false },
    ],
    [
      'https://myorg.challonge.com/es/weekly_12/standings',
      { slug: 'myorg-weekly_12', error: false },
    ],
    ['https://example.com/my_bracket', { slug: null, error: true }],
  ])('parseChallongeUrl(%s)', (input, expected) => {
    expect(parseChallongeUrl(input)).toEqual(expected);
  });

  it.each([
    ['https://www.start.gg/tournament/evo', 'https://www.start.gg/tournament/evo'],
    ['http://challonge.com/cup', 'http://challonge.com/cup'],
    ['javascript:alert(1)', null],
    ['file:///etc/passwd', null],
    ['data:text/html,<script>alert(1)</script>', null],
    ['not-a-url', null],
    ['', null],
    [null, null],
  ])('safeExternalUrl(%s)', (input, expected) => {
    expect(safeExternalUrl(input)).toBe(expected);
  });
});
