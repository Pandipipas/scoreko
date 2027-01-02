// @vitest-environment happy-dom
import { beforeEach, describe, expect, it } from 'vitest';
import { createPinia, setActivePinia } from 'pinia';
import { useScoreboardStore } from '../scoreboard';
import {
  CUSTOM_LEFT_PARTNER_ID,
  CUSTOM_LEFT_PLAYER_ID,
  CUSTOM_RIGHT_PARTNER_ID,
  CUSTOM_RIGHT_PLAYER_ID,
} from '../../composables/usePlayerSide';

describe('useScoreboardStore', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    localStorage.clear();
  });

  describe('score management', () => {
    it.each(['left', 'right'] as const)(
      'increments and decrements %s score within bounds [0, 99]',
      (side) => {
        const store = useScoreboardStore();
        const inc = () =>
          side === 'left' ? store.incrementLeftScore() : store.incrementRightScore();
        const dec = () =>
          side === 'left' ? store.decrementLeftScore() : store.decrementRightScore();
        const get = () => (side === 'left' ? store.leftScore : store.rightScore);
        const set = (v: number) => {
          if (side === 'left') store.leftScore = v;
          else store.rightScore = v;
        };

        inc();
        inc();
        expect(get()).toBe(2);

        dec();
        dec();
        dec();
        expect(get()).toBe(0);

        set(99);
        inc();
        expect(get()).toBe(99);
      },
    );

    it('updates scores via computed setters with rounding and clamping', () => {
      const store = useScoreboardStore();

      store.leftScore = 3.7;
      expect(store.leftScore).toBe(3);

      store.rightScore = 150;
      expect(store.rightScore).toBe(99);

      store.rightScore = -5;
      expect(store.rightScore).toBe(0);
    });
  });

  describe('player swapping', () => {
    it('swaps player IDs, names, teams, countries, characters, scores and bracket status', () => {
      const store = useScoreboardStore();

      store.setScoreboard({
        leftPlayerId: 'player-1',
        rightPlayerId: 'player-2',
        leftNameOverride: 'Knee',
        rightNameOverride: 'Arslan Ash',
        leftTeamOverride: 'ROX',
        rightTeamOverride: 'Twisted Minds',
        leftCountryOverride: 'KR',
        rightCountryOverride: 'PK',
        leftCharacter: 'Bryan',
        rightCharacter: 'Nina',
        leftScore: 2,
        rightScore: 1,
        round: 'Grand Finals',
        game: 'Tekken 8',
        leftBracketStatus: 'W',
        rightBracketStatus: 'L',
      });

      store.swapPlayers();

      expect(store.scoreboard.leftPlayerId).toBe('player-2');
      expect(store.scoreboard.rightPlayerId).toBe('player-1');
      expect(store.scoreboard.leftNameOverride).toBe('Arslan Ash');
      expect(store.scoreboard.rightNameOverride).toBe('Knee');
      expect(store.scoreboard.leftTeamOverride).toBe('Twisted Minds');
      expect(store.scoreboard.rightTeamOverride).toBe('ROX');
      expect(store.scoreboard.leftCountryOverride).toBe('PK');
      expect(store.scoreboard.rightCountryOverride).toBe('KR');
      expect(store.scoreboard.leftCharacter).toBe('Nina');
      expect(store.scoreboard.rightCharacter).toBe('Bryan');
      expect(store.scoreboard.leftScore).toBe(1);
      expect(store.scoreboard.rightScore).toBe(2);
      expect(store.scoreboard.leftBracketStatus).toBe('L');
      expect(store.scoreboard.rightBracketStatus).toBe('W');
      expect(store.scoreboard.round).toBe('Grand Finals');
      expect(store.scoreboard.game).toBe('Tekken 8');
    });

    it('correctly remaps custom player IDs when swapping', () => {
      const store = useScoreboardStore();

      store.setScoreboard({
        ...store.scoreboard,
        leftPlayerId: CUSTOM_LEFT_PLAYER_ID,
        rightPlayerId: 'regular-player',
      });

      store.swapPlayers();

      expect(store.scoreboard.leftPlayerId).toBe('regular-player');
      expect(store.scoreboard.rightPlayerId).toBe(CUSTOM_RIGHT_PLAYER_ID);

      store.swapPlayers();

      expect(store.scoreboard.leftPlayerId).toBe(CUSTOM_LEFT_PLAYER_ID);
      expect(store.scoreboard.rightPlayerId).toBe('regular-player');
    });
  });

  describe('reset and clears', () => {
    it('clears player data and scores while keeping round and game intact in clearAll', () => {
      const store = useScoreboardStore();

      store.setScoreboard({
        leftPlayerId: 'p1',
        rightPlayerId: 'p2',
        leftNameOverride: 'Player 1',
        rightNameOverride: 'Player 2',
        leftTeamOverride: 'T1',
        rightTeamOverride: 'T2',
        leftCountryOverride: 'US',
        rightCountryOverride: 'CA',
        leftCharacter: 'Mishima',
        rightCharacter: 'Kazama',
        leftScore: 3,
        rightScore: 2,
        round: 'Winners Finals',
        game: 'Tekken 8',
        leftBracketStatus: 'W',
        rightBracketStatus: 'L',
      });

      store.clearAll();

      expect(store.scoreboard.leftPlayerId).toBe('');
      expect(store.scoreboard.rightPlayerId).toBe('');
      expect(store.scoreboard.leftNameOverride).toBe('');
      expect(store.scoreboard.rightNameOverride).toBe('');
      expect(store.scoreboard.leftTeamOverride).toBe('');
      expect(store.scoreboard.rightTeamOverride).toBe('');
      expect(store.scoreboard.leftCountryOverride).toBe('');
      expect(store.scoreboard.rightCountryOverride).toBe('');
      expect(store.scoreboard.leftCharacter).toBe('');
      expect(store.scoreboard.rightCharacter).toBe('');
      expect(store.scoreboard.leftScore).toBe(0);
      expect(store.scoreboard.rightScore).toBe(0);
      expect(store.scoreboard.leftBracketStatus).toBe('');
      expect(store.scoreboard.rightBracketStatus).toBe('');
      expect(store.scoreboard.round).toBe('Winners Finals');
      expect(store.scoreboard.game).toBe('Tekken 8');
    });

    it('handles grand finals advantage toggle and bracket status reset', () => {
      const store = useScoreboardStore();

      store.setGrandFinalsAdvantage('left');
      expect(store.scoreboard.leftBracketStatus).toBe('W');
      expect(store.scoreboard.rightBracketStatus).toBe('L');

      store.setGrandFinalsAdvantage('left');
      expect(store.scoreboard.leftBracketStatus).toBe('');
      expect(store.scoreboard.rightBracketStatus).toBe('');

      store.setGrandFinalsAdvantage('right');
      expect(store.scoreboard.leftBracketStatus).toBe('L');
      expect(store.scoreboard.rightBracketStatus).toBe('W');

      store.clearBracketStatus();
      expect(store.scoreboard.leftBracketStatus).toBe('');
      expect(store.scoreboard.rightBracketStatus).toBe('');
    });

    it('resets scores without clearing players or round metadata', () => {
      const store = useScoreboardStore();

      store.updatePlayerField('left', 'NameOverride', 'Daigo');
      store.updatePlayerField('right', 'NameOverride', 'Tokido');
      store.updateRound('Winners Finals');
      store.incrementLeftScore();
      store.incrementRightScore();
      store.incrementRightScore();

      store.resetScores();

      expect(store.scoreboard.leftScore).toBe(0);
      expect(store.scoreboard.rightScore).toBe(0);
      expect(store.scoreboard.leftNameOverride).toBe('Daigo');
      expect(store.scoreboard.rightNameOverride).toBe('Tokido');
      expect(store.scoreboard.round).toBe('Winners Finals');
    });

    it('prepares Grand Final Reset with 0-0 scores, round name, and [L] status on both sides', () => {
      const store = useScoreboardStore();

      store.updatePlayerField('left', 'NameOverride', 'WinnerSide');
      store.updatePlayerField('right', 'NameOverride', 'LoserSide');
      store.setGrandFinalsAdvantage('left');
      store.incrementLeftScore();
      store.incrementRightScore();
      store.incrementRightScore();
      store.incrementRightScore();

      store.prepareGrandFinalReset();

      expect(store.scoreboard.leftScore).toBe(0);
      expect(store.scoreboard.rightScore).toBe(0);
      expect(store.scoreboard.round).toBe('Grand Final Reset');
      expect(store.scoreboard.leftBracketStatus).toBe('L');
      expect(store.scoreboard.rightBracketStatus).toBe('L');
      expect(store.scoreboard.leftNameOverride).toBe('WinnerSide');
      expect(store.scoreboard.rightNameOverride).toBe('LoserSide');
    });

    it('clears only the targeted side without affecting the opponent or round/game metadata', () => {
      const store = useScoreboardStore();

      store.setScoreboard({
        leftPlayerId: 'p1',
        rightPlayerId: 'p2',
        leftNameOverride: 'Daigo',
        rightNameOverride: 'Tokido',
        leftTeamOverride: 'BST',
        rightTeamOverride: 'RC',
        leftCountryOverride: 'JP',
        rightCountryOverride: 'JP',
        leftCharacter: 'ryu',
        rightCharacter: 'akuma',
        leftScore: 2,
        rightScore: 1,
        round: 'Grand Final',
        game: 'Street Fighter 6',
        leftBracketStatus: 'W',
        rightBracketStatus: 'L',
      });

      store.clearSide('left');

      expect(store.scoreboard.leftPlayerId).toBe('');
      expect(store.scoreboard.leftNameOverride).toBe('');
      expect(store.scoreboard.leftTeamOverride).toBe('');
      expect(store.scoreboard.leftCountryOverride).toBe('');
      expect(store.scoreboard.leftCharacter).toBe('');
      expect(store.scoreboard.leftScore).toBe(0);
      expect(store.scoreboard.leftBracketStatus).toBe('');

      expect(store.scoreboard.rightPlayerId).toBe('p2');
      expect(store.scoreboard.rightNameOverride).toBe('Tokido');
      expect(store.scoreboard.rightScore).toBe(1);
      expect(store.scoreboard.rightBracketStatus).toBe('L');
      expect(store.scoreboard.round).toBe('Grand Final');
      expect(store.scoreboard.game).toBe('Street Fighter 6');
    });
  });

  describe('assists, tag teams, and duo mode', () => {
    it('updates secondary tag characters, assists, and partner fields', () => {
      const store = useScoreboardStore();

      store.updateCharacterAt('left', 0, 'ahri');
      store.updateCharacterAt('left', 1, 'ekko');
      store.updateAssist('left', 'kung-lao');
      store.setSideDuoEnabled('left', true);
      store.updatePartnerField('left', 'playerId', 'partner-1');
      store.updatePartnerField('left', 'nameOverride', 'Dekillsage');
      store.updatePartnerField('left', 'teamOverride', 'FLY');
      store.updatePartnerField('left', 'countryOverride', 'US');

      expect(store.scoreboard.leftCharacter).toBe('ahri');
      expect(store.scoreboard.leftSecondaryCharacters).toEqual(['ekko']);
      expect(store.scoreboard.leftAssist).toBe('kung-lao');
      expect(store.scoreboard.leftDuoEnabled).toBe(true);
      expect(store.scoreboard.leftPartner).toEqual({
        playerId: 'partner-1',
        nameOverride: 'Dekillsage',
        teamOverride: 'FLY',
        countryOverride: 'US',
      });
    });

    it('swaps asymmetric 1v2 duo sides, tag characters, assists, and custom partner IDs', () => {
      const store = useScoreboardStore();

      store.setScoreboard({
        leftPlayerId: CUSTOM_LEFT_PLAYER_ID,
        rightPlayerId: 'solo-player',
        leftNameOverride: 'SonicFox',
        rightNameOverride: 'Wawa',
        leftCharacter: 'ahri',
        rightCharacter: 'darius',
        leftSecondaryCharacters: ['ekko'],
        rightSecondaryCharacters: ['yasuo'],
        leftAssist: 'sub-zero',
        rightAssist: 'ferra',
        leftDuoEnabled: true,
        rightDuoEnabled: false,
        leftPartner: {
          playerId: CUSTOM_LEFT_PARTNER_ID,
          nameOverride: 'Dekillsage',
          teamOverride: 'FLY',
          countryOverride: 'US',
        },
        rightPartner: {
          playerId: '',
          nameOverride: '',
          teamOverride: '',
          countryOverride: '',
        },
        leftScore: 2,
        rightScore: 1,
        game: '2XKO',
      });

      store.swapPlayers();

      expect(store.scoreboard.leftDuoEnabled).toBe(false);
      expect(store.scoreboard.rightDuoEnabled).toBe(true);
      expect(store.scoreboard.leftCharacter).toBe('darius');
      expect(store.scoreboard.rightCharacter).toBe('ahri');
      expect(store.scoreboard.leftSecondaryCharacters).toEqual(['yasuo']);
      expect(store.scoreboard.rightSecondaryCharacters).toEqual(['ekko']);
      expect(store.scoreboard.leftAssist).toBe('ferra');
      expect(store.scoreboard.rightAssist).toBe('sub-zero');
      expect(store.scoreboard.rightPartner).toEqual({
        playerId: CUSTOM_RIGHT_PARTNER_ID,
        nameOverride: 'Dekillsage',
        teamOverride: 'FLY',
        countryOverride: 'US',
      });
    });

    it('swaps slot order within a side for both tag 1P and duo 2P', () => {
      const store = useScoreboardStore();

      store.setScoreboard({
        leftPlayerId: 'p1a',
        leftNameOverride: 'Alpha',
        leftCharacter: 'ahri',
        leftSecondaryCharacters: ['ekko'],
        leftDuoEnabled: false,
      });

      store.swapSideSlots('left');
      expect(store.scoreboard.leftCharacter).toBe('ekko');
      expect(store.scoreboard.leftSecondaryCharacters).toEqual(['ahri']);
      expect(store.scoreboard.leftPlayerId).toBe('p1a');

      store.setScoreboard({
        leftPlayerId: 'p1a',
        leftNameOverride: 'Alpha',
        leftCharacter: 'ahri',
        leftSecondaryCharacters: ['ekko'],
        leftDuoEnabled: true,
        leftPartner: {
          playerId: CUSTOM_LEFT_PARTNER_ID,
          nameOverride: 'Beta',
          teamOverride: 'T2',
          countryOverride: 'ES',
        },
      });

      store.swapSideSlots('left');

      expect(store.scoreboard.leftCharacter).toBe('ekko');
      expect(store.scoreboard.leftSecondaryCharacters).toEqual(['ahri']);
      expect(store.scoreboard.leftPlayerId).toBe(CUSTOM_LEFT_PLAYER_ID);
      expect(store.scoreboard.leftNameOverride).toBe('Beta');
      expect(store.scoreboard.leftPartner.playerId).toBe('p1a');
      expect(store.scoreboard.leftPartner.nameOverride).toBe('Alpha');
    });

    it('normalizes partial or malformed payloads and clamps updateCharacterAt bounds', () => {
      const store = useScoreboardStore();

      store.setScoreboard({
        leftSecondaryCharacters: ['a', 123, 'b', 'c', 'overflow'] as unknown as string[],
        rightSecondaryCharacters: 'not-an-array' as unknown as string[],
        leftPartner: null as unknown as typeof store.scoreboard.leftPartner,
        rightPartner: {
          playerId: 'p2',
          nameOverride: 42,
        } as unknown as typeof store.scoreboard.rightPartner,
      });

      expect(store.scoreboard.leftSecondaryCharacters).toEqual(['a', '', 'b']);
      expect(store.scoreboard.rightSecondaryCharacters).toEqual([]);
      expect(store.scoreboard.leftPartner).toEqual({
        playerId: '',
        nameOverride: '',
        teamOverride: '',
        countryOverride: '',
      });
      expect(store.scoreboard.rightPartner).toEqual({
        playerId: 'p2',
        nameOverride: '',
        teamOverride: '',
        countryOverride: '',
      });

      store.updateCharacterAt('right', 2, 'vegeta');
      expect(store.scoreboard.rightSecondaryCharacters).toEqual(['', 'vegeta']);
      store.updateCharacterAt('right', 4, 'ignored');
      expect(store.scoreboard.rightSecondaryCharacters).toEqual(['', 'vegeta']);
    });

    it('clears partner, tag characters, and assists while keeping duo toggle active', () => {
      const store = useScoreboardStore();

      store.setScoreboard({
        leftPlayerId: 'p1',
        leftCharacter: 'ahri',
        leftSecondaryCharacters: ['ekko'],
        leftAssist: 'sub-zero',
        leftDuoEnabled: true,
        leftPartner: {
          playerId: 'p2',
          nameOverride: 'Partner',
          teamOverride: 'T1',
          countryOverride: 'FR',
        },
      });

      store.clearSide('left');

      expect(store.scoreboard.leftCharacter).toBe('');
      expect(store.scoreboard.leftSecondaryCharacters).toEqual([]);
      expect(store.scoreboard.leftAssist).toBe('');
      expect(store.scoreboard.leftPartner.playerId).toBe('');
      expect(store.scoreboard.leftDuoEnabled).toBe(true);
    });

    it('rotates 3v3 tag characters when swapSideSlots is called in solo mode', () => {
      const store = useScoreboardStore();

      store.setScoreboard({
        leftCharacter: 'goku',
        leftSecondaryCharacters: ['vegeta', 'gohan'],
        leftDuoEnabled: false,
      });

      store.swapSideSlots('left');
      expect(store.scoreboard.leftCharacter).toBe('vegeta');
      expect(store.scoreboard.leftSecondaryCharacters).toEqual(['gohan', 'goku']);

      store.swapSideSlots('left');
      expect(store.scoreboard.leftCharacter).toBe('gohan');
      expect(store.scoreboard.leftSecondaryCharacters).toEqual(['goku', 'vegeta']);
    });
  });
});
