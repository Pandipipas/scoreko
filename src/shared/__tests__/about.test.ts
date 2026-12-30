// @vitest-environment happy-dom
import { afterEach, describe, expect, it } from 'vitest';
import updaterMarkdownSource from '../../../static/lib/markdown.js?raw';
import { parseGitHubContributors, parseGitHubReleases, sanitizeReleaseHtml } from '../about';

describe('about utilities', () => {
  it('normalizes releases, skips drafts, and marks first stable release as latest', () => {
    const releases = parseGitHubReleases(
      [
        {
          id: 1,
          tag_name: 'v0.9.0-draft',
          name: 'Draft release',
          draft: true,
          prerelease: false,
        },
        {
          id: 2,
          tag_name: 'v0.9.0-rc.1',
          name: 'v0.9.0 RC1',
          draft: false,
          prerelease: true,
          published_at: '2026-11-20T12:00:00Z',
          html_url: 'https://github.com/Pandipipas/scoreko/releases/tag/v0.9.0-rc.1',
          body: 'RC notes',
        },
        {
          id: 3,
          tag_name: 'v0.8.0',
          name: 'Scoreko 0.8.0',
          draft: false,
          prerelease: false,
          published_at: '2026-11-10T12:00:00Z',
          html_url: 'https://github.com/Pandipipas/scoreko/releases/tag/v0.8.0',
          body: 'Stable notes',
        },
        {
          id: 4,
          tag_name: 'v0.7.0',
          name: '',
          draft: false,
          prerelease: false,
          body: 'Older',
        },
      ],
      '0.8.0',
    );

    expect(releases).toHaveLength(3);
    expect(releases[0]).toMatchObject({
      tagName: 'v0.9.0-rc.1',
      prerelease: true,
      isLatest: false,
      isCurrent: false,
    });
    expect(releases[1]).toMatchObject({
      tagName: 'v0.8.0',
      isLatest: true,
      isCurrent: true,
    });
    expect(releases[2]).toMatchObject({
      name: 'v0.7.0',
      isLatest: false,
    });
  });

  it('filters bot accounts from contributors', () => {
    const contributors = parseGitHubContributors([
      {
        login: 'Pandipipas',
        avatar_url: 'https://avatars.githubusercontent.com/u/1',
        html_url: 'https://github.com/Pandipipas',
        contributions: 142,
        type: 'User',
      },
      {
        login: 'dependabot[bot]',
        avatar_url: 'https://avatars.githubusercontent.com/in/29110',
        html_url: 'https://github.com/apps/dependabot',
        contributions: 25,
        type: 'Bot',
      },
      {
        login: 'renovate[bot]',
        type: 'User',
        contributions: 5,
      },
    ]);

    expect(contributors).toEqual([
      {
        login: 'Pandipipas',
        avatarUrl: 'https://avatars.githubusercontent.com/u/1',
        htmlUrl: 'https://github.com/Pandipipas',
        contributions: 142,
      },
    ]);
  });

  it('sanitizes HTML and enforces external link attributes on anchors', () => {
    const clean = sanitizeReleaseHtml(
      '<p>See <a href="https://example.com/docs">docs</a><script>alert(1)</script></p>',
    );
    expect(clean).not.toContain('<script>');
    expect(clean).toContain('target="_blank"');
    expect(clean).toContain('rel="noopener noreferrer"');
    expect(clean).toContain('href="https://example.com/docs"');
  });
});

interface UpdaterDomPurifyStub {
  addHook: (name: string, cb: (node: Element) => void) => void;
  sanitize: (html: string) => string;
  hookCount: () => number;
}

interface UpdaterMarkdownWindow {
  DOMPurify?: UpdaterDomPurifyStub;
  sanitizeUpdaterHtml?: (html: string) => string;
  renderUpdaterMarkdown?: (
    md: unknown,
    options?: { headingOffset?: number; emptyHtml?: string },
  ) => string;
}

function createDomPurifyStub(): UpdaterDomPurifyStub {
  const afterSanitizeHooks: Array<(node: Element) => void> = [];
  return {
    addHook(name, cb) {
      if (name === 'afterSanitizeAttributes') {
        afterSanitizeHooks.push(cb);
      }
    },
    sanitize(html) {
      const template = document.createElement('template');
      template.innerHTML = html;
      for (const el of template.content.querySelectorAll('*')) {
        for (const hook of afterSanitizeHooks) {
          hook(el);
        }
      }
      return template.innerHTML;
    },
    hookCount: () => afterSanitizeHooks.length,
  };
}

function loadUpdaterMarkdown(withDomPurify: boolean): UpdaterMarkdownWindow {
  const win = window as unknown as UpdaterMarkdownWindow;
  if (withDomPurify) {
    win.DOMPurify = createDomPurifyStub();
  } else {
    delete win.DOMPurify;
  }
  delete win.sanitizeUpdaterHtml;
  delete win.renderUpdaterMarkdown;
  new Function(updaterMarkdownSource)();
  return win;
}

describe('static updater markdown (static/lib/markdown.js)', () => {
  afterEach(() => {
    const win = window as unknown as UpdaterMarkdownWindow;
    delete win.DOMPurify;
    delete win.sanitizeUpdaterHtml;
    delete win.renderUpdaterMarkdown;
  });

  it('strips non-http(s) links, hardens external links, and registers the DOMPurify hook once', () => {
    const win = loadUpdaterMarkdown(true);
    const clean = win.sanitizeUpdaterHtml!(
      [
        '<a href="javascript:alert(3)" target="_self" rel="opener">js</a>',
        '<a href="data:text/html,hi">data</a>',
        '<a href="https://example.com/release">release</a>',
      ].join(''),
    );

    expect(clean).not.toContain('javascript:');
    expect(clean).not.toContain('data:text/html');
    expect(clean).not.toContain('target="_self"');
    expect(clean).toContain('href="https://example.com/release"');
    expect(clean).toContain('target="_blank"');
    expect(clean).toContain('rel="noopener noreferrer"');

    // calling sanitize a second time must not register duplicate hooks
    win.sanitizeUpdaterHtml!('<p>second</p>');
    expect(win.DOMPurify!.hookCount()).toBe(1);
  });

  it('renders headings with offset, lists, inline formatting, escaped HTML, and empty fallback', () => {
    const win = loadUpdaterMarkdown(true);
    const html = win.renderUpdaterMarkdown!(
      '# Title\n## Section\n- Item with `code`, **bold**, and *italic*\n\nParagraph <script>x</script>',
      { headingOffset: 1, emptyHtml: '<h4>Empty</h4>' },
    );

    expect(html).toContain('<h2>Title</h2>');
    expect(html).toContain('<h3>Section</h3>');
    expect(html).toContain(
      '<ul><li>Item with <code>code</code>, <strong>bold</strong>, and <em>italic</em></li></ul>',
    );
    expect(html).toContain('<p>Paragraph &lt;script&gt;x&lt;/script&gt;</p>');

    expect(win.renderUpdaterMarkdown!('   ', { emptyHtml: '<h4>Empty</h4>' })).toBe(
      '<h4>Empty</h4>',
    );
    expect(win.renderUpdaterMarkdown!(null, { emptyHtml: '<p>None</p>' })).toBe('<p>None</p>');
  });

  it('falls back to HTML escaping when DOMPurify is unavailable', () => {
    const win = loadUpdaterMarkdown(false);
    const escaped = win.sanitizeUpdaterHtml!(`<img src="x" onerror='alert(1)'> & <script>`);
    expect(escaped).toBe(
      '&lt;img src=&quot;x&quot; onerror=&#39;alert(1)&#39;&gt; &amp; &lt;script&gt;',
    );
  });
});
