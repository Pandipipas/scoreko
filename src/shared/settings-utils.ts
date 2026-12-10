export type ShortcutAction =
  | 'leftIncrement'
  | 'leftDecrement'
  | 'rightIncrement'
  | 'rightDecrement'
  | 'swapSides'
  | 'resetScores'
  | 'clearScoreboard'
  | 'openReport';

export type ShortcutSettings = Record<ShortcutAction, string>;

export interface ShortcutSyncStatus {
  supported: boolean;
  enabled: boolean;
  paused: boolean;
  registered: string[];
  errors: Record<string, string>;
}

export type SettingsTab = 'general' | 'shortcuts' | 'integrations';
export type CapabilityCategoryKey = 'tournaments' | 'participants' | 'matches';

export type CapabilityLabelKey =
  | 'settingsCapTournaments'
  | 'settingsCapMultiEvent'
  | 'settingsCapCreateTournament'
  | 'settingsCapManageLifecycle'
  | 'settingsCapImportPlayers'
  | 'settingsCapSeeding'
  | 'settingsCapManageParticipants'
  | 'settingsCapCheckIn'
  | 'settingsCapTrackBracket'
  | 'settingsCapReportMatches'
  | 'settingsCapMatchStates'
  | 'settingsCapCallMatch'
  | 'settingsCapStations'
  | 'settingsCapStreamQueue'
  | 'settingsCapStandings';

export type CapabilityNoteKey =
  | 'settingsCapNoteChallongeSingleBracket'
  | 'settingsCapNoteStartggNoCreate'
  | 'settingsCapNoteStartggNoLifecycle'
  | 'settingsCapNoteStartggPhaseSeeding'
  | 'settingsCapNoteChallongeSeeding'
  | 'settingsCapNoteStartggNoRoster'
  | 'settingsCapNoteStartggNoCheckIn'
  | 'settingsCapNoteChallongeNoCall'
  | 'settingsCapNoteChallongeStations'
  | 'settingsCapNoteChallongeNoStreamQueue';

export type CapabilityGroupTitleKey =
  'settingsCapGroupTournaments' | 'settingsCapGroupParticipants' | 'settingsCapGroupMatches';

export interface IntegrationCapabilitySpec {
  key: string;
  category: CapabilityCategoryKey;
  labelKey: CapabilityLabelKey;
  startgg: boolean;
  challonge: boolean;
  startggNoteKey?: CapabilityNoteKey;
  challongeNoteKey?: CapabilityNoteKey;
}

export interface CapabilityCategorySpec {
  key: CapabilityCategoryKey;
  titleKey: CapabilityGroupTitleKey;
  icon: string;
}

export interface ShortcutSummary {
  configured: number;
  registered: number;
  failed: number;
}

export const resolveSettingsTabFromHash = (hash: string | null | undefined): SettingsTab => {
  const normalized = (hash ?? '').replace(/^#/, '').trim().toLowerCase();
  if (normalized === 'integrations') return 'integrations';
  if (normalized === 'shortcuts') return 'shortcuts';
  return 'general';
};

export const findShortcutConflicts = (
  bindings: Partial<Record<ShortcutAction, string>>,
): Set<ShortcutAction> => {
  const seen = new Map<string, ShortcutAction>();
  const conflicts = new Set<ShortcutAction>();

  for (const [action, rawShortcut] of Object.entries(bindings) as [
    ShortcutAction,
    string | undefined,
  ][]) {
    const shortcut = (rawShortcut ?? '').trim();
    if (!shortcut) continue;
    const existing = seen.get(shortcut);
    if (existing) {
      conflicts.add(action);
      conflicts.add(existing);
    } else {
      seen.set(shortcut, action);
    }
  }

  return conflicts;
};

export const getConflictingPeers = (
  bindings: Partial<Record<ShortcutAction, string>>,
  targetAction: ShortcutAction,
): ShortcutAction[] => {
  const target = (bindings[targetAction] ?? '').trim();
  if (!target) return [];

  const peers: ShortcutAction[] = [];
  for (const [action, rawShortcut] of Object.entries(bindings) as [
    ShortcutAction,
    string | undefined,
  ][]) {
    if (action === targetAction) continue;
    if ((rawShortcut ?? '').trim() === target) {
      peers.push(action);
    }
  }
  return peers;
};

export const countShortcutSummary = (
  bindings: Partial<Record<ShortcutAction, string>>,
  status: Pick<ShortcutSyncStatus, 'registered' | 'errors'>,
): ShortcutSummary => {
  let configured = 0;
  let registered = 0;
  let failed = 0;

  const registeredSet = new Set(status.registered);

  for (const [action, rawShortcut] of Object.entries(bindings) as [
    ShortcutAction,
    string | undefined,
  ][]) {
    if (!(rawShortcut ?? '').trim()) continue;
    configured += 1;
    if (status.errors[action]) {
      failed += 1;
    } else if (registeredSet.has(action)) {
      registered += 1;
    }
  }

  return { configured, registered, failed };
};

const CAPABILITY_CATEGORIES: CapabilityCategorySpec[] = [
  { key: 'tournaments', titleKey: 'settingsCapGroupTournaments', icon: 'emoji_events' },
  { key: 'participants', titleKey: 'settingsCapGroupParticipants', icon: 'groups' },
  { key: 'matches', titleKey: 'settingsCapGroupMatches', icon: 'sports_esports' },
];

const INTEGRATION_CAPABILITIES: IntegrationCapabilitySpec[] = [
  {
    key: 'tournaments',
    category: 'tournaments',
    labelKey: 'settingsCapTournaments',
    startgg: true,
    challonge: true,
  },
  {
    key: 'multiEvent',
    category: 'tournaments',
    labelKey: 'settingsCapMultiEvent',
    startgg: true,
    challonge: false,
    challongeNoteKey: 'settingsCapNoteChallongeSingleBracket',
  },
  {
    key: 'createTournament',
    category: 'tournaments',
    labelKey: 'settingsCapCreateTournament',
    startgg: false,
    challonge: true,
    startggNoteKey: 'settingsCapNoteStartggNoCreate',
  },
  {
    key: 'manageLifecycle',
    category: 'tournaments',
    labelKey: 'settingsCapManageLifecycle',
    startgg: false,
    challonge: true,
    startggNoteKey: 'settingsCapNoteStartggNoLifecycle',
  },
  {
    key: 'importPlayers',
    category: 'participants',
    labelKey: 'settingsCapImportPlayers',
    startgg: true,
    challonge: true,
  },
  {
    key: 'seeding',
    category: 'participants',
    labelKey: 'settingsCapSeeding',
    startgg: true,
    challonge: true,
    startggNoteKey: 'settingsCapNoteStartggPhaseSeeding',
    challongeNoteKey: 'settingsCapNoteChallongeSeeding',
  },
  {
    key: 'manageParticipants',
    category: 'participants',
    labelKey: 'settingsCapManageParticipants',
    startgg: false,
    challonge: true,
    startggNoteKey: 'settingsCapNoteStartggNoRoster',
  },
  {
    key: 'checkIn',
    category: 'participants',
    labelKey: 'settingsCapCheckIn',
    startgg: false,
    challonge: true,
    startggNoteKey: 'settingsCapNoteStartggNoCheckIn',
  },
  {
    key: 'trackBracket',
    category: 'matches',
    labelKey: 'settingsCapTrackBracket',
    startgg: true,
    challonge: true,
  },
  {
    key: 'reportMatches',
    category: 'matches',
    labelKey: 'settingsCapReportMatches',
    startgg: true,
    challonge: true,
  },
  {
    key: 'matchStates',
    category: 'matches',
    labelKey: 'settingsCapMatchStates',
    startgg: true,
    challonge: true,
  },
  {
    key: 'callMatch',
    category: 'matches',
    labelKey: 'settingsCapCallMatch',
    startgg: true,
    challonge: false,
    challongeNoteKey: 'settingsCapNoteChallongeNoCall',
  },
  {
    key: 'stations',
    category: 'matches',
    labelKey: 'settingsCapStations',
    startgg: true,
    challonge: true,
    challongeNoteKey: 'settingsCapNoteChallongeStations',
  },
  {
    key: 'streamQueue',
    category: 'matches',
    labelKey: 'settingsCapStreamQueue',
    startgg: true,
    challonge: false,
    challongeNoteKey: 'settingsCapNoteChallongeNoStreamQueue',
  },
  {
    key: 'standings',
    category: 'matches',
    labelKey: 'settingsCapStandings',
    startgg: true,
    challonge: true,
  },
];

export const getCapabilitySections = () =>
  CAPABILITY_CATEGORIES.map((category) => ({
    ...category,
    items: INTEGRATION_CAPABILITIES.filter((cap) => cap.category === category.key),
  })).filter((section) => section.items.length > 0);
