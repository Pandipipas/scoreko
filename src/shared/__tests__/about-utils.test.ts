// @vitest-environment happy-dom
import { describe, expect, it } from 'vitest';
import {
  normalizeGitHubContributors,
  normalizeGitHubReleases,
  sanitizeReleaseHtml,
} from '../about-utils';

describe('about utilities', () => {
  it('normalizes releases, skips drafts, and marks first stable release as latest', () => {
    const releases = normalizeGitHubReleases(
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
    const contributors = normalizeGitHubContributors([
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
