// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createPinia, setActivePinia } from 'pinia';
import { useBracketStore, formatReportHistoryScore } from '../bracket';
import { areChallongeEditFormsEqual, buildChallongeEditForm } from '../bracket/challonge-actions';
import { appBridge } from '@/bridge/client';
import { LS_KEYS } from '@/shared/constants';
import type { BracketSet } from '@/types';

vi.mock('../../composables/useNotify', () => ({
  useNotify: () => ({
    notifySuccess: vi.fn(),
    notifyError: vi.fn(),
    notifyInfo: vi.fn(),
    notifyWarning: vi.fn(),
  }),
}));

const sampleMatch: BracketSet = {
  id: 'set-1',
  fullRoundText: 'Winners Semis',
  round: 2,
  player1: { id: 'p1', gamertag: 'PlayerOne' },
  player2: { id: 'p2', gamertag: 'PlayerTwo' },
  state: 'pending',
};

describe('useBracketStore TO live workflow', () => {
  let sendMessageMock: ReturnType<typeof vi.spyOn>;

  beforeEach(() => {
    setActivePinia(createPinia());
    localStorage.clear();
    sendMessageMock = vi.spyOn(appBridge, 'sendMessage').mockResolvedValue([]);
    useBracketStore().detachTournament();
  });

  afterEach(() => {
    sendMessageMock.mockRestore();
  });

  it('resolves activeMatch from loaded matches first and falls back to activeMatchSnapshot', () => {
    const store = useBracketStore();
    const queueOnlyMatch: BracketSet = { ...sampleMatch, id: 'queue-only-1' };

    store.setActiveMatch(queueOnlyMatch);
    expect(store.activeMatchId).toBe('queue-only-1');
    expect(store.activeMatch?.id).toBe('queue-only-1');

    store.matches = [{ ...queueOnlyMatch, state: 'in_progress' }];
    expect(store.activeMatch?.state).toBe('in_progress');

    store.setActiveMatch(null);
    expect(store.activeMatchId).toBeNull();
    expect(store.activeMatch).toBeNull();
    expect(store.activeMatchSnapshot).toBeNull();
  });

  it('updates local match scores and state on reportMatch and triggers stream queue refresh for start.gg', async () => {
    const store = useBracketStore();
    store.provider = 'startgg';
    store.startggTournamentSlug = 'tournament/test';
    store.matches = [
      {
        ...sampleMatch,
        player1: { ...sampleMatch.player1! },
        player2: { ...sampleMatch.player2! },
      },
    ];

    await store.reportMatch('p1', '3-2', 'set-1');

    expect(store.matches[0]?.state).toBe('completed');
    expect(store.matches[0]?.winnerId).toBe('p1');
    expect(store.matches[0]?.player1?.score).toBe(3);
    expect(store.matches[0]?.player2?.score).toBe(2);
    expect(sendMessageMock).toHaveBeenCalledWith('startgg:reportSet', {
      setId: 'set-1',
      winnerId: 'p1',
      scoresCsv: '3-2',
    });
    expect(sendMessageMock).toHaveBeenCalledWith('startgg:fetchStreamQueue', {
      slug: 'tournament/test',
    });
  });

  it('handles silent markMatchInProgress failures gracefully without setting global error', async () => {
    const store = useBracketStore();
    store.provider = 'startgg';
    store.matches = [{ ...sampleMatch }];
    sendMessageMock.mockRejectedValueOnce(new Error('Network error'));

    await expect(store.markMatchInProgress('set-1', { silent: true })).resolves.toBeUndefined();
    expect(store.error).toBeNull();
    expect(store.loading).toBe(false);
  });

  it('runs background auto-sync only when enabled, attached, and tab is visible', async () => {
    const store = useBracketStore();
    store.provider = 'startgg';
    store.startggTournamentSlug = 'tournament/test';
    store.startggGroupId = 'group-1';
    store.attachTournament();
    await Promise.resolve();
    sendMessageMock.mockClear();

    await store.runBackgroundSyncTick();
    expect(sendMessageMock).not.toHaveBeenCalledWith('startgg:fetchSets', expect.anything());
    expect(sendMessageMock).not.toHaveBeenCalledWith('startgg:fetchStreamQueue', expect.anything());

    store.autoSyncEnabled = true;
    const hiddenSpy = vi.spyOn(document, 'hidden', 'get').mockReturnValue(true);
    await store.runBackgroundSyncTick();
    expect(sendMessageMock).not.toHaveBeenCalledWith('startgg:fetchSets', expect.anything());
    expect(sendMessageMock).not.toHaveBeenCalledWith('startgg:fetchStreamQueue', expect.anything());

    hiddenSpy.mockReturnValue(false);
    await store.runBackgroundSyncTick();
    expect(sendMessageMock).toHaveBeenCalledWith('startgg:fetchSets', { phaseGroupId: 'group-1' });
    expect(sendMessageMock).toHaveBeenCalledWith('startgg:fetchStreamQueue', {
      slug: 'tournament/test',
    });
    hiddenSpy.mockRestore();
  });

  it('tracks activeMatchStartedAt when setting and clearing the active match', () => {
    const store = useBracketStore();
    expect(store.activeMatchStartedAt).toBeNull();

    store.setActiveMatch(sampleMatch);
    const startedAt = store.activeMatchStartedAt;
    expect(startedAt).toBeTypeOf('number');
    expect(localStorage.getItem(LS_KEYS.ACTIVE_MATCH_STARTED_AT)).toBe(String(startedAt));

    store.setActiveMatch({ ...sampleMatch });
    expect(store.activeMatchStartedAt).toBe(startedAt);

    store.setActiveMatch(null);
    expect(store.activeMatchStartedAt).toBeNull();
    expect(localStorage.getItem(LS_KEYS.ACTIVE_MATCH_STARTED_AT)).toBeNull();
  });

  it('detects new playable and stream queue sets only after initial baseline sync', async () => {
    const store = useBracketStore();
    store.provider = 'startgg';
    store.startggTournamentSlug = 'tournament/test';
    store.startggGroupId = 'group-1';
    store.autoSyncEnabled = true;
    store.attachTournament();
    await Promise.resolve();

    const m1: BracketSet = { ...sampleMatch, id: 'm1' };
    const m2: BracketSet = { ...sampleMatch, id: 'm2' };

    sendMessageMock.mockImplementation(async (channel: string) => {
      if (channel === 'startgg:fetchSets') return [m1];
      if (channel === 'startgg:fetchStreamQueue') return [];
      return [];
    });

    await store.runBackgroundSyncTick();
    expect(store.newPlayableMatchIds).toEqual([]);
    expect(store.newStreamQueueSetIds).toEqual([]);

    sendMessageMock.mockImplementation(async (channel: string) => {
      if (channel === 'startgg:fetchSets') return [m1, m2];
      if (channel === 'startgg:fetchStreamQueue') {
        return [
          {
            stream: { id: 's1', streamName: 'MainStream', streamSource: 'TWITCH' },
            sets: [
              {
                id: 'm2',
                fullRoundText: 'Winners Semis',
                identifier: 'A1',
                event: { id: 'e1', name: 'SF6' },
                player1: m2.player1,
                player2: m2.player2,
              },
            ],
          },
        ];
      }
      return [];
    });

    await store.runBackgroundSyncTick();
    expect(store.newPlayableMatchIds).toEqual(['m2']);
    expect(store.newStreamQueueSetIds).toEqual(['m2']);

    store.markQueueUpdatesSeen('all');
    expect(store.newPlayableMatchIds).toEqual([]);
    expect(store.newStreamQueueSetIds).toEqual([]);
  });

  it('records reportHistory, allows editing score, and undoes via resetMatch', async () => {
    const store = useBracketStore();
    store.provider = 'startgg';
    store.startggTournamentSlug = 'tournament/test';
    store.matches = [
      {
        ...sampleMatch,
        player1: { ...sampleMatch.player1! },
        player2: { ...sampleMatch.player2! },
      },
    ];

    await store.reportMatch('p1', '2-1', 'set-1');
    expect(store.reportHistory).toHaveLength(1);
    const entry = store.reportHistory[0]!;
    expect(entry.winnerId).toBe('p1');
    expect(entry.scoresCsv).toBe('2-1');

    await store.editReportHistoryEntry(entry.id, 'p2', '1-2');
    expect(store.reportHistory).toHaveLength(1);
    expect(store.reportHistory[0]?.winnerId).toBe('p2');
    expect(store.reportHistory[0]?.scoresCsv).toBe('1-2');

    const reopened = await store.undoReportHistoryEntry(store.reportHistory[0]!.id);
    expect(reopened?.id).toBe('set-1');
    expect(store.reportHistory).toHaveLength(0);
    expect(sendMessageMock).toHaveBeenCalledWith('startgg:resetSet', { setId: 'set-1' });
  });

  it('stores manual station assignments locally when no remote tournament is attached', async () => {
    const store = useBracketStore();
    store.matches = [{ ...sampleMatch, id: 'm1', stationName: 'Station 2' }];

    expect(store.getMatchStationAndStream(store.matches[0]!).stationName).toBe('Station 2');

    await store.setMatchStation('m1', 'Setup 1');
    expect(store.stationAssignments.m1).toBe('Setup 1');
    expect(store.getMatchStationAndStream(store.matches[0]!).stationName).toBe('Setup 1');
    expect(store.availableStationFilters).toContain('Setup 1');

    await store.setMatchStation('m1', null);
    expect(store.getMatchStationAndStream(store.matches[0]!).stationName).toBe('Station 2');
  });

  it('syncs station creation and assignment with Challonge remotely', async () => {
    sendMessageMock.mockImplementation(async (method: string) => {
      if (method === 'challonge:assignStation') {
        return [{ id: 'st-10', name: 'Setup 1', matchId: 'm1' }];
      }
      if (method === 'challonge:fetchMatches') {
        return [{ ...sampleMatch, id: 'm1', stationName: 'Setup 1' }];
      }
      return [];
    });

    const store = useBracketStore();
    store.provider = 'challonge';
    store.challongeTournamentSlug = 'local-weekly';
    store.matches = [{ ...sampleMatch, id: 'm1' }];

    await store.setMatchStation('m1', 'Setup 1');
    expect(sendMessageMock).toHaveBeenCalledWith('challonge:assignStation', {
      slug: 'local-weekly',
      matchId: 'm1',
      stationName: 'Setup 1',
    });
    expect(store.getMatchStationAndStream(store.matches[0]!).stationName).toBe('Setup 1');
    expect(store.stationAssignments.m1).toBeUndefined();

    sendMessageMock.mockImplementation(async (method: string) => {
      if (method === 'challonge:assignStation') {
        return [{ id: 'st-10', name: 'Setup 1' }];
      }
      return [];
    });
    await store.setMatchStation('m1', null);
    expect(sendMessageMock).toHaveBeenCalledWith('challonge:assignStation', {
      slug: 'local-weekly',
      matchId: 'm1',
      stationName: null,
    });
    expect(store.getMatchStationAndStream(store.matches[0]!).stationName).toBeUndefined();
  });

  it('assigns matching start.gg stations remotely and falls back locally for unknown names', async () => {
    sendMessageMock.mockImplementation(async (method: string) => {
      if (method === 'startgg:fetchStations') {
        return [
          { id: 'sg-st-1', name: 'Station 1', number: 1 },
          { id: 'sg-st-2', name: 'Station 2', number: 2 },
        ];
      }
      if (method === 'startgg:assignStation') {
        return { success: true, stationName: 'Station 2' };
      }
      return [];
    });

    const store = useBracketStore();
    store.provider = 'startgg';
    store.startggTournamentSlug = 'tournament/evo';
    store.startggGroupId = 'grp-1';
    store.matches = [{ ...sampleMatch, id: 'set-1' }];

    await store.setMatchStation('set-1', '2');
    expect(sendMessageMock).toHaveBeenCalledWith('startgg:fetchStations', {
      slug: 'tournament/evo',
    });
    expect(sendMessageMock).toHaveBeenCalledWith('startgg:assignStation', {
      setId: 'set-1',
      stationId: 'sg-st-2',
    });
    expect(store.getMatchStationAndStream(store.matches[0]!).stationName).toBe('Station 2');
    expect(store.stationMenuPresets).toEqual(['Station 1', 'Station 2']);

    await store.setMatchStation('set-1', 'Custom VIP');
    expect(store.stationAssignments['set-1']).toBe('Custom VIP');
    expect(store.getMatchStationAndStream(store.matches[0]!).stationName).toBe('Custom VIP');
  });

  it('persists match format overrides per tournament/event and resolves Grand Finals format', () => {
    const store = useBracketStore();
    store.provider = 'startgg';
    store.startggTournamentSlug = 'evo-2026';
    store.startggEventId = 'ev-sf6';

    store.setActiveMatch({ ...sampleMatch, fullRoundText: 'Grand Final' });
    expect(store.matchFormatPreference).toBe('auto');
    expect(store.activeMatchFormat.bestOf).toBe(5);
    expect(store.activeMatchFormat.isGrandFinal).toBe(true);

    store.setTournamentMatchFormat('bo3');
    expect(store.matchFormatPreference).toBe('bo3');
    expect(store.activeMatchFormat.bestOf).toBe(3);

    store.setTournamentMatchFormat('bo9');
    expect(store.activeMatchFormat.targetWins).toBe(5);
    store.setTournamentMatchFormat('bo13');
    expect(store.activeMatchFormat.targetWins).toBe(7);
    store.setTournamentMatchFormat('bo19');
    expect(store.activeMatchFormat.targetWins).toBe(10);
    store.setTournamentMatchFormat('auto');
    expect(store.matchFormatPreference).toBe('auto');
  });

  it('saves favorite/recent tournaments and supports quick event & tournament switching', async () => {
    const store = useBracketStore();
    store.provider = 'startgg';
    store.startggTournamentSlug = 'major-one';
    store.events = [
      { id: 'ev-1', name: 'Street Fighter 6' },
      { id: 'ev-2', name: 'Tekken 8' },
    ];
    store.startggEventId = 'ev-1';
    store.startggPhaseId = 'ph-1';
    store.startggGroupId = 'gr-1';
    store.attachTournament('Major One');

    expect(store.savedTournaments).toHaveLength(1);
    expect(store.savedTournaments[0]).toMatchObject({
      key: 'startgg:major-one',
      name: 'Major One',
      startggEventName: 'Street Fighter 6',
      isFavorite: false,
    });

    store.toggleFavoriteTournament('startgg:major-one');
    expect(store.savedTournaments[0]?.isFavorite).toBe(true);

    sendMessageMock.mockImplementation(async (channel: string, params: Record<string, unknown>) => {
      if (channel === 'startgg:fetchPhases' && params.eventId === 'ev-2') {
        return [{ id: 'ph-2', name: 'Pools' }];
      }
      if (channel === 'startgg:fetchGroups' && params.phaseId === 'ph-2') {
        return [{ id: 'gr-2', name: 'A1' }];
      }
      if (channel === 'startgg:fetchSets' && params.phaseGroupId === 'gr-2') {
        return [{ ...sampleMatch, id: 't8-set-1' }];
      }
      if (channel === 'challonge:fetchMatches' && params.slug === 'side-bracket') {
        return [{ ...sampleMatch, id: 'ch-set-1' }];
      }
      return [];
    });

    await store.switchStartggEvent('ev-2');
    expect(store.attached.startggEventId).toBe('ev-2');
    expect(store.attached.startggGroupId).toBe('gr-2');
    expect(store.matches.map((m) => m.id)).toEqual(['t8-set-1']);
    expect(store.savedTournaments[0]?.startggEventName).toBe('Tekken 8');

    await store.quickSwitchTournament({
      key: 'challonge:side-bracket',
      provider: 'challonge',
      slug: 'side-bracket',
      name: 'Side Bracket',
      isFavorite: false,
      lastUsedAt: Date.now(),
    });
    expect(store.attached.provider).toBe('challonge');
    expect(store.attached.tournamentSlug).toBe('side-bracket');
    expect(store.matches.map((m) => m.id)).toEqual(['ch-set-1']);
    expect(store.savedTournaments).toHaveLength(2);
  });

  it('supports start.gg DQ reporting, markMatchCalled, assignMatchStream, and phase seeding updates', async () => {
    const store = useBracketStore();
    store.provider = 'startgg';
    store.startggTournamentSlug = 'tournament/evo';
    store.matches = [{ ...sampleMatch, id: 'set-99', state: 'pending' }];

    sendMessageMock.mockImplementation(async (channel: string) => {
      if (channel === 'startgg:assignStream') {
        return { success: true, streamName: 'MainTwitch' };
      }
      if (channel === 'startgg:fetchPhaseSeeds') {
        return [
          { seedId: 's1', seedNum: 1, entrantId: 'e1', entrantName: 'P1', gamertag: 'P1' },
          { seedId: 's2', seedNum: 2, entrantId: 'e2', entrantName: 'P2', gamertag: 'P2' },
        ];
      }
      return { success: true };
    });

    await store.markMatchCalled('set-99');
    expect(store.matches[0]?.state).toBe('called');
    expect(sendMessageMock).toHaveBeenCalledWith('startgg:markSetCalled', { setId: 'set-99' });

    await store.assignMatchStream('set-99', 'stream-1');
    expect(store.matches[0]?.streamName).toBe('MainTwitch');
    expect(sendMessageMock).toHaveBeenCalledWith('startgg:assignStream', {
      setId: 'set-99',
      streamId: 'stream-1',
    });

    await store.reportMatch('p1', '0-0', 'set-99', { isDq: true });
    expect(sendMessageMock).toHaveBeenCalledWith('startgg:reportSet', {
      setId: 'set-99',
      winnerId: 'p1',
      scoresCsv: '0-0',
      isDq: true,
    });

    await store.updateStartggPhaseSeeding('phase-1', [
      { seedId: 's2', seedNum: 1 },
      { seedId: 's1', seedNum: 2 },
    ]);
    expect(sendMessageMock).toHaveBeenCalledWith('startgg:updatePhaseSeeding', {
      phaseId: 'phase-1',
      seedMapping: [
        { seedId: 's2', seedNum: 1 },
        { seedId: 's1', seedNum: 2 },
      ],
    });
  });

  it('resolves unified pinnedTournamentName and supports Challonge standings, check-in, and edit flows', async () => {
    const store = useBracketStore();
    store.provider = 'challonge';
    store.challongeTournamentSlug = 'weekly-42';
    store.attachTournament('Weekly #42');

    expect(store.pinnedTournamentName).toBe('Weekly #42');

    sendMessageMock.mockImplementation(async (channel: string) => {
      if (channel === 'challonge:fetchStandings') {
        return [
          {
            placement: 1,
            entrantId: 'p1',
            entrantName: 'Daigo',
            wins: 4,
            losses: 0,
            isPlacementResolved: true,
          },
        ];
      }
      if (channel === 'challonge:checkInParticipant') {
        return [
          {
            id: 'p1',
            gamertag: 'Daigo',
            name: '',
            team: '',
            country: '',
            twitter: '',
            checkedIn: true,
          },
        ];
      }
      if (channel === 'challonge:updateTournament') {
        return {
          id: '10',
          name: 'Weekly #42 Finals',
          slug: 'weekly-42',
          state: 'pending',
          tournamentType: 'double elimination',
        };
      }
      return [];
    });

    await store.fetchChallongeStandings('weekly-42');
    expect(store.standings).toHaveLength(1);
    expect(store.standings[0]?.entrantName).toBe('Daigo');

    await store.checkInChallongeParticipant('weekly-42', 'p1', false);
    expect(store.challongeParticipants[0]?.checkedIn).toBe(true);

    await store.updateChallongeTournament('weekly-42', { name: 'Weekly #42 Finals' });
    expect(store.pinnedTournamentName).toBe('Weekly #42 Finals');
  });

  it('formats DQ scores as 0-DQ / DQ-0 instead of raw 0--1 / -1-0', () => {
    expect(
      formatReportHistoryScore({
        scoresCsv: '0--1',
        winnerId: 'p1',
        player1: { id: 'p1', gamertag: 'A' },
        player2: { id: 'p2', gamertag: 'B' },
      }),
    ).toEqual({ text: '0-DQ', isDq: true });

    expect(
      formatReportHistoryScore({
        scoresCsv: '-1-0',
        winnerId: 'p2',
        player1: { id: 'p1', gamertag: 'A' },
        player2: { id: 'p2', gamertag: 'B' },
      }),
    ).toEqual({ text: 'DQ-0', isDq: true });

    expect(
      formatReportHistoryScore({
        scoresCsv: '0-0',
        winnerId: 'p1',
        player1: { id: 'p1', gamertag: 'A' },
        player2: { id: 'p2', gamertag: 'B' },
      }),
    ).toEqual({ text: '0-DQ', isDq: true });

    expect(
      formatReportHistoryScore({
        scoresCsv: '2-1',
        winnerId: 'p1',
        player1: { id: 'p1', gamertag: 'A' },
        player2: { id: 'p2', gamertag: 'B' },
      }),
    ).toEqual({ text: '2-1', isDq: false });
  });

  it('sends player1Id and player2Id to Challonge reportMatch and merges external reports into combinedReportHistory', async () => {
    sendMessageMock.mockResolvedValue({ success: true });
    const store = useBracketStore();
    store.provider = 'challonge';
    store.challongeTournamentSlug = 'weekly-dq';
    store.matches = [
      {
        id: 'm1',
        fullRoundText: 'Winners Round 1',
        round: 1,
        state: 'pending',
        player1: { id: 'p1', gamertag: 'Ryu' },
        player2: { id: 'p2', gamertag: 'Ken' },
      },
      {
        id: 'm2',
        fullRoundText: 'Winners Round 1',
        round: 1,
        state: 'completed',
        winnerId: 'p3',
        completedAt: 1700000000,
        player1: { id: 'p3', gamertag: 'Chun-Li', score: 2 },
        player2: { id: 'p4', gamertag: 'Guile', score: 0 },
      },
    ];

    const ok = await store.reportMatch('p1', '0--1', 'm1', { isDq: true });
    expect(ok).toBe(true);
    expect(sendMessageMock).toHaveBeenCalledWith('challonge:reportMatch', {
      slug: 'weekly-dq',
      matchId: 'm1',
      winnerId: 'p1',
      scoresCsv: '0--1',
      player1Id: 'p1',
      player2Id: 'p2',
    });

    expect(store.combinedReportHistory).toHaveLength(2);
    const remoteEntry = store.combinedReportHistory.find((e) => e.matchId === 'm2');
    expect(remoteEntry?.source).toBe('remote');
    expect(remoteEntry?.scoresCsv).toBe('2-0');
    expect(remoteEntry?.reportedAt).toBe(1700000000 * 1000);

    const reopened = await store.undoReportHistoryEntry(remoteEntry!.id);
    expect(reopened?.id).toBe('m2');
    expect(sendMessageMock).toHaveBeenCalledWith('challonge:changeMatchState', {
      slug: 'weekly-dq',
      matchId: 'm2',
      action: 'reopen',
    });
    expect(store.combinedReportHistory.find((e) => e.matchId === 'm2')).toBeUndefined();
  });

  it('keeps pinned start.gg tournament intact when createChallongeTournament runs and switches cleanly on pinTournament', async () => {
    const store = useBracketStore();
    store.pinTournament({
      provider: 'startgg',
      slug: 'tournament/evo',
      name: 'EVO',
      startgg: {
        events: [{ id: 'ev-1', name: 'SF6' }],
        phases: [{ id: 'ph-1', name: 'Top 8' }],
        groups: [{ id: 'gr-1', name: 'Final' }],
        eventId: 'ev-1',
        phaseId: 'ph-1',
        groupId: 'gr-1',
      },
    });
    expect(store.provider).toBe('startgg');
    expect(store.attached.provider).toBe('startgg');
    expect(store.startggGroupId).toBe('gr-1');

    sendMessageMock.mockResolvedValueOnce({ slug: 'draft-weekly', name: 'Draft Weekly' });
    const created = await store.createChallongeTournament({
      name: 'Draft Weekly',
      tournamentType: 'double elimination',
    });
    expect(created?.slug).toBe('draft-weekly');
    expect(store.provider).toBe('startgg');
    expect(store.challongeTournamentSlug).toBe('');
    expect(store.attached.provider).toBe('startgg');
    expect(store.attached.tournamentSlug).toBe('tournament/evo');

    store.pinTournament({
      provider: 'challonge',
      slug: 'draft-weekly',
      name: 'Draft Weekly',
    });
    expect(store.provider).toBe('challonge');
    expect(store.challongeTournamentSlug).toBe('draft-weekly');
    expect(store.startggTournamentSlug).toBe('');
    expect(store.startggGroupId).toBe('');
    expect(store.attached.provider).toBe('challonge');
    expect(store.attached.tournamentSlug).toBe('draft-weekly');
  });

  it('ignores stale details, standings, phase seeds, and participants responses after switching tournaments', async () => {
    let resolveDetails!: (v: unknown) => void;
    let resolveStandings!: (v: unknown) => void;
    let resolveSeeds!: (v: unknown) => void;
    let resolveParticipants!: (v: unknown) => void;

    sendMessageMock.mockImplementation((channel: string) => {
      if (channel === 'startgg:fetchTournamentDetails') {
        return new Promise((resolve) => {
          resolveDetails = resolve;
        });
      }
      if (channel === 'startgg:fetchStandings') {
        return new Promise((resolve) => {
          resolveStandings = resolve;
        });
      }
      if (channel === 'startgg:fetchPhaseSeeds') {
        return new Promise((resolve) => {
          resolveSeeds = resolve;
        });
      }
      if (channel === 'challonge:fetchTournamentPlayers') {
        return new Promise((resolve) => {
          resolveParticipants = resolve;
        });
      }
      return Promise.resolve([]);
    });

    const store = useBracketStore();
    store.provider = 'startgg';
    store.startggTournamentSlug = 'tournament/old';
    store.startggEventId = 'ev-old';
    store.startggPhaseId = 'ph-old';

    const detailsPromise = store.fetchStartggTournamentDetails('tournament/old');
    const standingsPromise = store.fetchStartggStandings('ev-old');
    const seedsPromise = store.fetchStartggPhaseSeeds('ph-old');
    const participantsPromise = store.fetchChallongeParticipants('old-challonge');

    store.pinTournament({
      provider: 'challonge',
      slug: 'new-challonge',
      name: 'New Challonge',
    });

    resolveDetails({ id: '1', slug: 'tournament/old', name: 'Old Startgg' });
    resolveStandings([
      {
        placement: 1,
        entrantId: 'e1',
        entrantName: 'OldWinner',
        wins: 3,
        losses: 0,
        isPlacementResolved: true,
      },
    ]);
    resolveSeeds([
      { seedId: 's1', seedNum: 1, entrantId: 'e1', entrantName: 'OldSeed', gamertag: 'OldSeed' },
    ]);
    resolveParticipants([
      { id: 'p1', gamertag: 'OldPlayer', name: '', team: '', country: '', twitter: '' },
    ]);

    await Promise.all([detailsPromise, standingsPromise, seedsPromise, participantsPromise]);

    expect(store.startggDetails).toBeNull();
    expect(store.standings).toEqual([]);
    expect(store.phaseSeeds).toEqual([]);
    expect(store.challongeParticipants).toEqual([]);
  });

  it('cancels pending debounced set refresh when switching start.gg groups', async () => {
    vi.useFakeTimers();
    try {
      const store = useBracketStore();
      store.provider = 'startgg';
      store.startggTournamentSlug = 'tournament/test';
      store.startggGroupId = 'group-1';
      store.matches = [{ ...sampleMatch, id: 'g1-set' }];

      sendMessageMock.mockImplementation(
        async (channel: string, params: Record<string, unknown>) => {
          if (channel === 'startgg:fetchSets' && params.phaseGroupId === 'group-2') {
            return [{ ...sampleMatch, id: 'g2-set' }];
          }
          if (channel === 'startgg:fetchSets' && params.phaseGroupId === 'group-1') {
            return [{ ...sampleMatch, id: 'g1-stale' }];
          }
          return [];
        },
      );

      await store.reportMatch('p1', '2-0', 'g1-set');
      await store.switchStartggGroup('group-2');

      await vi.advanceTimersByTimeAsync(600);

      expect(store.startggGroupId).toBe('group-2');
      expect(store.matches.map((m) => m.id)).toEqual(['g2-set']);
    } finally {
      vi.useRealTimers();
    }
  });

  it('resets activeMatchSnapshot and streamQueue state and refreshes stream queue on resetMatch', async () => {
    const store = useBracketStore();
    store.provider = 'startgg';
    store.startggTournamentSlug = 'tournament/test';
    const queueOnlyMatch: BracketSet = {
      ...sampleMatch,
      id: 'sq-only-1',
      player1: { id: 'p1', gamertag: 'PlayerOne' },
      player2: { id: 'p2', gamertag: 'PlayerTwo' },
    };
    store.setActiveMatch(queueOnlyMatch);
    const queueSets = [
      {
        stream: { id: 's1', streamName: 'Main', streamSource: 'TWITCH' },
        sets: [
          {
            id: 'sq-only-1',
            fullRoundText: 'Winners Semis',
            identifier: 'A1',
            state: 'in_progress' as const,
            event: { id: 'e1', name: 'SF6' },
            player1: queueOnlyMatch.player1,
            player2: queueOnlyMatch.player2,
          },
        ],
      },
    ];
    store.streamQueue = queueSets;

    sendMessageMock.mockImplementation(async (channel: string) => {
      if (channel === 'startgg:fetchStreamQueue') {
        return [
          {
            ...queueSets[0]!,
            sets: [{ ...queueSets[0]!.sets[0]!, state: 'pending' as const }],
          },
        ];
      }
      return [];
    });

    await store.reportMatch('p1', '3-1', 'sq-only-1');
    expect(store.activeMatch?.state).toBe('completed');
    expect(store.activeMatch?.winnerId).toBe('p1');

    sendMessageMock.mockClear();
    await store.resetMatch('sq-only-1');

    expect(store.activeMatch?.state).toBe('pending');
    expect(store.activeMatch?.winnerId).toBeUndefined();
    expect(store.activeMatch?.player1?.score).toBeNull();
    expect(store.activeMatch?.player2?.score).toBeNull();
    expect(store.streamQueue[0]?.sets?.[0]?.state).toBe('pending');
    expect(sendMessageMock).toHaveBeenCalledWith('startgg:fetchStreamQueue', {
      slug: 'tournament/test',
    });
  });

  it('detects dirty Challonge Manage form edits so background details refreshes do not wipe them', () => {
    const baseline = buildChallongeEditForm({
      id: '10',
      slug: 'weekly-1',
      name: 'Weekly #1',
      state: 'pending',
      tournamentType: 'double elimination',
      gameName: 'SF6',
      description: 'Original',
      openSignup: false,
      checkInDuration: undefined,
      holdThirdPlaceMatch: false,
      grandFinalsModifier: '',
    });

    expect(areChallongeEditFormsEqual(baseline, { ...baseline })).toBe(true);
    expect(
      areChallongeEditFormsEqual(baseline, { ...baseline, checkInDuration: '' as unknown as null }),
    ).toBe(true);
    expect(areChallongeEditFormsEqual(baseline, { ...baseline, name: 'Weekly #1 (Edited)' })).toBe(
      false,
    );
  });
});
