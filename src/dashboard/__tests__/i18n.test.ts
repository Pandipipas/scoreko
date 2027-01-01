import { beforeEach, describe, expect, it, vi } from 'vitest';
// @vitest-environment happy-dom
import { nextTick, reactive } from 'vue';
import { LS_KEYS } from '@/shared/constants';

const mockGraphicsSettingsReplicant = reactive<{
  data: { locale?: string } | undefined;
  changed: boolean;
  save: ReturnType<typeof vi.fn>;
}>({
  data: undefined,
  changed: false,
  save: vi.fn(),
});

vi.mock('@/bridge/replicants', () => ({
  graphicsSettingsReplicant: mockGraphicsSettingsReplicant,
}));

describe('i18n', () => {
  beforeEach(() => {
    localStorage.clear();
    mockGraphicsSettingsReplicant.data = undefined;
    mockGraphicsSettingsReplicant.changed = false;
    mockGraphicsSettingsReplicant.save.mockClear();
  });

  it('preserves $ replacement patterns and avoids re-interpolating parameter values', async () => {
    const { setLocale, t } = await import('../i18n');
    setLocale('en');

    expect(t('playerHistoryOpenRivalTooltip', { name: "A$&B $$ C$`D $'E" })).toBe(
      "Open A$&B $$ C$`D $'E's profile",
    );

    expect(
      t('playersLookupFallbackToast', {
        platform: '{error}',
        error: 'timed out',
      }),
    ).toBe('Saved {error} ID manually (lookup failed: timed out)');
  });

  it('keeps an early setLocale change when graphicsSettingsReplicant initializes afterward', async () => {
    const { locale, setLocale } = await import('../i18n');

    setLocale('es');
    expect(locale.value).toBe('es');
    expect(localStorage.getItem(LS_KEYS.LANGUAGE)).toBe('es');

    mockGraphicsSettingsReplicant.data = { locale: 'en' };
    await nextTick();

    expect(locale.value).toBe('es');
    expect(mockGraphicsSettingsReplicant.data.locale).toBe('es');
    expect(mockGraphicsSettingsReplicant.save).toHaveBeenCalledWith(true);

    mockGraphicsSettingsReplicant.data.locale = 'en';
    await nextTick();

    expect(locale.value).toBe('en');
    expect(localStorage.getItem(LS_KEYS.LANGUAGE)).toBe('en');
  });

  it('auto-detects Spanish from navigator.language when storage is empty and replicant is auto', async () => {
    const langSpy = vi.spyOn(navigator, 'language', 'get').mockReturnValue('es-ES');
    try {
      vi.resetModules();
      const { locale } = await import('../i18n');

      expect(locale.value).toBe('es');

      mockGraphicsSettingsReplicant.data = { locale: 'auto' };
      await nextTick();

      expect(locale.value).toBe('es');
      expect(localStorage.getItem(LS_KEYS.LANGUAGE)).toBeNull();
    } finally {
      langSpy.mockRestore();
    }
  });

  it('keeps an explicit replicant locale over navigator.language and persists setLocale from auto', async () => {
    const langSpy = vi.spyOn(navigator, 'language', 'get').mockReturnValue('es-MX');
    try {
      vi.resetModules();
      const { locale, setLocale } = await import('../i18n');

      expect(locale.value).toBe('es');

      mockGraphicsSettingsReplicant.data = { locale: 'en' };
      await nextTick();

      expect(locale.value).toBe('en');
      expect(localStorage.getItem(LS_KEYS.LANGUAGE)).toBe('en');

      mockGraphicsSettingsReplicant.data = { locale: 'auto' };
      await nextTick();
      setLocale('en');

      expect(mockGraphicsSettingsReplicant.data.locale).toBe('en');
      expect(mockGraphicsSettingsReplicant.save).toHaveBeenCalledWith(true);
    } finally {
      langSpy.mockRestore();
    }
  });
});
