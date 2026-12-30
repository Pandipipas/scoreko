import { beforeEach, describe, expect, it, vi } from 'vitest';
// @vitest-environment happy-dom
import { createPinia, setActivePinia } from 'pinia';
import { appBridge } from '@/bridge/client';
import { LS_KEYS } from '@/shared/constants';
import {
  defaultShortcuts,
  eventToShortcut,
  hasAltGrModifier,
  isValidShortcut,
  normalizeShortcut,
  useShortcutSettingsStore,
} from '../shortcut-settings';

describe('useShortcutSettingsStore', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    localStorage.clear();
  });

  it('validates shortcut modifiers, function keys, arrows, defaults, and AltGr detection', () => {
    for (const binding of Object.values(defaultShortcuts)) {
      expect(isValidShortcut(binding)).toBe(true);
      expect(hasAltGrModifier(binding)).toBe(false);
    }

    expect(isValidShortcut('Alt+1')).toBe(true);
    expect(isValidShortcut('Ctrl+Shift+R')).toBe(true);
    expect(isValidShortcut('F9')).toBe(true);
    expect(isValidShortcut('Q')).toBe(false);
    expect(isValidShortcut('Shift+R')).toBe(false);

    expect(hasAltGrModifier('Ctrl+Alt+Q')).toBe(true);
    expect(hasAltGrModifier('Alt+Shift+Backspace')).toBe(false);

    expect(normalizeShortcut('ctrl+f10')).toBe('Ctrl+F10');
    expect(normalizeShortcut('alt+arrowup')).toBe('Alt+Up');
    expect(normalizeShortcut('shift+alt+backspace')).toBe('Alt+Shift+Backspace');

    const fakeEvent = {
      key: ' ',
      altKey: true,
      ctrlKey: false,
      shiftKey: true,
      metaKey: false,
    } as KeyboardEvent;
    expect(eventToShortcut(fakeEvent)).toBe('Alt+Shift+Space');
  });

  it('enables shortcuts by default, persists toggle/slots, and syncs via RPC', async () => {
    const sendMessage = vi.spyOn(appBridge, 'sendMessage').mockResolvedValue({
      supported: true,
      enabled: true,
      paused: false,
      registered: ['leftIncrement'],
      errors: {},
    });

    try {
      const store = useShortcutSettingsStore();
      expect(store.shortcutsEnabled).toBe(true);
      expect(store.shortcuts).toEqual(defaultShortcuts);

      expect(await store.setShortcut('leftIncrement', 'Q')).toBe(false);
      expect(store.shortcuts.leftIncrement).toBe('Alt+1');

      await store.setShortcutsEnabled(false);
      expect(store.shortcutsEnabled).toBe(false);
      expect(sendMessage).toHaveBeenCalledWith(
        'shortcuts:sync',
        expect.objectContaining({ enabled: false, paused: false }),
      );

      setActivePinia(createPinia());
      const disabledReload = useShortcutSettingsStore();
      expect(disabledReload.shortcutsEnabled).toBe(false);

      await disabledReload.setShortcutsEnabled(true);
      expect(disabledReload.shortcutsEnabled).toBe(true);
      expect(disabledReload.shortcutStatus.registered).toEqual(['leftIncrement']);

      await disabledReload.setShortcut('resetScores', 'F8');
      expect(disabledReload.shortcuts.resetScores).toBe('F8');

      await disabledReload.clearShortcut('openReport');
      expect(disabledReload.shortcuts.openReport).toBe('');

      setActivePinia(createPinia());
      const reloaded = useShortcutSettingsStore();
      expect(reloaded.shortcutsEnabled).toBe(true);
      expect(reloaded.shortcuts.resetScores).toBe('F8');
      expect(reloaded.shortcuts.openReport).toBe('');

      await reloaded.resetShortcut('openReport');
      expect(reloaded.shortcuts.openReport).toBe('Alt+G');

      await reloaded.resetShortcuts();
      expect(reloaded.shortcuts).toEqual(defaultShortcuts);
    } finally {
      sendMessage.mockRestore();
    }
  });

  it('migrates unversioned Alt+R resetScores to Alt+0 while preserving v2 explicit Alt+R', () => {
    localStorage.setItem(
      LS_KEYS.GLOBAL_SHORTCUT_SETTINGS,
      JSON.stringify({
        enabled: true,
        bindings: { ...defaultShortcuts, resetScores: 'Alt+R' },
      }),
    );

    const migrated = useShortcutSettingsStore();
    expect(migrated.shortcuts.resetScores).toBe('Alt+0');
    const saved = JSON.parse(localStorage.getItem(LS_KEYS.GLOBAL_SHORTCUT_SETTINGS) ?? '{}');
    expect(saved.version).toBe(2);
    expect(saved.bindings.resetScores).toBe('Alt+0');

    setActivePinia(createPinia());
    localStorage.setItem(
      LS_KEYS.GLOBAL_SHORTCUT_SETTINGS,
      JSON.stringify({
        version: 2,
        enabled: true,
        bindings: { ...defaultShortcuts, resetScores: 'Alt+R' },
      }),
    );

    const explicitV2 = useShortcutSettingsStore();
    expect(explicitV2.shortcuts.resetScores).toBe('Alt+R');
  });

  it('serializes rapid shortcut sync calls in FIFO order', async () => {
    const sentBindings: string[] = [];
    let releaseFirst!: () => void;
    const firstBlocked = new Promise<void>((resolve) => {
      releaseFirst = resolve;
    });

    const sendMessage = vi
      .spyOn(appBridge, 'sendMessage')
      .mockImplementation(async (_name, data) => {
        const payload = data as { bindings: { leftIncrement: string } };
        sentBindings.push(payload.bindings.leftIncrement);
        if (sentBindings.length === 1) {
          await firstBlocked;
        }
        return {
          supported: true,
          enabled: true,
          paused: false,
          registered: [payload.bindings.leftIncrement ? 'leftIncrement' : ''],
          errors: {},
        };
      });

    try {
      const store = useShortcutSettingsStore();
      const p1 = store.setShortcut('leftIncrement', 'F7');
      const p2 = store.setShortcut('leftIncrement', 'F8');

      await Promise.resolve();
      expect(sentBindings).toEqual(['F7']);

      releaseFirst();
      await Promise.all([p1, p2]);

      expect(sentBindings).toEqual(['F7', 'F8']);
      expect(store.shortcuts.leftIncrement).toBe('F8');
    } finally {
      sendMessage.mockRestore();
    }
  });
});
