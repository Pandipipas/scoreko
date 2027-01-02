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

export interface ShortcutSummary {
  configured: number;
  registered: number;
  failed: number;
}

export const parseSettingsTabFromHash = (hash: string | null | undefined): SettingsTab => {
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

export const getConflictingActions = (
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

export const getShortcutSummary = (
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
