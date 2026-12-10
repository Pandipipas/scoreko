import { t } from '../i18n';

const CHALLONGE_QUOTA_PATTERNS = [
  'challonge api request limit exceeded',
  'api request limit exceeded',
  'requests per 30 days',
  'your plan allows 500 requests',
];

export const isChallongeQuotaError = (message: string): boolean => {
  const lower = message.toLowerCase();
  return CHALLONGE_QUOTA_PATTERNS.some((pattern) => lower.includes(pattern));
};

export const formatApiError = (message: string): string => {
  if (!message) return message;
  if (isChallongeQuotaError(message)) {
    return t('challongeApiQuotaExceeded');
  }
  return message;
};

export const getErrorMessage = (err: unknown, fallback?: string): string => {
  if (typeof err === 'string' && err.trim()) return err;
  if (err instanceof Error && err.message.trim()) return err.message;
  return fallback ?? t('apiRequestFailed');
};

export const extractApiErrorMessage = (err: unknown, fallback: string): string => {
  const raw = getErrorMessage(err, '');
  return raw ? formatApiError(raw) : fallback;
};
