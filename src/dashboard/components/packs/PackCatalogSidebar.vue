<script setup lang="ts">
import { computed, reactive } from 'vue';
import { formatPackBytes } from '@/shared/packs';
import type { PackRegistryEntry, PackSortMode } from '@/types/packs';
import { t } from '../../i18n';
import { usePacksStore } from '../../stores/packs';

defineOptions({ name: 'PackCatalogSidebar' });

interface Props {
  packs: PackRegistryEntry[];
  selectedPackId: string | null;
  searchQuery: string;
  filterTab: 'all' | 'installed' | 'available' | 'updates';
  sortMode: PackSortMode;
  counts: {
    all: number;
    installed: number;
    available: number;
    updates: number;
  };
}

const props = defineProps<Props>();

const emit = defineEmits<{
  'update:searchQuery': [value: string];
  'update:filterTab': [value: 'all' | 'installed' | 'available' | 'updates'];
  'update:sortMode': [value: PackSortMode];
  select: [packId: string];
  download: [packId: string];
  update: [packId: string];
  cancel: [packId: string];
}>();

const packRegistry = usePacksStore();
const headerError = reactive<Record<string, boolean>>({});

const searchModel = computed({
  get: () => props.searchQuery,
  set: (val: string | null) => emit('update:searchQuery', val ?? ''),
});

const tabModel = computed({
  get: () => props.filterTab,
  set: (val: 'all' | 'installed' | 'available' | 'updates') => emit('update:filterTab', val),
});

const sortModel = computed({
  get: () => props.sortMode,
  set: (val: PackSortMode) => emit('update:sortMode', val),
});

const sortOptions = computed(() => [
  { label: t('packsSortDefault'), value: 'default' as PackSortMode },
  { label: t('packsSortName'), value: 'name' as PackSortMode },
  { label: t('packsSortSize'), value: 'size' as PackSortMode },
  { label: t('packsSortCharacters'), value: 'characters' as PackSortMode },
]);

const installedPackIdSet = computed(() => new Set(packRegistry.installedPackIds));

const isInstalled = (packId: string) => installedPackIdSet.value.has(packId);
const hasUpdate = (packId: string) => Boolean(packRegistry.availableUpdates[packId]);
const isDownloading = (packId: string) => {
  const status = packRegistry.getDownloadState(packId).status;
  return status === 'downloading' || status === 'fetching-manifest';
};
const hasIntegrityIssue = (packId: string) =>
  packRegistry.integrityReports[packId] !== undefined &&
  !packRegistry.integrityReports[packId].valid;

const getPackDisplaySize = (pack: PackRegistryEntry) => {
  const diskBytes = isInstalled(pack.id) ? packRegistry.getPackDiskSize(pack.id) : null;
  return formatPackBytes(diskBytes ?? pack.totalSizeBytes);
};

const getPackAssistPlural = (pack: PackRegistryEntry): string =>
  packRegistry.resolveLocalizedAssistLabel(pack.assistLabel).plural;
</script>

<template>
  <QCard class="glass-panel card-accent-top filter-card q-mb-md dashboard-stagger-1">
    <QCardSection class="q-pb-sm">
      <div class="row items-center q-col-gutter-sm">
        <div class="col">
          <QInput
            v-model="searchModel"
            dense
            outlined
            debounce="120"
            color="primary"
            class="desk-field desk-field--compact"
            :placeholder="t('packsSearchPlaceholder')"
            clearable
            clear-value=""
          >
            <template #prepend>
              <QIcon name="search" size="15px" />
            </template>
          </QInput>
        </div>
        <div class="col-auto">
          <QSelect
            v-model="sortModel"
            :options="sortOptions"
            dense
            outlined
            emit-value
            map-options
            options-dense
            color="primary"
            popup-content-class="glass-panel glass-dropdown"
            class="desk-field desk-field--compact sort-select"
            :aria-label="t('packsSortLabel')"
          >
            <template #prepend>
              <QIcon name="sort" size="15px" />
            </template>
          </QSelect>
        </div>
      </div>
    </QCardSection>

    <QCardSection class="q-pt-none q-pb-sm">
      <div class="catalog-segmented" role="tablist">
        <button
          type="button"
          role="tab"
          :aria-selected="tabModel === 'all'"
          class="catalog-segmented__btn"
          :class="{ 'is-active': tabModel === 'all' }"
          @click="tabModel = 'all'"
        >
          <span class="ellipsis">{{ t('packsFilterAll') }}</span>
          <span class="catalog-segmented__count">{{ counts.all }}</span>
        </button>
        <button
          type="button"
          role="tab"
          :aria-selected="tabModel === 'installed'"
          class="catalog-segmented__btn"
          :class="{ 'is-active': tabModel === 'installed' }"
          @click="tabModel = 'installed'"
        >
          <span class="ellipsis">{{ t('packsFilterInstalled') }}</span>
          <span class="catalog-segmented__count catalog-segmented__count--positive">
            {{ counts.installed }}
          </span>
        </button>
        <button
          type="button"
          role="tab"
          :aria-selected="tabModel === 'available'"
          class="catalog-segmented__btn"
          :class="{ 'is-active': tabModel === 'available' }"
          @click="tabModel = 'available'"
        >
          <span class="ellipsis">{{ t('packsFilterAvailable') }}</span>
          <span class="catalog-segmented__count">{{ counts.available }}</span>
        </button>
        <button
          type="button"
          role="tab"
          :aria-selected="tabModel === 'updates'"
          class="catalog-segmented__btn"
          :class="{ 'is-active': tabModel === 'updates' }"
          @click="tabModel = 'updates'"
        >
          <span class="ellipsis">{{ t('packsFilterUpdates') }}</span>
          <span
            v-if="counts.updates > 0"
            class="catalog-segmented__count catalog-segmented__count--updates"
          >
            {{ counts.updates }}
          </span>
        </button>
      </div>
    </QCardSection>
  </QCard>

  <QCard class="glass-panel list-card dashboard-stagger-2">
    <div v-if="packs.length === 0" class="q-pa-xl text-center text-grey-6">
      <QIcon name="inventory_2" size="48px" class="q-mb-sm" />
      <div>{{ t('packsNoPacksFound') }}</div>
    </div>

    <QList v-else separator>
      <QItem
        v-for="pack in packs"
        :key="pack.id"
        clickable
        :active="selectedPackId === pack.id"
        active-class="selected-pack-item"
        class="pack-item"
        @click="emit('select', pack.id)"
      >
        <QItemSection avatar>
          <div
            class="pack-mini-banner"
            :style="{
              background: headerError[pack.id]
                ? `linear-gradient(135deg, ${pack.palette.start}cc, ${pack.palette.end}cc)`
                : 'var(--bg-subtle)',
            }"
          >
            <img
              v-if="!headerError[pack.id]"
              :src="
                isInstalled(pack.id)
                  ? packRegistry.getLocalHeaderUrl(pack.id)
                  : packRegistry.getPackHeaderUrl(pack.id)
              "
              class="pack-mini-header img-fade-in"
              alt=""
              loading="lazy"
              decoding="async"
              @error="headerError[pack.id] = true"
            />
            <img
              v-if="headerError[pack.id]"
              :src="
                isInstalled(pack.id)
                  ? packRegistry.getLocalLogoUrl(pack.id)
                  : packRegistry.getPackLogoUrl(pack.id)
              "
              class="pack-mini-logo img-fade-in"
              alt=""
              loading="lazy"
              decoding="async"
              @error="($event.target as HTMLImageElement).style.display = 'none'"
            />
            <QIcon
              v-if="headerError[pack.id]"
              name="sports_esports"
              size="20px"
              color="white"
              class="pack-mini-icon"
            />
          </div>
        </QItemSection>

        <QItemSection class="min-w-0">
          <QItemLabel class="text-weight-medium text-white row items-center no-wrap q-gutter-xs">
            <span class="ellipsis">{{ pack.name }}</span>
            <QIcon
              v-if="hasIntegrityIssue(pack.id)"
              name="warning_amber"
              color="warning"
              size="16px"
            >
              <QTooltip>{{ t('packsIntegrityIssueBadge') }}</QTooltip>
            </QIcon>
          </QItemLabel>
          <QItemLabel caption class="text-grey-5 row items-center q-gutter-xs">
            <span
              >v{{
                packRegistry.availableUpdates[pack.id]?.installedVersion ?? pack.gameVersion
              }}</span
            >
            <span class="text-grey-7">·</span>
            <span>{{ pack.characterCount }} {{ t('packsManifestCharacters') }}</span>
            <template v-if="pack.assistCount && pack.assistCount > 0">
              <span class="text-grey-7">·</span>
              <span>{{ pack.assistCount }} {{ getPackAssistPlural(pack) }}</span>
            </template>
            <span class="text-grey-7">·</span>
            <span>{{ getPackDisplaySize(pack) }}</span>
          </QItemLabel>
        </QItemSection>

        <QItemSection side>
          <div class="row items-center no-wrap q-gutter-xs">
            <template v-if="isDownloading(pack.id)">
              <QSpinnerColor size="14px" color="primary" />
              <span class="text-caption text-primary text-weight-bold progress-num">
                {{
                  packRegistry.getDownloadState(pack.id).status === 'fetching-manifest'
                    ? '...'
                    : `${packRegistry.getDownloadState(pack.id).progress}%`
                }}
              </span>
              <QBtn
                flat
                round
                dense
                size="xs"
                icon="close"
                color="grey-4"
                @click.stop="emit('cancel', pack.id)"
              >
                <QTooltip>{{ t('packsCancelBtn') }}</QTooltip>
              </QBtn>
            </template>

            <template v-else>
              <QBadge
                v-if="hasUpdate(pack.id)"
                color="secondary"
                text-color="white"
                class="text-weight-bold status-pill"
              >
                {{ t('packsStatusUpdateShort') }}
              </QBadge>
              <QBadge
                v-else-if="isInstalled(pack.id)"
                color="positive"
                class="text-weight-bold status-pill"
              >
                {{ t('packsStatusInstalled') }}
              </QBadge>
              <QBadge v-else color="grey-8" text-color="grey-4" class="status-pill">
                {{ t('packsStatusAvailable') }}
              </QBadge>

              <QBtn
                v-if="hasUpdate(pack.id)"
                flat
                round
                dense
                size="sm"
                icon="sync"
                color="secondary"
                class="quick-row-btn"
                @click.stop="emit('update', pack.id)"
              >
                <QTooltip>{{ t('packsUpdateBtn') }}</QTooltip>
              </QBtn>
              <QBtn
                v-else-if="!isInstalled(pack.id)"
                flat
                round
                dense
                size="sm"
                icon="download"
                color="primary"
                class="quick-row-btn"
                @click.stop="emit('download', pack.id)"
              >
                <QTooltip>{{ t('packsInstallBtn') }}</QTooltip>
              </QBtn>
            </template>
          </div>
        </QItemSection>
      </QItem>
    </QList>
  </QCard>
</template>

<style scoped lang="scss">
.filter-card,
.list-card {
  border-radius: 10px !important;
}

.sort-select {
  min-width: 132px;
}

.catalog-segmented {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 4px;
  padding: 3px;
  border-radius: 9px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
}

.catalog-segmented__btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  height: 28px;
  padding: 0 6px;
  min-width: 0;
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

.catalog-segmented__count {
  font-family: var(--font-mono);
  font-variant-numeric: tabular-nums;
  font-size: 0.65rem;
  padding: 1px 5px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.07);
  color: inherit;
  flex-shrink: 0;

  &--positive {
    color: #81c784;
  }

  &--updates {
    background: rgba(38, 166, 154, 0.24);
    color: #80cbc4;
  }
}

.pack-item {
  transition: background-color 0.15s ease;
  padding-top: 10px;
  padding-bottom: 10px;
  content-visibility: auto;
  contain-intrinsic-size: auto 66px;
}

.pack-item:hover {
  background-color: rgba(255, 255, 255, 0.04);
}

.selected-pack-item {
  background-color: rgba(0, 0, 0, 0.24);
  border-left: 3px solid var(--q-primary);
}

.pack-mini-banner {
  width: 108px;
  height: 46px;
  border-radius: 6px;
  position: relative;
  overflow: hidden;
  display: flex;
  align-items: center;
  justify-content: center;
  border: 1px solid var(--border-subtle);
  flex-shrink: 0;
}

.pack-mini-header {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.pack-mini-logo {
  width: 100%;
  height: 100%;
  object-fit: contain;
  padding: 6px 8px;
  filter: drop-shadow(0 1px 3px rgba(0, 0, 0, 0.5));
}

.pack-mini-icon {
  position: absolute;
  opacity: 0.14;
}

.status-pill {
  font-size: 0.68rem;
  padding: 3px 7px;
}

.progress-num {
  font-variant-numeric: tabular-nums;
  min-width: 30px;
  text-align: right;
}

.quick-row-btn {
  opacity: 0.72;
  transition:
    opacity 0.15s ease,
    transform 0.15s ease;
}

.pack-item:hover .quick-row-btn {
  opacity: 1;
}

.quick-row-btn:hover {
  transform: scale(1.08);
}

.min-w-0 {
  min-width: 0;
}
</style>
