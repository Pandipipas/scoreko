import DOMPurify from 'dompurify';
import { APP_BRAND } from './brand';

export type AboutTab = 'general' | 'credits' | 'changelog';

export const ABOUT_CACHE_TTL_MS = 5 * 60 * 1000;
const MAX_CHANGELOG_RELEASES = 10;

export interface RawGitHubRelease {
  id?: unknown;
  name?: unknown;
  tag_name?: unknown;
  body?: unknown;
  html_url?: unknown;
  published_at?: unknown;
  draft?: unknown;
  prerelease?: unknown;
}

export interface NormalizedRelease {
  id: number;
  name: string;
  tagName: string;
  body: string;
  htmlUrl: string;
  publishedAt: string | null;
  prerelease: boolean;
  isLatest: boolean;
  isCurrent: boolean;
}

export interface RenderedRelease extends NormalizedRelease {
  htmlBody: string;
}

export interface RawGitHubContributor {
  login?: unknown;
  avatar_url?: unknown;
  html_url?: unknown;
  contributions?: unknown;
  type?: unknown;
}

export interface NormalizedContributor {
  login: string;
  avatarUrl: string;
  htmlUrl: string;
  contributions: number;
}

export const parseAboutTabFromHash = (hash: string | null | undefined): AboutTab => {
  const normalized = (hash ?? '').replace(/^#/, '').trim().toLowerCase();
  if (normalized === 'credits') return 'credits';
  if (normalized === 'changelog') return 'changelog';
  return 'general';
};

export const normalizeVersionTag = (version: string | null | undefined): string =>
  (version ?? '').trim().replace(/^v/i, '');

const isSameVersion = (
  tag: string | null | undefined,
  currentVersion: string | null | undefined,
): boolean => {
  const normalizedTag = normalizeVersionTag(tag);
  const normalizedCurrent = normalizeVersionTag(currentVersion);
  return normalizedTag.length > 0 && normalizedTag === normalizedCurrent;
};

export const isCacheValid = (
  fetchedAt: number | null,
  ttlMs: number = ABOUT_CACHE_TTL_MS,
  now: number = Date.now(),
): boolean => fetchedAt !== null && now - fetchedAt < ttlMs;

export const isGitHubRateLimitStatus = (status: number, remainingHeader?: string | null): boolean =>
  status === 429 || (status === 403 && remainingHeader === '0');

export const normalizeGitHubReleases = (
  raw: unknown,
  currentVersion: string,
  limit: number = MAX_CHANGELOG_RELEASES,
): NormalizedRelease[] => {
  if (!Array.isArray(raw)) return [];

  const filtered: Array<{
    id: number;
    name: string;
    tagName: string;
    body: string;
    htmlUrl: string;
    publishedAt: string | null;
    prerelease: boolean;
  }> = [];

  for (const item of raw) {
    if (!item || typeof item !== 'object') continue;
    const candidate = item as RawGitHubRelease;
    if (candidate.draft === true) continue;

    const tagName = typeof candidate.tag_name === 'string' ? candidate.tag_name.trim() : '';
    const name =
      typeof candidate.name === 'string' && candidate.name.trim().length > 0
        ? candidate.name.trim()
        : tagName;
    if (!name && !tagName) continue;

    const id =
      typeof candidate.id === 'number' && Number.isFinite(candidate.id)
        ? candidate.id
        : filtered.length + 1;

    filtered.push({
      id,
      name,
      tagName,
      body: typeof candidate.body === 'string' ? candidate.body : '',
      htmlUrl: typeof candidate.html_url === 'string' ? candidate.html_url : '',
      publishedAt:
        typeof candidate.published_at === 'string' && candidate.published_at.trim().length > 0
          ? candidate.published_at
          : null,
      prerelease: candidate.prerelease === true,
    });

    if (filtered.length >= limit) break;
  }

  let markedLatest = false;
  return filtered.map((release) => {
    const isLatest = !markedLatest && !release.prerelease;
    if (isLatest) {
      markedLatest = true;
    }

    return {
      ...release,
      isLatest,
      isCurrent: isSameVersion(release.tagName, currentVersion),
    };
  });
};

export const normalizeGitHubContributors = (raw: unknown): NormalizedContributor[] => {
  if (!Array.isArray(raw)) return [];

  const result: NormalizedContributor[] = [];
  for (const item of raw) {
    if (!item || typeof item !== 'object') continue;
    const candidate = item as RawGitHubContributor;

    const login = typeof candidate.login === 'string' ? candidate.login.trim() : '';
    if (!login) continue;

    const type = typeof candidate.type === 'string' ? candidate.type.toLowerCase() : '';
    if (type === 'bot' || login.toLowerCase().endsWith('[bot]')) continue;

    result.push({
      login,
      avatarUrl: typeof candidate.avatar_url === 'string' ? candidate.avatar_url : '',
      htmlUrl: typeof candidate.html_url === 'string' ? candidate.html_url : '',
      contributions:
        typeof candidate.contributions === 'number' && Number.isFinite(candidate.contributions)
          ? Math.max(0, Math.floor(candidate.contributions))
          : 0,
    });
  }

  return result;
};

export const sanitizeReleaseHtml = (rawHtml: string): string => {
  const clean = DOMPurify.sanitize(rawHtml);
  if (typeof document === 'undefined') {
    return clean;
  }

  const template = document.createElement('template');
  template.innerHTML = clean;

  // fallback strip in case DOMPurify runs without a full browser DOM (e.g. happy-dom)
  for (const forbidden of template.content.querySelectorAll('script, iframe, object, embed')) {
    forbidden.remove();
  }

  for (const link of template.content.querySelectorAll('a[href]')) {
    const href = (link.getAttribute('href') ?? '').trim();
    if (/^javascript:/i.test(href)) {
      link.removeAttribute('href');
    } else {
      link.setAttribute('target', '_blank');
      link.setAttribute('rel', 'noopener noreferrer');
    }
  }
  return template.innerHTML;
};

export const formatReleaseDate = (isoDate: string | null, locale: string): string => {
  if (!isoDate) return '';
  const date = new Date(isoDate);
  if (Number.isNaN(date.getTime())) return '';

  try {
    return new Intl.DateTimeFormat(locale === 'es' ? 'es-ES' : 'en-US', {
      year: 'numeric',
      month: 'short',
      day: 'numeric',
    }).format(date);
  } catch {
    return date.toISOString().slice(0, 10);
  }
};

export const buildDiagnosticInfo = (
  version: string,
  locale: string,
  platform?: string,
  userAgent?: string,
): string => {
  const normalizedVersion = normalizeVersionTag(version) || 'unknown';
  const lines = [`${APP_BRAND.name} v${normalizedVersion}`, `Locale: ${locale || 'en'}`];
  if (platform && platform.trim()) {
    lines.push(`Platform: ${platform.trim()}`);
  }
  if (userAgent && userAgent.trim()) {
    lines.push(`Agent: ${userAgent.trim()}`);
  }
  return lines.join('\n');
};
