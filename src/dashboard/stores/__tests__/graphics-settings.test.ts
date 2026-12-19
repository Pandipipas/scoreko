// @vitest-environment happy-dom
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createPinia, setActivePinia } from 'pinia';
import { LS_KEYS } from '@/shared/constants';
import { useGraphicsSettingsStore } from '../graphics-settings';

vi.mock('@/shared/scoreboard-skins', () => ({
  scoreboardSkins: [
    {
      id: 'opeik-runback',
      name: 'opeik/runback',
    },
    {
      id: 'scoreko',
      name: 'Scoreko',
      adaptations: [{ id: 'scoreko-tekken-8', slug: 'tekken-8', name: 'TEKKEN 8' }],
    },
  ],
}));

vi.mock('@/shared/commentary-skins', () => ({
  commentarySkins: [
    {
      id: 'opeik-commentary',
      name: 'opeik/commentary',
    },
    {
      id: 'scoreko',
      name: 'Scoreko',
    },
  ],
}));

describe('useGraphicsSettingsStore', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    localStorage.clear();
  });

  it('preserves a valid skin adaptation ID from persisted storage', () => {
    localStorage.setItem(
      LS_KEYS.GRAPHICS_SETTINGS,
      JSON.stringify({
        scoreboardSkin: 'scoreko-tekken-8',
        commentarySkin: 'scoreko',
        locale: 'es',
        defaultCountry: 'JP',
      }),
    );

    const store = useGraphicsSettingsStore();
    expect(store.scoreboardSkin).toBe('scoreko-tekken-8');
    expect(store.commentarySkin).toBe('scoreko');
  });

  it('falls back to default skins when persisted skin IDs are unknown', () => {
    localStorage.setItem(
      LS_KEYS.GRAPHICS_SETTINGS,
      JSON.stringify({
        scoreboardSkin: 'non-existent-skin',
        commentarySkin: 'also-invalid',
        locale: 'en',
        defaultCountry: 'ES',
      }),
    );

    const store = useGraphicsSettingsStore();
    expect(store.scoreboardSkin).toBe('opeik-runback');
    expect(store.commentarySkin).toBe('opeik-commentary');
  });
});
