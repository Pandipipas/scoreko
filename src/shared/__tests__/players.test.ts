import { describe, expect, it } from 'vitest';
import {
  computeMergedPlayerPreview,
  detectDuplicatePlayerGroups,
  normalizeSocialHandle,
  parseChallongeInput,
  parsePlayersBackupFile,
  parsePlayersCsv,
  parseStartggInput,
  serializePlayersToCsv,
  type PlayerRowRecord,
} from '../players';

const makeRow = (id: string, overrides: Partial<PlayerRowRecord> = {}): PlayerRowRecord => ({
  id,
  gamertag: 'Player',
  name: '',
  team: '',
  country: '',
  twitter: '',
  twitch: '',
  avatarUrl: '',
  startggId: '',
  challongeId: '',
  ...overrides,
});

describe('players', () => {
  it('normalizes Twitter/X and Twitch handles from URLs and @ prefixes', () => {
    expect(normalizeSocialHandle('https://x.com/DaigoUmehara?s=20', 'twitter')).toBe(
      'DaigoUmehara',
    );
    expect(normalizeSocialHandle('https://twitter.com/@Tokido', 'twitter')).toBe('Tokido');
    expect(normalizeSocialHandle('  @@MenaRD  ', 'twitter')).toBe('MenaRD');
    expect(normalizeSocialHandle('https://www.twitch.tv/punkdagod/videos', 'twitch')).toBe(
      'punkdagod',
    );
    expect(normalizeSocialHandle('@maximilian_dood', 'twitch')).toBe('maximilian_dood');
  });

  it('parses manual start.gg and Challonge profile URLs, slugs, and IDs', () => {
    expect(parseStartggInput('https://www.start.gg/user/abc12345/details')).toBe('user/abc12345');
    expect(parseStartggInput('user/abc12345')).toBe('user/abc12345');
    expect(parseStartggInput('abc12345')).toBe('user/abc12345');
    expect(parseStartggInput('987654')).toBe('987654');

    expect(parseChallongeInput('https://challonge.com/users/eipols')).toBe('eipols');
    expect(parseChallongeInput('https://challonge.com/es/users/eipols?tab=tournaments')).toBe(
      'eipols',
    );
    expect(parseChallongeInput('@eipols')).toBe('eipols');
    expect(parseChallongeInput('123456')).toBe('123456');
  });

  it('roundtrips CSV with empty fields, embedded commas, and escaped quotes without column shifting', () => {
    const rows: PlayerRowRecord[] = [
      makeRow('p1', {
        gamertag: 'Ryu, "The" Wanderer',
        country: 'JP',
        twitter: 'ryu_sf',
        startggId: '101',
      }),
      makeRow('p2', {
        gamertag: 'MenaRD',
        name: 'Saul Leonardo',
        team: 'Bandits, Inc.',
        country: 'DO',
        twitch: 'menard',
        challongeId: '202',
      }),
    ];

    const parsed = parsePlayersBackupFile(serializePlayersToCsv(rows), 'players_export.csv');
    expect(parsed.format).toBe('csv');
    expect(parsed.invalidRows).toBe(0);
    expect(parsed.players.p1).toMatchObject({
      gamertag: 'Ryu, "The" Wanderer',
      country: 'JP',
      twitter: 'ryu_sf',
      startggId: '101',
    });
    expect(parsed.players.p2).toMatchObject({
      gamertag: 'MenaRD',
      team: 'Bandits, Inc.',
      twitch: 'menard',
      challongeId: '202',
    });
  });

  it('generates distinct IDs when importing CSV without an ID column even with duplicate gamertags', () => {
    const csv = ['Gamertag,Team,Country', 'Alex,TeamA,US', 'Alex,TeamB,JP'].join('\n');

    const parsed = parsePlayersCsv(csv);
    const entries = Object.entries(parsed.players);

    expect(parsed.invalidRows).toBe(0);
    expect(entries).toHaveLength(2);
    expect(entries[0]![0]).not.toBe('Alex');
    expect(entries[1]![0]).not.toBe('Alex');
    expect(entries[0]![0]).not.toBe(entries[1]![0]);
    expect(
      entries.map(([, p]) => ({ gamertag: p.gamertag, team: p.team, country: p.country })),
    ).toEqual([
      { gamertag: 'Alex', team: 'TeamA', country: 'US' },
      { gamertag: 'Alex', team: 'TeamB', country: 'JP' },
    ]);
  });

  it('rejects empty CSV files, missing Gamertag headers, and malformed JSON backups', () => {
    expect(() => parsePlayersCsv('Gamertag,Team')).toThrow(
      'CSV file does not contain any player rows',
    );
    expect(() => parsePlayersCsv('Name,Team\nRyu,SF')).toThrow(
      'CSV header must include a Gamertag column',
    );
    expect(() => parsePlayersBackupFile('[{"gamertag":"Ryu"}]', 'bad.json')).toThrow();
    expect(() => parsePlayersBackupFile('"hello"', 'bad.json')).toThrow();
  });

  it('detects duplicate groups and prioritizes permanent + most complete candidate as primary', () => {
    const rows = [
      makeRow('temp-1', { gamertag: 'FAV | Ryukichi', team: 'FAV', country: 'JP' }),
      makeRow('perm-1', { gamertag: 'Ryukichi', country: 'JP', twitter: 'ryukichi' }),
      makeRow('unique-1', { gamertag: 'Tokido' }),
    ];

    const groups = detectDuplicatePlayerGroups(rows, (id) => id === 'temp-1');
    expect(groups).toHaveLength(1);
    expect(groups[0]!.normalizedTag).toBe('ryukichi');
    expect(groups[0]!.suggestedPrimaryId).toBe('perm-1');

    const preview = computeMergedPlayerPreview(rows[1]!, [rows[0]!]);
    expect(preview).toMatchObject({
      gamertag: 'Ryukichi',
      team: 'FAV',
      twitter: 'ryukichi',
    });
  });
});
