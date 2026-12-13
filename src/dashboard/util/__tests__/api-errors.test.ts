import { afterEach, describe, expect, it } from 'vitest';
import { setLocale } from '../../i18n';
import { formatApiError, isChallongeQuotaError } from '../api-errors';

describe('api-errors', () => {
  afterEach(() => {
    setLocale('en');
  });

  it('detects raw and backend-rewritten Challonge quota errors', () => {
    expect(
      isChallongeQuotaError(
        'API request limit exceeded. Your plan allows 500 requests per 30 days. Reduce usage or upgrade your plan.',
      ),
    ).toBe(true);
    expect(
      isChallongeQuotaError(
        'Challonge API request limit exceeded. Your Challonge plan allows 500 requests per 30 days (this limit is set by Challonge, not Scoreko). Reduce usage or upgrade your Challonge plan.',
      ),
    ).toBe(true);
    expect(isChallongeQuotaError('Tournament not found')).toBe(false);
  });

  it('formats Challonge quota errors in the active locale and passes through other errors', () => {
    const raw =
      'API request limit exceeded. Your plan allows 500 requests per 30 days. Reduce usage or upgrade your plan.';

    setLocale('en');
    expect(formatApiError(raw)).toContain('this limit is set by Challonge, not Scoreko');

    setLocale('es');
    expect(formatApiError(raw)).toContain('este límite es de Challonge, no de Scoreko');

    expect(formatApiError('Tournament not found')).toBe('Tournament not found');
    expect(formatApiError('')).toBe('');
  });
});
