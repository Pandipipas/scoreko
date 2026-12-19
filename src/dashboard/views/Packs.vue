<script setup lang="ts">
import { useHead } from '@unhead/vue';
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import type {
  PackAssetKind,
  PackCharacter,
  PackManifest,
  PackRegistryEntry,
  PackSortMode,
} from '@/types/packs';
import { installedPacksRevision } from '@/bridge/characters';
import { appBridge } from '@/bridge/client';
import { formatPackBytes } from '@/shared/packs';
import { t } from '../i18n';
import { usePacksStore } from '../stores/packs';
import { useScoreboardStore } from '../stores/scoreboard';
import { useConfirmDialog } from '../composables/useConfirmDialog';
import { useDashboardUi } from '../composables/useDashboardUi';
import { useNotify } from '../composables/useNotify';
import PackCatalogSidebar from '../components/packs/PackCatalogSidebar.vue';
import PackDetailPanel from '../components/packs/PackDetailPanel.vue';
import PackCharacterLightbox from '../components/packs/PackCharacterLightbox.vue';

defineOptions({ name: 'PacksView' });
useHead(() => ({ title: t('menuPacks') }));

const route = useRoute();
const router = useRouter();
const packRegistry = usePacksStore();
const scoreboardStore = useScoreboardStore();
const { confirmAction } = useConfirmDialog();
const ux = useDashboardUi();
const { notifySuccess, notifyError } = useNotify();

const searchQuery = ref(typeof route.query.q === 'string' ? route.query.q : '');
const filterTab = ref<'all' | 'installed' | 'available' | 'updates'>('all');
const sortMode = ref<PackSortMode>('default');
const selectedPackId = ref<string | null>(null);
const tourAutoSelectedPack = ref(false);

watch(
  () => ux.activeTourStepId.value,
  (stepId) => {
    if (stepId === 'packs-detail') {
      if (!selectedPackId.value && filteredPacks.value.length > 0) {
        selectedPackId.value = filteredPacks.value[0]!.id;
        tourAutoSelectedPack.value = true;
      }
      return;
    }
    if (tourAutoSelectedPack.value) {
      selectedPackId.value = null;
      tourAutoSelectedPack.value = false;
    }
  },
);

const selectedManifest = ref<PackManifest | null>(null);
const remoteManifest = ref<PackManifest | null>(null);
const isLoadingManifest = ref(false);
const isLoadingRemoteManifest = ref(false);

const isImagePreviewOpen = ref(false);
const lightboxCharacters = ref<PackCharacter[]>([]);
const lightboxIndex = ref(0);
const lightboxKind = ref<PackAssetKind>('character');

watch(
  () => route.query.q,
  (nextQuery) => {
    if (typeof nextQuery === 'string') {
      searchQuery.value = nextQuery;
    }
  },
);

const activeScoreboardGame = computed(() => scoreboardStore.scoreboard.game);

const installedPackIdSet = computed(() => new Set(packRegistry.installedPackIds));

const selectedManifestCharSlugs = computed(
  () => new Set(selectedManifest.value?.characters.map((c) => c.slug) ?? []),
);

const selectedManifestAssistSlugs = computed(
  () => new Set(selectedManifest.value?.assists?.map((c) => c.slug) ?? []),
);

const selectedAssistSingular = computed(
  () =>
    packRegistry.resolveLocalizedAssistLabel(
      selectedManifest.value?.assistLabel ?? selectedPack.value?.assistLabel,
    ).singular,
);

const totalCount = computed(() => packRegistry.registry?.packs.length ?? 0);
const installedCount = computed(() => packRegistry.installedPackIds.length);
const availableCount = computed(() => Math.max(0, totalCount.value - installedCount.value));
const updateCount = computed(() => packRegistry.updateCount);

const totalDiskBytes = computed(() => {
  if (packRegistry.storageInfo) {
    return packRegistry.storageInfo.totalBytes;
  }
  if (!packRegistry.registry) return 0;
  const installedSet = installedPackIdSet.value;
  return packRegistry.registry.packs
    .filter((p) => installedSet.has(p.id))
    .reduce((sum, p) => sum + p.totalSizeBytes, 0);
});

const selectedPack = computed<PackRegistryEntry | null>(() => {
  if (!packRegistry.registry || !selectedPackId.value) return null;
  return packRegistry.registry.packs.find((p) => p.id === selectedPackId.value) || null;
});

const isSelectedPackInstalled = computed(() =>
  Boolean(selectedPack.value && installedPackIdSet.value.has(selectedPack.value.id)),
);

const filteredPacks = computed<PackRegistryEntry[]>(() => {
  if (!packRegistry.registry) return [];

  const installedSet = installedPackIdSet.value;
  const query = searchQuery.value.trim().toLowerCase();
  const filtered = packRegistry.registry.packs.filter((pack) => {
    const matchesQuery =
      !query || pack.name.toLowerCase().includes(query) || pack.id.toLowerCase().includes(query);
    if (!matchesQuery) return false;

    const isInstalled = installedSet.has(pack.id);
    const hasUpdate = Boolean(packRegistry.availableUpdates[pack.id]);

    if (filterTab.value === 'installed') return isInstalled;
    if (filterTab.value === 'available') return !isInstalled;
    if (filterTab.value === 'updates') return hasUpdate;
    return true;
  });

  const sorted = [...filtered];
  sorted.sort((a, b) => {
    if (sortMode.value === 'name') {
      return a.name.localeCompare(b.name);
    }
    if (sortMode.value === 'size') {
      const aSize = packRegistry.getPackDiskSize(a.id) ?? a.totalSizeBytes;
      const bSize = packRegistry.getPackDiskSize(b.id) ?? b.totalSizeBytes;
      return bSize - aSize || a.name.localeCompare(b.name);
    }
    if (sortMode.value === 'characters') {
      const aTotal = a.characterCount + (a.assistCount ?? 0);
      const bTotal = b.characterCount + (b.assistCount ?? 0);
      return bTotal - aTotal || a.name.localeCompare(b.name);
    }

    // sort order: current scoreboard game, then updates, installed, and A-Z
    const rank = (pack: PackRegistryEntry): number => {
      if (activeScoreboardGame.value && pack.name === activeScoreboardGame.value) return 0;
      if (packRegistry.availableUpdates[pack.id]) return 1;
      if (installedSet.has(pack.id)) return 2;
      return 3;
    };
    return rank(a) - rank(b) || a.name.localeCompare(b.name);
  });

  return sorted;
});

const loadManifests = () => {
  const newId = selectedPackId.value;
  if (!newId) {
    selectedManifest.value = null;
    remoteManifest.value = null;
    return;
  }

  selectedManifest.value = null;
  remoteManifest.value = null;
  isLoadingManifest.value = true;
  void appBridge
    .sendMessage<PackManifest>('getPackManifest', newId)
    .then((result) => {
      if (selectedPackId.value !== newId) return;
      selectedManifest.value = result;
    })
    .catch((err) => {
      if (selectedPackId.value !== newId) return;
      console.error(`[PacksView] Error loading manifest for "${newId}":`, err);
      selectedManifest.value = null;
      notifyError(t('packsManifestLoadError'));
    })
    .finally(() => {
      if (selectedPackId.value === newId) {
        isLoadingManifest.value = false;
      }
    });

  if (packRegistry.availableUpdates[newId]) {
    isLoadingRemoteManifest.value = true;
    void appBridge
      .sendMessage<PackManifest>('getRemotePackManifest', newId)
      .then((result) => {
        if (selectedPackId.value !== newId) return;
        remoteManifest.value = result;
      })
      .catch((err) => {
        if (selectedPackId.value !== newId) return;
        console.error(`[PacksView] Error loading remote manifest for "${newId}":`, err);
      })
      .finally(() => {
        if (selectedPackId.value === newId) {
          isLoadingRemoteManifest.value = false;
        }
      });
  } else {
    remoteManifest.value = null;
    isLoadingRemoteManifest.value = false;
  }
};

watch(selectedPackId, loadManifests, { immediate: true });

watch(
  () => (selectedPackId.value ? packRegistry.availableUpdates[selectedPackId.value] : undefined),
  (hasUpdate, hadUpdate) => {
    if (Boolean(hasUpdate) !== Boolean(hadUpdate)) {
      loadManifests();
    }
  },
);

watch(installedPacksRevision, () => {
  if (selectedPackId.value) {
    loadManifests();
  }
});

const getLightboxCharacterUrl = (charSlug: string, isThumb = false): string => {
  if (!selectedPack.value) return '';
  const kind = lightboxKind.value;
  const slugSet =
    kind === 'assist' ? selectedManifestAssistSlugs.value : selectedManifestCharSlugs.value;
  const isEntryLocallyInstalled = isSelectedPackInstalled.value && slugSet.has(charSlug);

  return packRegistry.resolveEntryImageUrl(
    selectedPack.value.id,
    charSlug,
    kind,
    isEntryLocallyInstalled,
    isThumb,
  );
};

const handlePreviewCharacter = (payload: {
  character: PackCharacter;
  list: PackCharacter[];
  kind: PackAssetKind;
}) => {
  lightboxKind.value = payload.kind;
  lightboxCharacters.value = payload.list;
  const idx = payload.list.findIndex((c) => c.slug === payload.character.slug);
  lightboxIndex.value = idx >= 0 ? idx : 0;
  isImagePreviewOpen.value = true;
};

const handleDownload = (packId: string) => {
  void packRegistry.downloadPack(packId);
};

const handleUpdate = (packId: string) => {
  void packRegistry.updatePack(packId);
};

const handleCancel = (packId: string) => {
  void packRegistry.cancelPackDownload(packId);
};

const handleRepair = (packId: string) => {
  void packRegistry.repairPack(packId);
};

const handleVerify = (packId: string) => {
  void packRegistry.verifyPackIntegrity(packId);
};

const requestUninstallPack = async (pack: PackRegistryEntry) => {
  const confirmed = await confirmAction({
    title: t('packsUninstallBtn'),
    message: t('packsUninstallConfirmMessage', { name: pack.name }),
    destructive: true,
  });
  if (!confirmed) return;

  await packRegistry.uninstallPack(pack.id);
};

const handleUseOnScoreboard = (pack: PackRegistryEntry) => {
  scoreboardStore.updateGame(pack.name);
  notifySuccess(t('packsSetGameSuccess', { name: pack.name }));
};

const handleGoToScoreboard = () => {
  void router.push({ name: 'dashboard' });
};

let tourTimer: ReturnType<typeof setTimeout> | null = null;

watch(
  () => Boolean(packRegistry.registry),
  (loaded) => {
    if (tourTimer !== null) {
      clearTimeout(tourTimer);
      tourTimer = null;
    }
    if (!loaded || ux.hasCompletedTour('packs')) return;
    void nextTick(() => {
      tourTimer = setTimeout(() => {
        tourTimer = null;
        ux.maybeAutoStartTour('packs');
      }, 350);
    });
  },
  { immediate: true },
);

onMounted(() => {
  if (!packRegistry.registry) {
    void packRegistry.fetchRegistry();
  }
  void packRegistry.fetchStorageInfo();
});

onUnmounted(() => {
  if (tourTimer !== null) {
    clearTimeout(tourTimer);
    tourTimer = null;
  }
});
</script>

<template>
  <QPage class="app-page">
    <div class="app-page__inner">
      <div v-if="!packRegistry.registry" class="flex flex-center q-py-xl dashboard-stagger-1">
        <div
          v-if="packRegistry.registryError && !packRegistry.registryLoading"
          class="glass-panel q-pa-xl text-center"
          style="max-width: 440px; width: 100%; border-radius: 16px"
        >
          <QIcon name="cloud_off" size="3rem" color="negative" class="q-mb-md" />
          <div class="text-subtitle1 text-weight-medium q-mb-xs">
            {{ t('packsRegistryErrorTitle') }}
          </div>
          <div class="text-caption text-grey-5 q-mb-lg">
            {{ packRegistry.registryError }}
          </div>
          <QBtn
            unelevated
            no-caps
            color="primary"
            icon="refresh"
            :label="t('packsRetry')"
            class="primary-action-btn"
            @click="packRegistry.fetchRegistry()"
          />
        </div>
        <div v-else class="text-center">
          <QSpinnerColor color="primary" size="3em" class="q-mb-md" />
          <div class="text-grey-5">
            {{ t('packsLoadingRegistry') }}
          </div>
        </div>
      </div>

      <template v-else>
        <QCard
          class="glass-panel card-accent-top command-bar q-mb-md dashboard-stagger-1"
          data-tour="packs-command-bar"
        >
          <div class="command-bar__inner">
            <div class="command-bar__summary">
              <div class="summary-chip">
                <QIcon name="inventory_2" size="16px" color="primary" />
                <span class="text-white text-weight-medium">
                  {{ t('packsInstalledSummary', { installed: installedCount, total: totalCount }) }}
                </span>
              </div>

              <div class="summary-chip">
                <QIcon name="hard_drive" size="16px" color="grey-4" />
                <span class="text-grey-3">
                  {{ t('packsDiskUsedLabel', { size: formatPackBytes(totalDiskBytes) }) }}
                </span>
              </div>

              <div
                v-if="packRegistry.integrityIssueCount > 0"
                class="summary-chip summary-chip--warn"
              >
                <QIcon name="warning_amber" size="16px" color="warning" />
                <span class="text-amber-2 text-weight-medium">
                  {{ t('packsIntegrityIssuesShort', { count: packRegistry.integrityIssueCount }) }}
                </span>
              </div>
            </div>

            <div class="command-bar__actions">
              <QBtn
                v-if="updateCount >= 2"
                unelevated
                dense
                no-caps
                color="secondary"
                icon="system_update_alt"
                :loading="packRegistry.isBulkUpdating"
                :label="t('packsUpdateAllBtn', { count: updateCount })"
                class="command-btn"
                @click="packRegistry.updateAllPacks()"
              />

              <QBtn
                outline
                dense
                no-caps
                color="primary"
                icon="refresh"
                :loading="packRegistry.registryLoading"
                :label="t('packsRefreshBtn')"
                class="command-btn"
                @click="packRegistry.fetchRegistry({ notifyOnSuccess: true })"
              />

              <QBtn
                v-if="installedCount > 0"
                flat
                dense
                no-caps
                color="grey-3"
                icon="verified_user"
                :loading="packRegistry.isVerifyingAll"
                :label="t('packsVerifyAllBtn')"
                class="command-btn subtle-action-btn"
                @click="packRegistry.verifyAllPacks()"
              />
            </div>
          </div>
        </QCard>

        <div class="row q-col-gutter-lg">
          <div
            class="col-12 col-md-5 list-column"
            :class="{ 'gt-sm': selectedPackId }"
            data-tour="packs-catalog"
          >
            <PackCatalogSidebar
              v-model:search-query="searchQuery"
              v-model:filter-tab="filterTab"
              v-model:sort-mode="sortMode"
              :packs="filteredPacks"
              :selected-pack-id="selectedPackId"
              :counts="{
                all: totalCount,
                installed: installedCount,
                available: availableCount,
                updates: updateCount,
              }"
              @select="selectedPackId = $event"
              @download="handleDownload"
              @update="handleUpdate"
              @cancel="handleCancel"
            />
          </div>

          <div
            class="col-12 col-md-7 detail-column"
            :class="{ 'gt-sm': !selectedPackId }"
            data-tour="packs-detail"
          >
            <QCard
              v-if="!selectedPack"
              class="glass-panel empty-detail-card flex flex-center dashboard-stagger-3"
            >
              <div class="text-center q-pa-xl text-grey-6">
                <QIcon name="sports_esports" size="64px" class="q-mb-md empty-icon" />
                <div class="text-body1 text-weight-medium q-mb-sm">
                  {{ t('packsTitle') }}
                </div>
                <div class="text-body2 empty-detail-message">
                  {{ t('packsSelectedPlaceholder') }}
                </div>
              </div>
            </QCard>

            <PackDetailPanel
              v-else
              :pack="selectedPack"
              :manifest="selectedManifest"
              :remote-manifest="remoteManifest"
              :is-loading-manifest="isLoadingManifest"
              :is-loading-remote-manifest="isLoadingRemoteManifest"
              :active-scoreboard-game="activeScoreboardGame"
              @back="selectedPackId = null"
              @download="handleDownload"
              @update="handleUpdate"
              @cancel="handleCancel"
              @uninstall="requestUninstallPack"
              @repair="handleRepair"
              @verify="handleVerify"
              @use-on-scoreboard="handleUseOnScoreboard"
              @go-to-scoreboard="handleGoToScoreboard"
              @preview-character="handlePreviewCharacter"
            />
          </div>
        </div>
      </template>
    </div>

    <PackCharacterLightbox
      v-model="isImagePreviewOpen"
      v-model:active-index="lightboxIndex"
      :pack="selectedPack"
      :characters="lightboxCharacters"
      :kind="lightboxKind"
      :assist-label="selectedAssistSingular"
      :get-character-image-url="getLightboxCharacterUrl"
    />
  </QPage>
</template>

<style scoped>
.command-bar {
  border-radius: 10px !important;
}

.command-bar__inner {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px 16px;
  padding: 10px 16px;
}

.command-bar__summary {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px 14px;
}

.command-bar__actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.summary-chip {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 0.8rem;
}

.summary-chip--warn {
  padding: 2px 8px;
  border-radius: 999px;
  background: rgba(245, 158, 11, 0.14);
  border: 1px solid rgba(245, 158, 11, 0.35);
}

.command-btn {
  padding: 0 12px;
  min-height: 32px;
  font-size: 0.78rem;
  font-weight: 600;
}

.empty-detail-card {
  height: 100%;
  min-height: 400px;
  border-style: dashed;
}

.empty-detail-message {
  max-width: 280px;
  margin: 0 auto;
}

.empty-icon {
  opacity: 0.5;
}
</style>
