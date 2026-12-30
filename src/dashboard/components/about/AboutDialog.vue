<script lang="ts">
import type { GitHubContributor, RenderedRelease } from '@/shared/about';

const releasesCache: { data: RenderedRelease[]; fetchedAt: number | null } = {
  data: [],
  fetchedAt: null,
};

const contributorsCache: { data: GitHubContributor[]; fetchedAt: number | null } = {
  data: [],
  fetchedAt: null,
};
</script>

<script setup lang="ts">
import { marked } from 'marked';
import { onBeforeUnmount, ref, watch } from 'vue';
import { appBridge } from '@/bridge/client';
import {
  ABOUT_CACHE_TTL_MS,
  formatSystemInfo,
  isCacheValid,
  isGitHubRateLimitStatus,
  parseGitHubContributors,
  parseGitHubReleases,
  normalizeVersionTag,
  sanitizeReleaseHtml,
} from '@/shared/about';
import { APP_BRAND } from '@/shared/brand';
import { useDashboardUi } from '../../composables/useDashboardUi';
import { useNotify } from '../../composables/useNotify';
import { copyTextToClipboard } from '../../util/clipboard';
import { locale, t } from '../../i18n';
import AboutChangelogTab from './AboutChangelogTab.vue';
import AboutCreditsTab from './AboutCreditsTab.vue';
import AboutGeneralTab from './AboutGeneralTab.vue';

defineOptions({ name: 'AboutDialog' });

interface UpdaterCheckResult {
  status?: 'update_available' | 'up_to_date' | 'error';
  version?: string;
  error?: string;
}

const ux = useDashboardUi();
const { notifySuccess, notifyInfo, notifyError } = useNotify();

const appName = APP_BRAND.name;
const githubApiBase = `https://api.github.com/repos/${APP_BRAND.githubOwner}/${APP_BRAND.githubRepo}`;
const currentVersion = import.meta.env.PACKAGE_VERSION;
const currentYear = new Date().getFullYear();

const versionCopied = ref(false);
let versionCopyTimer: ReturnType<typeof setTimeout> | null = null;

const isCheckingUpdates = ref(false);

const changelogReleases = ref<RenderedRelease[]>(releasesCache.data);
const isChangelogLoading = ref(false);
const changelogError = ref<string | null>(null);

const contributors = ref<GitHubContributor[]>(contributorsCache.data);
const isContributorsLoading = ref(false);
const contributorsError = ref<string | null>(null);

let releasesAbortController: AbortController | null = null;
let contributorsAbortController: AbortController | null = null;

const copyVersionInfo = async () => {
  const info = formatSystemInfo(
    currentVersion,
    locale.value,
    navigator.platform,
    navigator.userAgent,
  );

  const copied = await copyTextToClipboard(info);

  if (!copied) {
    notifyError(t('aboutVersionCopyFailed'));
    return;
  }

  if (versionCopyTimer) {
    clearTimeout(versionCopyTimer);
  }

  versionCopied.value = true;
  notifySuccess(t('aboutVersionCopied'));
  versionCopyTimer = setTimeout(() => {
    versionCopied.value = false;
    versionCopyTimer = null;
  }, 2000);
};

const checkForUpdates = async () => {
  if (isCheckingUpdates.value) return;

  isCheckingUpdates.value = true;
  try {
    const result = await appBridge.sendMessage<UpdaterCheckResult>('updater:check');
    if (result?.status === 'update_available') {
      const versionLabel = result.version ? ` v${normalizeVersionTag(result.version)}` : '';
      notifySuccess(`${t('aboutUpdateAvailable')}${versionLabel}`);
    } else if (result?.status === 'up_to_date') {
      notifyInfo(t('aboutUpToDate'));
    } else {
      notifyError(t('aboutUpdateCheckFailed'));
    }
  } catch (err) {
    console.error('[AboutDialog] Failed to check for updates:', err);
    notifyError(t('aboutUpdateCheckFailed'));
  } finally {
    isCheckingUpdates.value = false;
  }
};

const fetchReleases = async (force = false) => {
  if (!force && isCacheValid(releasesCache.fetchedAt, ABOUT_CACHE_TTL_MS)) {
    changelogReleases.value = releasesCache.data;
    changelogError.value = null;
    return;
  }

  releasesAbortController?.abort();
  const controller = new AbortController();
  releasesAbortController = controller;
  let timedOut = false;
  const timeoutId = setTimeout(() => {
    timedOut = true;
    controller.abort();
  }, 10_000);

  isChangelogLoading.value = true;
  changelogError.value = null;

  try {
    const res = await fetch(`${githubApiBase}/releases`, {
      signal: controller.signal,
    });

    if (!res.ok) {
      if (isGitHubRateLimitStatus(res.status, res.headers.get('x-ratelimit-remaining'))) {
        changelogError.value = t('aboutRateLimitError');
        return;
      }
      throw new Error(`GitHub releases request failed with status ${res.status}`);
    }

    const contentType = res.headers.get('content-type');
    if (!contentType || !contentType.includes('application/json')) {
      throw new Error(
        `GitHub releases response has unsupported content-type: ${contentType ?? 'none'}`,
      );
    }

    const rawReleases: unknown = await res.json();
    const releases = parseGitHubReleases(rawReleases, currentVersion);
    const rendered: RenderedRelease[] = [];

    for (const release of releases) {
      const rawHtml = await marked.parse(release.body, { async: true });
      rendered.push({
        ...release,
        htmlBody: sanitizeReleaseHtml(rawHtml),
      });
    }

    if (controller.signal.aborted) return;

    releasesCache.data = rendered;
    releasesCache.fetchedAt = Date.now();
    changelogReleases.value = rendered;
  } catch (err) {
    if ((controller.signal.aborted && !timedOut) || releasesAbortController !== controller) return;
    console.error('[AboutDialog] Failed to fetch GitHub releases:', err);
    changelogError.value = t('aboutChangelogError');
  } finally {
    clearTimeout(timeoutId);
    if (releasesAbortController === controller) {
      isChangelogLoading.value = false;
      releasesAbortController = null;
    }
  }
};

const fetchContributors = async (force = false) => {
  if (!force && isCacheValid(contributorsCache.fetchedAt, ABOUT_CACHE_TTL_MS)) {
    contributors.value = contributorsCache.data;
    contributorsError.value = null;
    return;
  }

  contributorsAbortController?.abort();
  const controller = new AbortController();
  contributorsAbortController = controller;
  let timedOut = false;
  const timeoutId = setTimeout(() => {
    timedOut = true;
    controller.abort();
  }, 10_000);

  isContributorsLoading.value = true;
  contributorsError.value = null;

  try {
    const res = await fetch(`${githubApiBase}/contributors`, {
      signal: controller.signal,
    });

    if (!res.ok) {
      if (isGitHubRateLimitStatus(res.status, res.headers.get('x-ratelimit-remaining'))) {
        contributorsError.value = t('aboutRateLimitError');
        return;
      }
      throw new Error(`GitHub contributors request failed with status ${res.status}`);
    }

    const rawData: unknown = await res.json();
    if (controller.signal.aborted) return;

    const parsed = parseGitHubContributors(rawData);
    contributorsCache.data = parsed;
    contributorsCache.fetchedAt = Date.now();
    contributors.value = parsed;
  } catch (err) {
    if ((controller.signal.aborted && !timedOut) || contributorsAbortController !== controller) {
      return;
    }
    console.error('[AboutDialog] Failed to load contributors:', err);
    contributorsError.value = t('aboutContributorsError');
  } finally {
    clearTimeout(timeoutId);
    if (contributorsAbortController === controller) {
      isContributorsLoading.value = false;
      contributorsAbortController = null;
    }
  }
};

watch(
  [() => ux.aboutOpen.value, () => ux.aboutTab.value],
  ([isOpen, tab]) => {
    if (!isOpen) return;
    if (tab === 'credits') {
      void fetchContributors();
    } else if (tab === 'changelog') {
      void fetchReleases();
    }
  },
  { immediate: true },
);

onBeforeUnmount(() => {
  releasesAbortController?.abort();
  releasesAbortController = null;
  contributorsAbortController?.abort();
  contributorsAbortController = null;
  if (versionCopyTimer) {
    clearTimeout(versionCopyTimer);
    versionCopyTimer = null;
  }
});
</script>

<template>
  <QDialog v-model="ux.aboutOpen.value" backdrop-filter="blur(4px) brightness(60%)">
    <QCard class="glass-panel card-accent-top about-dialog-card">
      <div class="about-dialog__header">
        <div class="row items-center q-gutter-x-md min-w-0">
          <QImg
            src="../../assets/logo.webp"
            :alt="`${appName} logo`"
            class="about-dialog-logo"
            fit="contain"
          />
          <div class="min-w-0">
            <div class="text-subtitle1 text-weight-bold" style="color: var(--text-base)">
              {{ appName }}
            </div>
            <div class="row items-center q-gutter-xs about-meta-row q-mt-xs">
              <button
                type="button"
                class="version-badge row items-center no-wrap"
                @click="copyVersionInfo"
              >
                <span>v{{ currentVersion }}</span>
                <QIcon
                  :name="versionCopied ? 'check' : 'content_copy'"
                  size="13px"
                  :color="versionCopied ? 'positive' : 'primary'"
                  class="q-ml-xs"
                />
                <QTooltip class="glass-tooltip">
                  {{ versionCopied ? t('aboutVersionCopied') : t('aboutCopyVersionTooltip') }}
                </QTooltip>
              </button>

              <QBtn
                outline
                dense
                no-caps
                size="sm"
                color="primary"
                icon="system_update_alt"
                :loading="isCheckingUpdates"
                :label="isCheckingUpdates ? t('aboutCheckingUpdates') : t('aboutCheckUpdates')"
                class="subtle-action-btn"
                @click="checkForUpdates"
              />

              <span style="color: var(--border-medium)">•</span>
              <span class="text-caption" style="color: var(--text-muted)">
                © {{ currentYear }} Pandipipas
              </span>
            </div>
          </div>
        </div>

        <QBtn flat round dense size="sm" icon="close" color="grey-5" @click="ux.closeAbout()" />
      </div>

      <div class="about-dialog__tabs-wrap">
        <div class="about-segmented" role="tablist">
          <button
            type="button"
            role="tab"
            :aria-selected="ux.aboutTab.value === 'general'"
            class="about-segmented__btn"
            :class="{ 'is-active': ux.aboutTab.value === 'general' }"
            @click="ux.aboutTab.value = 'general'"
          >
            <QIcon name="info" size="15px" />
            <span>{{ t('aboutGeneralTab') }}</span>
          </button>
          <button
            type="button"
            role="tab"
            :aria-selected="ux.aboutTab.value === 'credits'"
            class="about-segmented__btn"
            :class="{ 'is-active': ux.aboutTab.value === 'credits' }"
            @click="ux.aboutTab.value = 'credits'"
          >
            <QIcon name="groups" size="15px" />
            <span>{{ t('aboutCreditsTab') }}</span>
          </button>
          <button
            type="button"
            role="tab"
            :aria-selected="ux.aboutTab.value === 'changelog'"
            class="about-segmented__btn"
            :class="{ 'is-active': ux.aboutTab.value === 'changelog' }"
            @click="ux.aboutTab.value = 'changelog'"
          >
            <QIcon name="history" size="15px" />
            <span>{{ t('aboutChangelogTab') }}</span>
          </button>
        </div>
      </div>

      <div class="about-scroll-body">
        <AboutGeneralTab v-if="ux.aboutTab.value === 'general'" />
        <AboutCreditsTab
          v-else-if="ux.aboutTab.value === 'credits'"
          :contributors="contributors"
          :loading="isContributorsLoading"
          :error="contributorsError"
          @retry="fetchContributors(true)"
        />
        <AboutChangelogTab
          v-else
          :releases="changelogReleases"
          :loading="isChangelogLoading"
          :error="changelogError"
          :locale="locale"
          @refresh="fetchReleases(true)"
        />
      </div>
    </QCard>
  </QDialog>
</template>

<style scoped lang="scss">
.about-dialog-card {
  width: min(760px, 92vw);
  max-width: 92vw;
  border-radius: 12px !important;
}

.about-dialog__header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 14px 18px 12px;
  border-bottom: 1px solid var(--border-subtle);
}

.about-dialog__tabs-wrap {
  padding: 10px 18px;
  border-bottom: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.14);
}

.about-segmented {
  display: inline-grid;
  grid-template-columns: repeat(3, auto);
  gap: 4px;
  padding: 3px;
  border-radius: 9px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
}

.about-segmented__btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 30px;
  padding: 0 11px;
  border-radius: 6px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-muted);
  font-size: 0.76rem;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition:
    background-color 0.14s ease,
    color 0.14s ease,
    border-color 0.14s ease;

  &:hover:not(.is-active) {
    background: rgba(255, 255, 255, 0.05);
    color: var(--text-base);
  }

  &.is-active {
    background: var(--bg-primary-transparent);
    border-color: rgba(230, 107, 60, 0.45);
    color: var(--q-primary);
  }
}

.about-scroll-body {
  padding: 16px 18px;
  max-height: 62vh;
  overflow-y: auto;
}

.about-dialog-logo {
  width: 48px;
  height: 48px;
  flex-shrink: 0;
  filter: drop-shadow(0 4px 12px rgba(0, 0, 0, 0.4));
}

.about-meta-row {
  flex-wrap: wrap;
}

.version-badge {
  font-size: 12px;
  padding: 3px 9px;
  letter-spacing: 0.03em;
  font-family: var(--font-mono);
  color: var(--q-primary);
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid rgba(230, 107, 60, 0.45);
  border-radius: 6px;
  cursor: pointer;
  transition:
    border-color 140ms ease,
    background-color 140ms ease,
    transform 140ms ease;

  &:hover {
    background: rgba(230, 107, 60, 0.14);
    border-color: var(--q-primary);
    transform: translateY(-1px);
  }
}

.min-w-0 {
  min-width: 0;
}
</style>
