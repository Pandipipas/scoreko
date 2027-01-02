<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type {
  PackAssetKind,
  PackCharacter,
  PackManifest,
  PackRegistryEntry,
  PackRosterFilter,
} from '@/types/packs';
import { computePackUpdateDiff, formatPackBytes, resolvePackFormat } from '@/shared/packs';
import { t } from '../../i18n';
import { usePacksStore } from '../../stores/packs';
import PackRosterCard from './PackRosterCard.vue';

defineOptions({ name: 'PackDetailPanel' });

interface Props {
  pack: PackRegistryEntry;
  manifest: PackManifest | null;
  remoteManifest: PackManifest | null;
  isLoadingManifest: boolean;
  isLoadingRemoteManifest: boolean;
  activeScoreboardGame: string;
}

const props = defineProps<Props>();

const emit = defineEmits<{
  back: [];
  download: [packId: string];
  update: [packId: string];
  cancel: [packId: string];
  uninstall: [pack: PackRegistryEntry];
  repair: [packId: string];
  verify: [packId: string];
  useOnScoreboard: [pack: PackRegistryEntry];
  goToScoreboard: [];
  previewCharacter: [
    payload: { character: PackCharacter; list: PackCharacter[]; kind: PackAssetKind },
  ];
}>();

const packRegistry = usePacksStore();

const logoError = ref(false);
const heroError = ref(false);
const heroLoaded = ref(false);
const logoLoaded = ref(false);
const rosterSearch = ref('');
const rosterFilter = ref<PackRosterFilter>('all');
const rosterTab = ref<PackAssetKind>('character');

watch(
  () => props.pack.id,
  () => {
    logoError.value = false;
    heroError.value = false;
    heroLoaded.value = false;
    logoLoaded.value = false;
    rosterSearch.value = '';
    rosterFilter.value = 'all';
    rosterTab.value = 'character';
  },
);

const isInstalled = computed(() => packRegistry.installedPackIds.includes(props.pack.id));
const hasUpdate = computed(() => Boolean(packRegistry.availableUpdates[props.pack.id]));
const isActiveGame = computed(
  () => Boolean(props.activeScoreboardGame) && props.pack.name === props.activeScoreboardGame,
);
const downloadState = computed(() => packRegistry.getDownloadState(props.pack.id));
const isDownloading = computed(
  () =>
    downloadState.value.status === 'downloading' ||
    downloadState.value.status === 'fetching-manifest',
);
const isVerifying = computed(() => Boolean(packRegistry.verifyingPackIds[props.pack.id]));
const integrityReport = computed(() => packRegistry.integrityReports[props.pack.id] ?? null);

const logoSrc = computed(() =>
  isInstalled.value
    ? packRegistry.getLocalLogoUrl(props.pack.id)
    : packRegistry.getPackLogoUrl(props.pack.id),
);

const heroSrc = computed(() =>
  isInstalled.value
    ? packRegistry.getLocalHeroUrl(props.pack.id)
    : packRegistry.getPackHeroUrl(props.pack.id),
);

const installedGameVersion = computed(
  () =>
    props.manifest?.gameVersion ??
    packRegistry.availableUpdates[props.pack.id]?.installedVersion ??
    null,
);

const diskSizeBytes = computed(() =>
  isInstalled.value ? packRegistry.getPackDiskSize(props.pack.id) : null,
);

const installedManifestSize = computed(() => {
  if (!hasUpdate.value || !props.manifest?.characters) return null;
  const charBytes = props.manifest.characters.reduce((acc, c) => acc + (c.sizeBytes || 0), 0);
  const assistBytes = (props.manifest.assists ?? []).reduce(
    (acc, c) => acc + (c.sizeBytes || 0),
    0,
  );
  return charBytes + assistBytes;
});

const updateDiff = computed(() => {
  if (!hasUpdate.value || !props.manifest || !props.remoteManifest) return null;
  return computePackUpdateDiff(props.manifest, props.remoteManifest);
});

const allCharacters = computed<PackCharacter[]>(() => props.manifest?.characters ?? []);
const allAssists = computed<PackCharacter[]>(() => props.manifest?.assists ?? []);

const assistLabel = computed(() =>
  packRegistry.resolveLocalizedAssistLabel(props.manifest?.assistLabel ?? props.pack.assistLabel),
);

const packFormat = computed(() => resolvePackFormat(props.manifest?.format ?? props.pack.format));

const hasAssists = computed(() => allAssists.value.length > 0 || (props.pack.assistCount ?? 0) > 0);

const formatBadgeText = computed(() => {
  if (packFormat.value.charactersPerSide > 1) {
    const base = t('packsFormatTagBadge', { count: packFormat.value.charactersPerSide });
    return packFormat.value.maxPlayersPerSide > 1 ? `${base} · ${t('packsFormatDuoSuffix')}` : base;
  }
  if (hasAssists.value) {
    return t('packsFormatAssistBadge', { role: assistLabel.value.singular });
  }
  return t('packsFormatStandardBadge');
});

watch(hasAssists, (nextHasAssists) => {
  if (!nextHasAssists && rosterTab.value === 'assist') {
    rosterTab.value = 'character';
  }
});

watch(rosterTab, () => {
  rosterFilter.value = 'all';
});

const installedCharSlugs = computed(() =>
  isInstalled.value ? new Set(allCharacters.value.map((c) => c.slug)) : new Set<string>(),
);

const installedAssistSlugs = computed(() =>
  isInstalled.value ? new Set(allAssists.value.map((c) => c.slug)) : new Set<string>(),
);

const activeRosterList = computed<PackCharacter[]>(() =>
  rosterTab.value === 'assist' ? allAssists.value : allCharacters.value,
);

const charDlcCount = computed(() => allCharacters.value.filter((c) => Boolean(c.dlc)).length);
const assistDlcCount = computed(() => allAssists.value.filter((c) => Boolean(c.dlc)).length);

const dlcCount = computed(() =>
  rosterTab.value === 'assist' ? assistDlcCount.value : charDlcCount.value,
);
const baseCount = computed(() => activeRosterList.value.length - dlcCount.value);

const filteredCharacters = computed<PackCharacter[]>(() => {
  const q = (rosterSearch.value ?? '').trim().toLowerCase();
  return activeRosterList.value.filter((char) => {
    if (rosterFilter.value === 'base' && char.dlc) return false;
    if (rosterFilter.value === 'dlc' && !char.dlc) return false;
    if (q && !char.name.toLowerCase().includes(q) && !char.slug.toLowerCase().includes(q)) {
      return false;
    }
    return true;
  });
});

const rosterSearchPlaceholder = computed(() =>
  rosterTab.value === 'assist'
    ? t('packsRosterAssistSearchPlaceholder', { role: assistLabel.value.plural.toLowerCase() })
    : t('packsRosterSearchPlaceholder'),
);

const rosterEmptyFilteredText = computed(() =>
  rosterTab.value === 'assist'
    ? t('packsRosterAssistEmptyFiltered', { role: assistLabel.value.plural.toLowerCase() })
    : t('packsRosterEmptyFiltered'),
);

const mapCardItems = (list: PackCharacter[], kind: PackAssetKind) => {
  const installedSet = kind === 'assist' ? installedAssistSlugs.value : installedCharSlugs.value;
  return list.map((character) => {
    const locallyInstalled = installedSet.has(character.slug);
    return {
      character,
      thumbUrl: packRegistry.resolveEntryImageUrl(
        props.pack.id,
        character.slug,
        kind,
        locallyInstalled,
        true,
      ),
      fullUrl: packRegistry.resolveEntryImageUrl(
        props.pack.id,
        character.slug,
        kind,
        locallyInstalled,
        false,
      ),
    };
  });
};

const filteredRosterCards = computed(() => mapCardItems(filteredCharacters.value, rosterTab.value));

const addedDiffSections = computed(() => {
  if (!updateDiff.value) return [];
  const sections: Array<{
    key: string;
    title: string;
    kind: PackAssetKind;
    list: PackCharacter[];
    items: ReturnType<typeof mapCardItems>;
  }> = [];
  if (updateDiff.value.added.length > 0) {
    sections.push({
      key: 'character',
      title: `${t('packsNewCharactersTitle')} (${updateDiff.value.added.length})`,
      kind: 'character',
      list: updateDiff.value.added,
      items: mapCardItems(updateDiff.value.added, 'character'),
    });
  }
  if (updateDiff.value.addedAssists.length > 0) {
    sections.push({
      key: 'assist',
      title: `${t('packsNewAssistsTitle', { role: assistLabel.value.plural })} (${updateDiff.value.addedAssists.length})`,
      kind: 'assist',
      list: updateDiff.value.addedAssists,
      items: mapCardItems(updateDiff.value.addedAssists, 'assist'),
    });
  }
  return sections;
});

const removedDiffSections = computed(() => {
  if (!updateDiff.value) return [];
  const sections: Array<{ key: string; title: string; items: PackCharacter[] }> = [];
  if (updateDiff.value.removed.length > 0) {
    sections.push({
      key: 'character',
      title: t('packsDiffRemovedTitle'),
      items: updateDiff.value.removed,
    });
  }
  if (updateDiff.value.removedAssists.length > 0) {
    sections.push({
      key: 'assist',
      title: t('packsDiffRemovedAssistsTitle', { role: assistLabel.value.plural }),
      items: updateDiff.value.removedAssists,
    });
  }
  return sections;
});

const openPreview = (character: PackCharacter, list: PackCharacter[], kind: PackAssetKind) => {
  emit('previewCharacter', { character, list, kind });
};

const totalDiffAdded = computed(() =>
  updateDiff.value ? updateDiff.value.added.length + updateDiff.value.addedAssists.length : 0,
);
const totalDiffUpdatedArt = computed(() =>
  updateDiff.value
    ? updateDiff.value.updatedArt.length + updateDiff.value.updatedArtAssists.length
    : 0,
);
const totalDiffRemoved = computed(() =>
  updateDiff.value ? updateDiff.value.removed.length + updateDiff.value.removedAssists.length : 0,
);

const formatDelta = (bytes: number): string => {
  if (bytes === 0) return '0 B';
  const formatted = formatPackBytes(Math.abs(bytes));
  return bytes > 0 ? `+${formatted}` : `-${formatted}`;
};

const integrityIssuePaths = computed(() => {
  if (!integrityReport.value) return [];
  return [
    ...integrityReport.value.missingFiles.map((f) => `${t('packsIntegrityMissingTag')}: ${f}`),
    ...integrityReport.value.corruptedFiles.map((f) => `${t('packsIntegrityCorruptedTag')}: ${f}`),
  ];
});
</script>

<template>
  <QCard
    class="glass-panel card-accent-top detail-card dashboard-stagger-3"
    :style="{
      '--card-accent': `linear-gradient(90deg, ${pack.palette.start}, ${pack.palette.end})`,
    }"
  >
    <div class="lt-md q-pa-sm bg-dark-page border-bottom">
      <QBtn
        flat
        dense
        no-caps
        class="flat-back-btn"
        color="primary"
        icon="arrow_back"
        :label="t('packsBackBtn')"
        @click="emit('back')"
      />
    </div>

    <div
      class="detail-banner"
      :class="{ 'detail-banner--loading': heroSrc && !heroError && !heroLoaded }"
      :style="{
        background:
          heroSrc && !heroError
            ? 'var(--bg-subtle)'
            : `linear-gradient(135deg, ${pack.palette.start}, ${pack.palette.end})`,
      }"
    >
      <img
        v-if="heroSrc && !heroError"
        :src="heroSrc"
        class="banner-bg-img"
        :class="{ 'banner-bg-img--loaded': heroLoaded }"
        alt=""
        decoding="async"
        @load="heroLoaded = true"
        @error="heroError = true"
      />
      <div v-if="!(heroSrc && !heroError)" class="banner-noise" />
      <div class="banner-content-layer">
        <div v-if="integrityReport" class="banner-top-pills">
          <div
            class="banner-pill"
            :class="integrityReport.valid ? 'banner-pill--ok' : 'banner-pill--warn'"
          >
            <QIcon :name="integrityReport.valid ? 'verified' : 'warning_amber'" size="14px" />
            <span>
              {{
                integrityReport.valid
                  ? t('packsIntegrityHealthy')
                  : t('packsIntegrityIssuesShort', {
                      count:
                        integrityReport.missingFiles.length + integrityReport.corruptedFiles.length,
                    })
              }}
            </span>
          </div>
        </div>

        <div class="banner-logo-wrap" :class="{ 'align-bottom-left': heroSrc && !heroError }">
          <img
            v-if="logoSrc && !logoError"
            :src="logoSrc"
            class="detail-logo"
            :class="{ 'detail-logo--loaded': logoLoaded }"
            alt=""
            decoding="async"
            @load="logoLoaded = true"
            @error="logoError = true"
          />
          <div v-else class="text-h5 text-weight-bold text-white banner-fallback-title">
            {{ pack.name }}
          </div>
        </div>
      </div>
    </div>

    <div class="pack-action-bar">
      <div class="pack-action-bar__controls">
        <template v-if="isDownloading">
          <QBtn
            unelevated
            no-caps
            class="action-primary-btn"
            color="negative"
            icon="close"
            :label="t('packsCancelBtn')"
            @click="emit('cancel', pack.id)"
          />
          <div class="download-progress-inline">
            <div class="row items-center justify-between text-caption q-mb-xs">
              <span class="text-weight-bold text-white">
                {{
                  downloadState.status === 'fetching-manifest'
                    ? t('packsStatusFetchingManifest')
                    : hasUpdate
                      ? t('packsUpdateBtn')
                      : t('packsStatusDownloading')
                }}
              </span>
              <span class="text-primary text-weight-bold progress-num">
                {{
                  downloadState.status === 'fetching-manifest'
                    ? '...'
                    : `${downloadState.progress}%`
                }}
              </span>
            </div>
            <QLinearProgress
              :value="Math.min(1, Math.max(0, (downloadState.progress || 0) / 100))"
              :indeterminate="downloadState.status === 'fetching-manifest'"
              instant-feedback
              track-color="transparent"
              color="primary"
              size="5px"
              class="download-progress-bar"
            />
          </div>
        </template>

        <template v-else-if="!isInstalled">
          <QBtn
            unelevated
            no-caps
            class="action-primary-btn"
            color="primary"
            icon="download"
            :label="t('packsInstallBtn')"
            @click="emit('download', pack.id)"
          />
        </template>

        <template v-else>
          <QBtn
            v-if="hasUpdate"
            unelevated
            no-caps
            class="action-primary-btn"
            color="secondary"
            icon="sync"
            :label="t('packsUpdateBtn')"
            @click="emit('update', pack.id)"
          />

          <QBtn
            v-if="!isActiveGame"
            :unelevated="!hasUpdate"
            :outline="hasUpdate"
            no-caps
            class="action-primary-btn"
            color="primary"
            icon="tv"
            :label="t('packsUseOnScoreboard')"
            @click="emit('useOnScoreboard', pack)"
          />
          <QBtn
            v-else
            outline
            no-caps
            class="action-secondary-btn"
            color="positive"
            icon="open_in_new"
            :label="t('packsGoToScoreboard')"
            @click="emit('goToScoreboard')"
          />

          <QBtn
            flat
            round
            dense
            icon="more_vert"
            color="grey-3"
            class="maintenance-menu-btn"
            :loading="isVerifying"
          >
            <QTooltip>{{ t('packsMaintenanceMenu') }}</QTooltip>
            <QMenu
              anchor="bottom right"
              self="top right"
              class="glass-panel glass-dropdown maintenance-menu"
            >
              <QList dense style="min-width: 210px">
                <QItem
                  v-close-popup
                  clickable
                  :disable="isVerifying"
                  @click="emit('verify', pack.id)"
                >
                  <QItemSection avatar>
                    <QIcon name="verified_user" size="18px" color="primary" />
                  </QItemSection>
                  <QItemSection>{{ t('packsVerifyIntegrityBtn') }}</QItemSection>
                </QItem>

                <QItem v-close-popup clickable @click="emit('repair', pack.id)">
                  <QItemSection avatar>
                    <QIcon name="build_circle" size="18px" color="warning" />
                  </QItemSection>
                  <QItemSection>{{ t('packsRepairBtn') }}</QItemSection>
                </QItem>

                <QSeparator class="q-my-xs" />

                <QItem
                  v-close-popup
                  clickable
                  class="text-negative"
                  @click="emit('uninstall', pack)"
                >
                  <QItemSection avatar>
                    <QIcon name="delete_outline" size="18px" color="negative" />
                  </QItemSection>
                  <QItemSection>{{ t('packsUninstallBtn') }}</QItemSection>
                </QItem>
              </QList>
            </QMenu>
          </QBtn>
        </template>
      </div>

      <div class="pack-action-bar__metrics">
        <div class="metric-item">
          <div class="metric-item__label">
            <QIcon name="sports_esports" size="12px" class="q-mr-xs" />
            {{ t('packsGameVersion') }}
          </div>
          <div class="metric-item__value">
            <template
              v-if="hasUpdate && installedGameVersion && installedGameVersion !== pack.gameVersion"
            >
              <span class="text-grey-5">v{{ installedGameVersion }}</span>
              <QIcon name="arrow_forward" size="12px" color="secondary" />
              <span class="text-secondary text-weight-bold">v{{ pack.gameVersion }}</span>
            </template>
            <template v-else>
              <span class="text-white text-weight-medium">v{{ pack.gameVersion }}</span>
            </template>
          </div>
        </div>

        <div class="metric-divider" />

        <div class="metric-item">
          <div class="metric-item__label">
            <QIcon name="storage" size="12px" class="q-mr-xs" />
            {{ isInstalled && diskSizeBytes !== null ? t('packsDiskSize') : t('packsTotalSize') }}
          </div>
          <div class="metric-item__value">
            <template
              v-if="
                hasUpdate &&
                installedManifestSize !== null &&
                installedManifestSize !== pack.totalSizeBytes
              "
            >
              <span class="text-grey-5">{{ formatPackBytes(installedManifestSize) }}</span>
              <QIcon name="arrow_forward" size="12px" color="secondary" />
              <span class="text-secondary text-weight-bold">
                {{ formatPackBytes(pack.totalSizeBytes) }}
              </span>
            </template>
            <template v-else>
              <span class="text-white text-weight-medium">
                {{ formatPackBytes(diskSizeBytes ?? pack.totalSizeBytes) }}
              </span>
            </template>
          </div>
        </div>

        <div class="metric-divider" />

        <div class="metric-item">
          <div class="metric-item__label">
            <QIcon name="groups" size="12px" class="q-mr-xs" />
            {{ t('packsCharactersLabel') }}
          </div>
          <div class="metric-item__value">
            <span class="text-white text-weight-medium">
              {{ allCharacters.length || pack.characterCount }}
            </span>
            <span v-if="charDlcCount > 0" class="text-caption text-orange-4">
              ({{ charDlcCount }} DLC)
            </span>
          </div>
        </div>

        <template v-if="hasAssists">
          <div class="metric-divider" />

          <div class="metric-item">
            <div class="metric-item__label">
              <QIcon name="group_add" size="12px" class="q-mr-xs" />
              {{ assistLabel.plural }}
            </div>
            <div class="metric-item__value">
              <span class="text-white text-weight-medium">
                {{ allAssists.length || pack.assistCount }}
              </span>
              <span v-if="assistDlcCount > 0" class="text-caption text-orange-4">
                ({{ assistDlcCount }} DLC)
              </span>
            </div>
          </div>
        </template>

        <div class="metric-divider" />

        <div class="metric-item">
          <div class="metric-item__label">
            <QIcon name="groups_2" size="12px" class="q-mr-xs" />
            {{ t('packsFormatLabel') }}
          </div>
          <div class="metric-item__value">
            <span class="text-white text-weight-medium">{{ formatBadgeText }}</span>
          </div>
        </div>
      </div>
    </div>

    <QCardSection class="q-pa-lg q-pt-md">
      <div
        v-if="downloadState.status === 'error'"
        class="status-banner status-banner--error q-mb-md"
      >
        <QIcon name="error_outline" size="20px" color="negative" />
        <div class="col">
          <div class="text-weight-bold text-red-2">
            {{ t('packsStatusError') }}
          </div>
          <div class="text-caption text-red-1">
            {{ downloadState.error }}
          </div>
        </div>
        <QBtn
          flat
          dense
          no-caps
          color="red-2"
          icon="refresh"
          :label="t('packsRetry')"
          @click="isInstalled ? emit('update', pack.id) : emit('download', pack.id)"
        />
      </div>

      <div
        v-if="integrityReport && !integrityReport.valid"
        class="status-banner status-banner--warning q-mb-md"
      >
        <QIcon name="warning_amber" size="20px" color="warning" class="q-mt-xs" />
        <div class="col">
          <div class="text-weight-bold text-amber-2">
            {{ t('packsIntegrityWarningTitle') }}
          </div>
          <div class="text-caption text-grey-3 q-mb-xs">
            {{
              t('packsIntegrityWarningDesc', {
                missing: integrityReport.missingFiles.length,
                corrupted: integrityReport.corruptedFiles.length,
              })
            }}
          </div>
          <div class="integrity-file-list">
            <span
              v-for="item in integrityIssuePaths.slice(0, 6)"
              :key="item"
              class="integrity-file-chip"
            >
              {{ item }}
            </span>
            <span v-if="integrityIssuePaths.length > 6" class="integrity-file-chip">
              +{{ integrityIssuePaths.length - 6 }}
            </span>
          </div>
        </div>
        <QBtn
          unelevated
          dense
          no-caps
          color="warning"
          text-color="dark"
          icon="build_circle"
          :label="t('packsRepairBtn')"
          @click="emit('repair', pack.id)"
        />
      </div>

      <div v-if="hasUpdate" class="update-diff-card q-mb-lg">
        <div class="row items-center justify-between q-gutter-sm q-mb-sm">
          <div class="row items-center q-gutter-xs text-subtitle2 text-weight-bold text-white">
            <QIcon name="new_releases" size="18px" color="secondary" />
            <span>{{ t('packsUpdateDiffTitle') }}</span>
          </div>
          <div v-if="updateDiff" class="row items-center q-gutter-xs">
            <QBadge v-if="totalDiffAdded > 0" color="positive" text-color="white">
              +{{ totalDiffAdded }} {{ t('packsDiffAdded') }}
            </QBadge>
            <QBadge v-if="totalDiffUpdatedArt > 0" color="info" text-color="dark">
              {{ totalDiffUpdatedArt }} {{ t('packsDiffUpdatedArt') }}
            </QBadge>
            <QBadge v-if="totalDiffRemoved > 0" color="negative" text-color="white">
              -{{ totalDiffRemoved }} {{ t('packsDiffRemoved') }}
            </QBadge>
            <QBadge color="grey-8" text-color="grey-2">
              {{ formatDelta(updateDiff.sizeDeltaBytes) }}
            </QBadge>
          </div>
        </div>

        <div
          v-if="isLoadingRemoteManifest"
          class="row items-center q-gutter-sm text-caption text-grey-4 q-py-xs"
        >
          <QSpinnerColor size="16px" color="secondary" />
          <span>{{ t('packsLoadingUpdateDiff') }}</span>
        </div>

        <template v-else-if="updateDiff">
          <div v-for="section in addedDiffSections" :key="`added-${section.key}`" class="q-mt-sm">
            <div class="text-caption text-grey-4 q-mb-xs text-weight-medium">
              {{ section.title }}
            </div>
            <div class="roster-grid roster-grid--compact">
              <PackRosterCard
                v-for="item in section.items"
                :key="`added-${section.key}-${item.character.slug}`"
                :character="item.character"
                :thumb-url="item.thumbUrl"
                :full-url="item.fullUrl"
                :palette="pack.palette"
                is-new
                compact
                @select="openPreview($event, section.list, section.kind)"
              />
            </div>
          </div>

          <div
            v-if="updateDiff.updatedArt.length > 0 || updateDiff.updatedArtAssists.length > 0"
            class="q-mt-sm"
          >
            <div class="text-caption text-grey-4 q-mb-xs text-weight-medium">
              {{ t('packsDiffUpdatedArtTitle') }}
            </div>
            <div class="diff-chips">
              <QChip
                v-for="char in updateDiff.updatedArt"
                :key="`upd-char-${char.slug}`"
                dense
                size="sm"
                color="info"
                text-color="dark"
                icon="palette"
              >
                {{ char.name }}
              </QChip>
              <QChip
                v-for="char in updateDiff.updatedArtAssists"
                :key="`upd-assist-${char.slug}`"
                dense
                size="sm"
                color="info"
                text-color="dark"
                icon="group_add"
              >
                {{ char.name }} ({{ assistLabel.singular }})
              </QChip>
            </div>
          </div>

          <div v-for="section in removedDiffSections" :key="`rem-${section.key}`" class="q-mt-sm">
            <div class="text-caption text-grey-4 q-mb-xs text-weight-medium">
              {{ section.title }}
            </div>
            <div class="diff-chips">
              <QChip
                v-for="char in section.items"
                :key="`rem-${section.key}-${char.slug}`"
                dense
                size="sm"
                color="negative"
                text-color="white"
                icon="remove_circle_outline"
              >
                {{ char.name }}
              </QChip>
            </div>
          </div>

          <div
            v-if="totalDiffAdded === 0 && totalDiffUpdatedArt === 0 && totalDiffRemoved === 0"
            class="text-caption text-grey-4"
          >
            {{ t('packsDiffMetadataOnly') }}
          </div>
        </template>
      </div>

      <div class="roster-section">
        <div class="roster-toolbar q-mb-md">
          <div class="row items-center q-gutter-sm">
            <div v-if="allAssists.length > 0" class="roster-segmented" role="tablist">
              <button
                type="button"
                role="tab"
                :aria-selected="rosterTab === 'character'"
                class="roster-segmented__btn"
                :class="{ 'is-active': rosterTab === 'character' }"
                @click="rosterTab = 'character'"
              >
                <span>{{ t('packsRosterTabPlayable') }}</span>
                <span class="roster-segmented__count">{{ allCharacters.length }}</span>
              </button>
              <button
                type="button"
                role="tab"
                :aria-selected="rosterTab === 'assist'"
                class="roster-segmented__btn roster-segmented__btn--assist"
                :class="{ 'is-active': rosterTab === 'assist' }"
                @click="rosterTab = 'assist'"
              >
                <span>{{ assistLabel.plural }}</span>
                <span class="roster-segmented__count">{{ allAssists.length }}</span>
              </button>
            </div>
            <div v-else class="text-subtitle1 text-weight-bold text-white">
              {{ t('packsRosterTitle') }}
            </div>
            <QBadge
              v-if="
                allAssists.length === 0 || filteredCharacters.length !== activeRosterList.length
              "
              color="grey-8"
              text-color="grey-3"
              rounded
            >
              {{
                filteredCharacters.length === activeRosterList.length
                  ? activeRosterList.length || pack.characterCount
                  : `${filteredCharacters.length} / ${activeRosterList.length}`
              }}
            </QBadge>
          </div>

          <div v-if="activeRosterList.length > 0" class="roster-toolbar__filters">
            <QInput
              v-model="rosterSearch"
              dense
              outlined
              clearable
              clear-value=""
              debounce="120"
              color="primary"
              class="desk-field desk-field--compact roster-search-input"
              :placeholder="rosterSearchPlaceholder"
            >
              <template #prepend>
                <QIcon name="search" size="15px" />
              </template>
            </QInput>

            <div v-if="dlcCount > 0" class="roster-segmented" role="tablist">
              <button
                type="button"
                role="tab"
                :aria-selected="rosterFilter === 'all'"
                class="roster-segmented__btn"
                :class="{ 'is-active': rosterFilter === 'all' }"
                @click="rosterFilter = 'all'"
              >
                <span>{{ t('packsRosterFilterAll') }}</span>
                <span class="roster-segmented__count">{{ activeRosterList.length }}</span>
              </button>
              <button
                type="button"
                role="tab"
                :aria-selected="rosterFilter === 'base'"
                class="roster-segmented__btn"
                :class="{ 'is-active': rosterFilter === 'base' }"
                @click="rosterFilter = 'base'"
              >
                <span>{{ t('packsRosterFilterBase') }}</span>
                <span class="roster-segmented__count">{{ baseCount }}</span>
              </button>
              <button
                type="button"
                role="tab"
                :aria-selected="rosterFilter === 'dlc'"
                class="roster-segmented__btn roster-segmented__btn--dlc"
                :class="{ 'is-active': rosterFilter === 'dlc' }"
                @click="rosterFilter = 'dlc'"
              >
                <span>DLC</span>
                <span class="roster-segmented__count">{{ dlcCount }}</span>
              </button>
            </div>
          </div>
        </div>

        <div v-if="isLoadingManifest" class="flex flex-center q-py-lg">
          <QSpinnerColor color="primary" size="2em" />
        </div>

        <div
          v-else-if="manifest && filteredCharacters.length === 0"
          class="q-pa-lg text-center text-grey-5"
        >
          <QIcon name="search_off" size="32px" class="q-mb-xs" />
          <div class="text-caption">
            {{ rosterEmptyFilteredText }}
          </div>
        </div>

        <div v-else-if="manifest" class="roster-grid">
          <PackRosterCard
            v-for="item in filteredRosterCards"
            :key="`${rosterTab}-${item.character.slug}`"
            :character="item.character"
            :thumb-url="item.thumbUrl"
            :full-url="item.fullUrl"
            :palette="pack.palette"
            lazy
            @select="openPreview($event, filteredCharacters, rosterTab)"
          />
        </div>
      </div>
    </QCardSection>
  </QCard>
</template>

<style scoped>
.detail-banner {
  height: 248px;
  position: relative;
  overflow: hidden;
  border-bottom: 1px solid var(--border-subtle);
  display: flex;
  flex-direction: column;
  align-items: stretch;
  transform: translateZ(0);
}

.detail-banner--loading::before {
  content: '';
  position: absolute;
  inset: 0;
  z-index: 1;
  background: linear-gradient(
    90deg,
    transparent 0%,
    rgba(255, 255, 255, 0.04) 40%,
    rgba(255, 255, 255, 0.08) 50%,
    rgba(255, 255, 255, 0.04) 60%,
    transparent 100%
  );
  background-size: 200% 100%;
  animation: shimmer 1.5s ease-in-out infinite;
  pointer-events: none;
}

@keyframes shimmer {
  0% {
    background-position: 200% 0;
  }
  100% {
    background-position: -200% 0;
  }
}

.banner-bg-img {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
  z-index: 0;
  opacity: 0;
  transition: opacity 0.3s ease;
}

.banner-bg-img--loaded {
  opacity: 1;
}

.banner-content-layer {
  position: relative;
  z-index: 1;
  flex: 1;
  display: flex;
  flex-direction: column;
  background: linear-gradient(
    0deg,
    rgba(18, 18, 24, 0.96) 0%,
    rgba(18, 18, 24, 0.6) 24%,
    transparent 68%
  );
}

.banner-top-pills {
  position: absolute;
  top: 12px;
  right: 12px;
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
  justify-content: flex-end;
  z-index: 2;
}

.banner-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 4px 10px;
  border-radius: 999px;
  font-size: 0.72rem;
  font-weight: 600;
  backdrop-filter: blur(8px);
  border: 1px solid rgba(255, 255, 255, 0.14);
}

.banner-pill--ok {
  background: rgba(34, 197, 94, 0.18);
  color: #bbf7d0;
  border-color: rgba(34, 197, 94, 0.35);
}

.banner-pill--warn {
  background: rgba(245, 158, 11, 0.22);
  color: #fde68a;
  border-color: rgba(245, 158, 11, 0.45);
}

.banner-noise {
  position: absolute;
  inset: 0;
  background-image: url("data:image/svg+xml,%3Csvg viewBox='0 0 200 200' xmlns='http://www.w3.org/2000/svg'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='0.65' numOctaves='3' stitchTiles='stitch'/%3E%3C/filter%3E%3Crect width='100%25' height='100%25' filter='url(%23n)' opacity='0.08'/%3E%3C/svg%3E");
  pointer-events: none;
  z-index: 0;
}

.banner-logo-wrap {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 20px;
}

.banner-logo-wrap.align-bottom-left {
  align-items: flex-end;
  justify-content: flex-start;
  padding-bottom: 16px;
}

.detail-logo {
  max-width: 260px;
  max-height: 110px;
  width: auto;
  height: auto;
  object-fit: contain;
  filter: drop-shadow(0 4px 16px rgba(0, 0, 0, 0.8));
  opacity: 0;
  transition: opacity 0.3s ease;
}

.detail-logo--loaded {
  opacity: 1;
}

.align-bottom-left .detail-logo {
  max-width: 280px;
  max-height: 124px;
}

.banner-fallback-title {
  text-shadow: 0 2px 12px rgba(0, 0, 0, 0.7);
}

.pack-action-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px 16px;
  padding: 12px 20px;
  background: rgba(255, 255, 255, 0.025);
  border-bottom: 1px solid var(--border-subtle);
}

.pack-action-bar__controls {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
}

.pack-action-bar__metrics {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 10px 14px;
}

.action-primary-btn,
.action-secondary-btn {
  font-size: 0.8rem;
  font-weight: 700;
  letter-spacing: 0.03em;
  min-height: 36px;
  padding: 0 14px;
}

.maintenance-menu-btn {
  background: rgba(255, 255, 255, 0.05);
  border: 1px solid var(--border-subtle);
}

.maintenance-menu-btn:hover {
  background: rgba(255, 255, 255, 0.1);
}

.download-progress-inline {
  min-width: 190px;
}

.download-progress-bar {
  border-radius: 999px;
  background: var(--bg-subtle);
}

.progress-num {
  font-variant-numeric: tabular-nums;
}

.metric-item {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.metric-item__label {
  display: flex;
  align-items: center;
  font-size: 0.65rem;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.08em;
  color: var(--text-muted);
  white-space: nowrap;
}

.metric-item__value {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: 0.84rem;
  white-space: nowrap;
}

.metric-divider {
  width: 1px;
  height: 24px;
  background: var(--border-subtle);
}

.status-banner {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  padding: 12px 14px;
  border-radius: 10px;
  border: 1px solid transparent;
}

.status-banner--error {
  background: rgba(239, 68, 68, 0.12);
  border-color: rgba(239, 68, 68, 0.3);
}

.status-banner--warning {
  background: rgba(245, 158, 11, 0.11);
  border-color: rgba(245, 158, 11, 0.35);
}

.integrity-file-list {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  margin-top: 6px;
}

.integrity-file-chip {
  font-size: 0.68rem;
  font-family: monospace;
  padding: 2px 6px;
  border-radius: 4px;
  background: rgba(0, 0, 0, 0.3);
  color: #fde68a;
}

.update-diff-card {
  padding: 14px 16px;
  border-radius: 12px;
  background: rgba(255, 255, 255, 0.03);
  border: 1px solid rgba(33, 186, 69, 0.28);
}

.diff-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

.roster-toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.roster-toolbar__filters {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.roster-search-input {
  width: 190px;
}

.roster-segmented {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  height: 34px;
  padding: 3px;
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
}

.roster-segmented__btn {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 26px;
  padding: 0 9px;
  border-radius: 6px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-muted);
  font-size: 0.72rem;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition:
    background-color 0.14s ease,
    color 0.14s ease,
    border-color 0.14s ease;
}

.roster-segmented__btn:hover:not(.is-active) {
  background: rgba(255, 255, 255, 0.05);
  color: var(--text-base);
}

.roster-segmented__btn.is-active {
  background: var(--bg-primary-transparent);
  border-color: rgba(230, 107, 60, 0.45);
  color: var(--q-primary);
}

.roster-segmented__btn--dlc.is-active {
  background: rgba(255, 152, 0, 0.16);
  border-color: rgba(255, 152, 0, 0.45);
  color: #ffb74d;
}

.roster-segmented__btn--assist.is-active {
  background: color-mix(in srgb, var(--q-info) 16%, transparent);
  border-color: color-mix(in srgb, var(--q-info) 45%, transparent);
  color: var(--q-info);
}

.roster-segmented__count {
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
  font-size: 0.66rem;
  opacity: 0.85;
}

.roster-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(116px, 1fr));
  gap: 12px;
}

.roster-grid--compact {
  grid-template-columns: repeat(auto-fill, minmax(96px, 1fr));
  gap: 8px;
}
</style>
