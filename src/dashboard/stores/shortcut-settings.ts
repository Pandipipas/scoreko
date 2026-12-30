import { defineStore } from 'pinia';
import { reactive, ref } from 'vue';
import { appBridge } from '@/bridge/client';
import { LS_KEYS } from '@/shared/constants';
import {
  readBooleanStorage,
  readJsonStorage,
  writeBooleanStorage,
  writeJsonStorage,
} from '@/shared/storage';
import type { ShortcutAction, ShortcutSettings, ShortcutSyncStatus } from '@/shared/settings';

export type { ShortcutAction, ShortcutSettings, ShortcutSyncStatus };

interface StoredShortcuts {
  version: number;
  enabled: boolean;
  bindings: ShortcutSettings;
}

interface ShortcutParts {
  key: string;
  altKey: boolean;
  ctrlKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
}

const STORAGE_KEY = LS_KEYS.GLOBAL_SHORTCUT_SETTINGS;
const SHOW_HINTS_STORAGE_KEY = LS_KEYS.SHOW_SHORTCUT_HINTS;
const SHORTCUTS_SCHEMA_VERSION = 2;

const readShowShortcutHints = (): boolean => readBooleanStorage(SHOW_HINTS_STORAGE_KEY, false);

export const defaultShortcuts: ShortcutSettings = {
  leftIncrement: 'Alt+1',
  leftDecrement: 'Alt+Q',
  rightIncrement: 'Alt+2',
  rightDecrement: 'Alt+W',
  swapSides: 'Alt+S',
  resetScores: 'Alt+0',
  clearScoreboard: 'Alt+Shift+Backspace',
  openReport: 'Alt+G',
};

const NAMED_KEYS: Record<string, string> = {
  ' ': 'Space',
  space: 'Space',
  spacebar: 'Space',
  enter: 'Enter',
  return: 'Enter',
  tab: 'Tab',
  backspace: 'Backspace',
  delete: 'Delete',
  del: 'Delete',
  insert: 'Insert',
  home: 'Home',
  end: 'End',
  pageup: 'PageUp',
  pagedown: 'PageDown',
  arrowup: 'Up',
  up: 'Up',
  arrowdown: 'Down',
  down: 'Down',
  arrowleft: 'Left',
  left: 'Left',
  arrowright: 'Right',
  right: 'Right',
};

const SINGLE_SYMBOLS = new Set([';', '=', ',', '-', '.', '/', '`', '[', '\\', ']', "'"]);

const MODIFIER_KEYS = new Set([
  'control',
  'ctrl',
  'shift',
  'alt',
  'option',
  'meta',
  'cmd',
  'command',
  'super',
  'altgraph',
  'capslock',
]);

const normalizeKey = (value: unknown): string => {
  if (typeof value !== 'string') {
    return '';
  }
  if (value === ' ') {
    return 'Space';
  }
  const trimmed = value.trim();
  if (!trimmed) {
    return '';
  }
  const lowered = trimmed.toLowerCase();
  if (MODIFIER_KEYS.has(lowered)) {
    return '';
  }
  if (/^f([1-9]|1[0-2])$/i.test(trimmed)) {
    return trimmed.toUpperCase();
  }
  if (trimmed.length === 1) {
    const upper = trimmed.toUpperCase();
    if (/^[A-Z0-9]$/.test(upper) || SINGLE_SYMBOLS.has(trimmed)) {
      return upper;
    }
    return '';
  }
  return NAMED_KEYS[lowered] ?? '';
};

const parseShortcut = (value: unknown): ShortcutParts | null => {
  if (typeof value !== 'string') {
    return null;
  }

  const parts = value
    .split('+')
    .map((part) => part.trim())
    .filter(Boolean);
  if (parts.length === 0) {
    return null;
  }

  const modifiers = {
    altKey: false,
    ctrlKey: false,
    shiftKey: false,
    metaKey: false,
  };

  let key = '';
  for (const part of parts) {
    const lowered = part.toLowerCase();
    if (lowered === 'alt' || lowered === 'option') {
      modifiers.altKey = true;
      continue;
    }
    if (lowered === 'ctrl' || lowered === 'control') {
      modifiers.ctrlKey = true;
      continue;
    }
    if (lowered === 'shift') {
      modifiers.shiftKey = true;
      continue;
    }
    if (lowered === 'meta' || lowered === 'cmd' || lowered === 'command' || lowered === 'super') {
      modifiers.metaKey = true;
      continue;
    }

    key = normalizeKey(part);
  }

  if (!key) {
    return null;
  }

  return { key, ...modifiers };
};

const formatShortcut = ({ key, altKey, ctrlKey, shiftKey, metaKey }: ShortcutParts): string => {
  const parts: string[] = [];
  if (ctrlKey) {
    parts.push('Ctrl');
  }
  if (altKey) {
    parts.push('Alt');
  }
  if (shiftKey) {
    parts.push('Shift');
  }
  if (metaKey) {
    parts.push('Meta');
  }
  parts.push(key);
  return parts.join('+');
};

export const normalizeShortcut = (value: unknown): string => {
  const parsed = parseShortcut(value);
  return parsed ? formatShortcut(parsed) : '';
};

export const isValidShortcut = (value: string): boolean => {
  const parsed = parseShortcut(value);
  if (!parsed) {
    return false;
  }
  const isFunctionKey = /^F([1-9]|1[0-2])$/.test(parsed.key);
  return isFunctionKey || parsed.ctrlKey || parsed.altKey || parsed.metaKey;
};

export const hasAltGrModifier = (value: string): boolean => {
  const parsed = parseShortcut(value);
  return Boolean(parsed?.ctrlKey && parsed?.altKey);
};

const persistShortcuts = (enabled: boolean, bindings: ShortcutSettings) => {
  writeJsonStorage(STORAGE_KEY, { version: SHORTCUTS_SCHEMA_VERSION, enabled, bindings });
};

const readStoredShortcuts = (): StoredShortcuts => {
  const defaults: StoredShortcuts = {
    version: SHORTCUTS_SCHEMA_VERSION,
    enabled: true,
    bindings: { ...defaultShortcuts },
  };
  const parsed = readJsonStorage<Record<string, unknown>>(STORAGE_KEY);
  if (!parsed || typeof parsed !== 'object') {
    return defaults;
  }

  const storedVersion =
    typeof parsed.version === 'number' && Number.isFinite(parsed.version) ? parsed.version : 0;
  const rawBindings =
    typeof parsed.bindings === 'object' && parsed.bindings !== null
      ? (parsed.bindings as Record<string, unknown>)
      : {};
  const bindings = { ...defaultShortcuts };
  for (const action of Object.keys(defaultShortcuts) as ShortcutAction[]) {
    const candidate = rawBindings[action];
    if (candidate === '') {
      bindings[action] = '';
    } else if (typeof candidate === 'string') {
      const normalized = normalizeShortcut(candidate);
      if (normalized && isValidShortcut(normalized)) {
        bindings[action] = normalized;
      }
    }
  }

  const enabled = parsed.enabled === undefined ? true : Boolean(parsed.enabled);

  if (storedVersion < SHORTCUTS_SCHEMA_VERSION) {
    // Alt+R collides with NVIDIA/AMD overlays on Windows
    if (bindings.resetScores === 'Alt+R') {
      bindings.resetScores = defaultShortcuts.resetScores;
    }
    persistShortcuts(enabled, bindings);
  }

  return {
    version: SHORTCUTS_SCHEMA_VERSION,
    enabled,
    bindings,
  };
};

export const eventToShortcut = (event: KeyboardEvent): string => {
  const key = normalizeKey(event.key);
  if (!key) {
    return '';
  }

  return formatShortcut({
    key,
    altKey: event.altKey,
    ctrlKey: event.ctrlKey,
    shiftKey: event.shiftKey,
    metaKey: event.metaKey,
  });
};

export const useShortcutSettingsStore = defineStore('shortcutSettings', () => {
  const showShortcutHints = ref<boolean>(readShowShortcutHints());
  const stored = readStoredShortcuts();
  const shortcutsEnabled = ref<boolean>(stored.enabled);
  const shortcuts = reactive<ShortcutSettings>(stored.bindings);
  const shortcutStatus = reactive<ShortcutSyncStatus>({
    supported: true,
    enabled: stored.enabled,
    paused: false,
    registered: [],
    errors: {},
  });

  const applyBackendStatus = (status: unknown) => {
    if (typeof status !== 'object' || status === null) {
      return;
    }
    const next = status as Partial<ShortcutSyncStatus>;
    shortcutStatus.supported = next.supported ?? true;
    shortcutStatus.enabled = Boolean(next.enabled);
    shortcutStatus.paused = Boolean(next.paused);
    shortcutStatus.registered = Array.isArray(next.registered) ? [...next.registered] : [];
    shortcutStatus.errors =
      typeof next.errors === 'object' && next.errors !== null ? { ...next.errors } : {};
  };

  let syncChain: Promise<void> = Promise.resolve();

  const enqueueSync = <T>(task: () => Promise<T>): Promise<T> => {
    const run = syncChain.then(task, task);
    syncChain = run.then(
      () => undefined,
      () => undefined,
    );
    return run;
  };

  const syncShortcutsToBackend = (paused = false): Promise<ShortcutSyncStatus> => {
    const payload = {
      version: SHORTCUTS_SCHEMA_VERSION,
      enabled: shortcutsEnabled.value,
      paused,
      bindings: { ...shortcuts },
    };
    return enqueueSync(async () => {
      try {
        const status = await appBridge.sendMessage('shortcuts:sync', payload);
        applyBackendStatus(status);
      } catch (err) {
        console.warn('[shortcut-settings] Failed to sync shortcuts:', err);
      }
      return shortcutStatus;
    });
  };

  const setShortcutsPaused = (paused: boolean): Promise<void> =>
    enqueueSync(async () => {
      try {
        const status = await appBridge.sendMessage('shortcuts:setPaused', { paused });
        applyBackendStatus(status);
      } catch (err) {
        console.warn('[shortcut-settings] Failed to update shortcut pause state:', err);
      }
    });

  const setShortcutsEnabled = async (enabled: boolean) => {
    shortcutsEnabled.value = enabled;
    persistShortcuts(shortcutsEnabled.value, shortcuts);
    await syncShortcutsToBackend();
  };

  const setShortcut = async (action: ShortcutAction, value: string): Promise<boolean> => {
    const normalized = normalizeShortcut(value);
    if (!normalized || !isValidShortcut(normalized)) {
      return false;
    }
    shortcuts[action] = normalized;
    persistShortcuts(shortcutsEnabled.value, shortcuts);
    await syncShortcutsToBackend();
    return true;
  };

  const clearShortcut = async (action: ShortcutAction) => {
    shortcuts[action] = '';
    persistShortcuts(shortcutsEnabled.value, shortcuts);
    await syncShortcutsToBackend();
  };

  const resetShortcut = async (action: ShortcutAction) => {
    shortcuts[action] = defaultShortcuts[action];
    persistShortcuts(shortcutsEnabled.value, shortcuts);
    await syncShortcutsToBackend();
  };

  const resetShortcuts = async () => {
    Object.assign(shortcuts, defaultShortcuts);
    persistShortcuts(shortcutsEnabled.value, shortcuts);
    await syncShortcutsToBackend();
  };

  const setShowShortcutHints = (enabled: boolean) => {
    showShortcutHints.value = enabled;
    writeBooleanStorage(SHOW_HINTS_STORAGE_KEY, enabled);
  };

  return {
    showShortcutHints,
    setShowShortcutHints,
    shortcutsEnabled,
    shortcuts,
    shortcutStatus,
    syncShortcutsToBackend,
    setShortcutsPaused,
    setShortcutsEnabled,
    setShortcut,
    clearShortcut,
    resetShortcut,
    resetShortcuts,
  };
});
