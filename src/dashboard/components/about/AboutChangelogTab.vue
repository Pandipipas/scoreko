<script setup lang="ts">
import { APP_BRAND } from '@/shared/brand';
import { formatReleaseDate, type RenderedRelease } from '@/shared/about-utils';
import { t } from '../../i18n';

defineOptions({ name: 'AboutChangelogTab' });

interface Props {
  releases: RenderedRelease[];
  loading: boolean;
  error: string | null;
  locale: string;
}

defineProps<Props>();

const emit = defineEmits<{
  refresh: [];
}>();

const githubReleasesUrl = `${APP_BRAND.githubUrl}/releases`;
</script>

<template>
  <div class="changelog-section-card card-accent-top q-pa-md dashboard-stagger-1">
    <div class="row items-center justify-between q-mb-md changelog-header">
      <div class="text-subtitle2 text-weight-medium" style="color: var(--text-base)">
        {{ t('aboutChangelog') }}
      </div>
      <div class="row items-center q-gutter-x-xs">
        <QBtn
          flat
          dense
          no-caps
          size="sm"
          color="grey-4"
          icon="refresh"
          :loading="loading"
          :label="t('aboutChangelogRefresh')"
          @click="emit('refresh')"
        />
        <QBtn
          flat
          dense
          no-caps
          size="sm"
          color="primary"
          icon="open_in_new"
          :href="githubReleasesUrl"
          target="_blank"
          rel="noopener noreferrer"
          :label="t('aboutChangelogViewAllGithub')"
        />
      </div>
    </div>

    <div v-if="loading && releases.length === 0" class="row justify-center q-pa-lg">
      <QSpinner color="primary" size="2.5em" />
    </div>
    <div
      v-else-if="error"
      class="column items-center q-gutter-sm text-negative text-center q-pa-md"
    >
      <div class="text-body2">
        {{ error }}
      </div>
      <QBtn
        outline
        no-caps
        size="sm"
        color="primary"
        icon="refresh"
        :label="t('aboutRetry')"
        @click="emit('refresh')"
      />
    </div>
    <div
      v-else-if="releases.length === 0"
      class="text-center text-body2 q-pa-md"
      style="color: var(--text-muted)"
    >
      {{ t('aboutChangelogEmpty') }}
    </div>
    <QList v-else class="rounded-borders">
      <QExpansionItem
        v-for="(release, index) in releases"
        :key="release.id"
        :default-opened="index === 0"
        class="q-mb-sm release-item"
      >
        <template #header>
          <QItemSection>
            <div class="row items-center justify-between no-wrap full-width release-header-row">
              <div class="row items-center q-gutter-x-sm release-title-group">
                <span class="text-subtitle1 text-weight-medium" style="color: var(--text-base)">
                  {{ release.name }}
                </span>
                <span v-if="release.isLatest" class="app-chip app-chip--positive">
                  {{ t('aboutLatestBadge') }}
                </span>
                <span v-if="release.isCurrent" class="app-chip app-chip--primary">
                  {{ t('aboutCurrentBadge') }}
                </span>
                <span v-if="release.prerelease" class="app-chip app-chip--warning">
                  {{ t('aboutChangelogPreReleaseBadge') }}
                </span>
              </div>

              <div class="row items-center q-gutter-x-xs release-meta-right">
                <span v-if="release.publishedAt" class="text-caption release-date">
                  {{ formatReleaseDate(release.publishedAt, locale) }}
                </span>
                <QBtn
                  v-if="release.htmlUrl"
                  flat
                  dense
                  round
                  size="xs"
                  color="grey-4"
                  icon="open_in_new"
                  :href="release.htmlUrl"
                  target="_blank"
                  rel="noopener noreferrer"
                  @click.stop
                >
                  <QTooltip class="glass-tooltip">
                    {{ t('aboutChangelogViewGithub') }}
                  </QTooltip>
                </QBtn>
              </div>
            </div>
          </QItemSection>
        </template>

        <QCardSection class="q-pt-sm">
          <!-- eslint-disable vue/no-v-html -->
          <div
            class="changelog-content text-body2"
            style="color: var(--text-muted)"
            v-html="release.htmlBody"
          />
          <!-- eslint-enable vue/no-v-html -->
        </QCardSection>
      </QExpansionItem>
    </QList>
  </div>
</template>

<style scoped>
.changelog-section-card {
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  overflow: hidden;
}

.release-item {
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  overflow: hidden;
  content-visibility: auto;
  contain-intrinsic-size: auto 56px;
}

.changelog-header {
  gap: 8px;
  flex-wrap: wrap;
}

.release-header-row {
  gap: 8px;
}

.release-title-group {
  flex-wrap: wrap;
  row-gap: 4px;
}

.release-meta-right {
  flex-shrink: 0;
}

.release-date {
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
  color: var(--text-muted);
  white-space: nowrap;
}

.changelog-content :deep(h1),
.changelog-content :deep(h2) {
  font-size: 1.25rem;
  line-height: 1.75rem;
  margin-top: 0.9rem;
  margin-bottom: 0.6rem;
  border-bottom: 1px solid var(--border-subtle);
  padding-bottom: 4px;
  font-weight: 500;
  color: var(--text-base);
}

.changelog-content :deep(h3) {
  font-size: 1.08rem;
  line-height: 1.5rem;
  margin-top: 0.85rem;
  margin-bottom: 0.45rem;
  font-weight: 500;
  color: var(--text-base);
}

.changelog-content :deep(p) {
  margin-bottom: 0.85rem;
}

.changelog-content :deep(ul),
.changelog-content :deep(ol) {
  margin-bottom: 0.85rem;
  padding-left: 1.75rem;
}

.changelog-content :deep(li) {
  margin-bottom: 0.25rem;
}

.changelog-content :deep(a) {
  color: var(--q-primary);
  text-decoration: none;
}

.changelog-content :deep(a:hover) {
  text-decoration: underline;
}

.changelog-content :deep(code) {
  background: var(--bg-subtle);
  border: 1px solid var(--border-subtle);
  border-radius: 4px;
  padding: 2px 4px;
  font-family: var(--font-mono);
  font-size: 0.9em;
}

.changelog-content :deep(pre) {
  background: var(--bg-subtle);
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
  padding: 12px;
  overflow-x: auto;
  font-family: var(--font-mono);
  font-size: 0.9em;
}
</style>
