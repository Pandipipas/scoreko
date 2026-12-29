export const safeExternalUrl = (url: string | null | undefined): string | null => {
  if (!url) return null;
  try {
    const parsed = new URL(url.trim());
    return parsed.protocol === 'https:' || parsed.protocol === 'http:' ? parsed.href : null;
  } catch {
    return null;
  }
};

export const parseStartggUrl = (val: string): { slug: string | null; error: boolean } => {
  try {
    const parsed = new URL(val);
    if (parsed.hostname.includes('start.gg') || parsed.hostname.includes('smash.gg')) {
      const match = parsed.pathname.match(/^\/(tournament\/[^/]+)/);
      if (match) return { slug: match[1] || null, error: false };
    }
    return { slug: null, error: true };
  } catch {
    if (val.startsWith('http')) return { slug: null, error: true };
    return { slug: val, error: false };
  }
};

const CHALLONGE_LOCALE_SEGMENT = /^[a-z]{2}(?:[_-][a-z]{2})?$/i;

export const parseChallongeUrl = (val: string): { slug: string | null; error: boolean } => {
  try {
    const parsed = new URL(val);
    if (parsed.hostname.includes('challonge.com')) {
      const segments = parsed.pathname.split('/').filter(Boolean);
      while (
        segments.length > 1 &&
        (segments[0]?.toLowerCase() === 'tournaments' ||
          CHALLONGE_LOCALE_SEGMENT.test(segments[0] ?? ''))
      ) {
        segments.shift();
      }
      let slug = segments[0];
      const subdomainMatch = parsed.hostname.match(/^([^.]+)\.challonge\.com$/i);
      const sub = subdomainMatch?.[1];
      if (sub && sub.toLowerCase() !== 'www' && sub.toLowerCase() !== 'api' && slug) {
        const prefix = `${sub}-`;
        if (!slug.toLowerCase().startsWith(prefix.toLowerCase())) {
          slug = `${prefix}${slug}`;
        }
      }
      return { slug: slug || null, error: false };
    }
    return { slug: null, error: true };
  } catch {
    if (val.startsWith('http')) return { slug: null, error: true };
    return { slug: val, error: false };
  }
};
