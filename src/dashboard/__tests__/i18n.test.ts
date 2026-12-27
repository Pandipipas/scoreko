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
      "Open A$&B $$ C$`D $'E’s profile",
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
});
