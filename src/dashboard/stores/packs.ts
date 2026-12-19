import { defineStore } from 'pinia';
import { computed, ref, watch } from 'vue';
import { useNotify } from '../composables/useNotify';
import { t } from '../i18n';
import { registerInstalledPack, unregisterInstalledPack } from '@/shared/characters';
import { installedPacksRevision } from '@/bridge/characters';
import {
  getPackLogoUrl as getPackLogoUrlShared,
  getPackHeroUrl as getPackHeroUrlShared,
  getPackHeaderUrl as getPackHeaderUrlShared,
  getPackIngameUrl as getPackIngameUrlShared,
  getCharacterImageRepoUrl as getCharacterImageRepoUrlShared,
  getAssistImageRepoUrl as getAssistImageRepoUrlShared,
  type PacksConfig,
} from '@/shared/pack-config';
import { appendAssetVersion, resolveAssistLabel } from '@/shared/packs';
import { getErrorMessage } from '../util/api-errors';
import type {
  GameSelectOption,
  PackAssetKind,
  PackAssistLabel,
  PackDownloadState,
  PackIntegrityReport,
  PackManifest,
  PackRegistry,
  PacksStorageInfo,
} from '@/types/packs';
import {
  installedPacksReplicant,
  packRegistryReplicant,
  downloadStatesReplicant,
  availableUpdatesReplicant,
  packsConfigReplicant,
} from '@/bridge/replicants';
import { appBridge } from '@/bridge/client';

export const usePacksStore = defineStore('packs', () => {
  const { notifySuccess, notifyError, notifyWarning } = useNotify();
  const registry = ref<PackRegistry | null>(null);
  const registryLoading = ref(false);
  const registryError = ref<string | null>(null);
  const installedPackIds = ref<string[]>([]);
  const downloadStates = ref<Record<string, PackDownloadState>>({});
  const availableUpdates = ref<Record<string, { installedVersion: string; latestVersion: string }>>(
    {},
  );
  const installedManifests = ref<Record<string, PackManifest>>({});
  const assetCacheTokens = ref<Record<string, string>>({});
  const storageInfo = ref<PacksStorageInfo | null>(null);
  const integrityReports = ref<Record<string, PackIntegrityReport>>({});
  const verifyingPackIds = ref<Record<string, boolean>>({});
  const isVerifyingAll = ref(false);
  const isBulkUpdating = ref(false);

  const loadedManifestIds = new Set<string>();

  watch(
    () => packRegistryReplicant?.data,
    (val) => {
      registry.value = val ?? null;
      if (val) {
        registryError.value = null;
        registryLoading.value = false;
      }
    },
    { immediate: true, deep: true },
  );

  watch(
    () => installedPacksReplicant?.data,
    (newVal, oldVal) => {
      const next = newVal ?? [];
      const prev = oldVal ?? [];
      installedPackIds.value = next;

      const added = next.filter((id) => !prev.includes(id));
      for (const id of added) {
        _loadInstalledManifest(id, false);
      }

      const removed = prev.filter((id) => !next.includes(id));
      for (const id of removed) {
        const gameName = installedManifests.value[id]?.name || getGameNameById(id);
        if (gameName) {
          unregisterInstalledPack(gameName);
        }
        loadedManifestIds.delete(id);
        const nextManifests = { ...installedManifests.value };
        delete nextManifests[id];
        installedManifests.value = nextManifests;

        const nextTokens = { ...assetCacheTokens.value };
        delete nextTokens[id];
        assetCacheTokens.value = nextTokens;

        const nextReports = { ...integrityReports.value };
        delete nextReports[id];
        integrityReports.value = nextReports;

        installedPacksRevision.value++;
      }

      if (added.length > 0 || removed.length > 0) {
        void fetchStorageInfo();
      }
    },
    { immediate: true, deep: true },
  );

  watch(
    () => downloadStatesReplicant?.data,
    (val) => {
      const prev = downloadStates.value;
      const next = val ?? {};
      downloadStates.value = next;

      for (const [packId, nextState] of Object.entries(next)) {
        const prevStatus = prev[packId]?.status;
        if (
          nextState?.status === 'done' &&
          (prevStatus === 'downloading' || prevStatus === 'fetching-manifest')
        ) {
          reloadInstalledManifest(packId);
          void fetchStorageInfo();
          if (integrityReports.value[packId] && !integrityReports.value[packId].valid) {
            const nextReports = { ...integrityReports.value };
            delete nextReports[packId];
            integrityReports.value = nextReports;
          }
        }
      }
    },
    { immediate: true, deep: true },
  );

  watch(
    () => availableUpdatesReplicant?.data,
    (val) => {
      availableUpdates.value = val ?? {};
    },
    { immediate: true, deep: true },
  );

  const packsConfig = computed<PacksConfig | undefined>(() => packsConfigReplicant?.data);

  const updateCount = computed(() => Object.keys(availableUpdates.value).length);

  const integrityIssueCount = computed(
    () => Object.values(integrityReports.value).filter((r) => !r.valid).length,
  );

  const allGameOptions = computed<GameSelectOption[]>(() => {
    if (!registry.value) return [];
    return registry.value.packs.map((entry) => ({
      label: entry.name,
      value: entry.name,
      available: installedPackIds.value.includes(entry.id),
      registryEntry: entry,
      updateInfo: availableUpdates.value[entry.id],
    }));
  });

  async function _loadInstalledManifest(packId: string, force = false): Promise<void> {
    if (!force && loadedManifestIds.has(packId)) return;

    try {
      const manifest = await appBridge.sendMessage<PackManifest>('readLocalManifest', packId);
      const versionToken = force ? `${manifest.gameVersion}-${Date.now()}` : manifest.gameVersion;

      installedManifests.value = {
        ...installedManifests.value,
        [packId]: manifest,
      };
      assetCacheTokens.value = {
        ...assetCacheTokens.value,
        [packId]: versionToken,
      };

      registerInstalledPack(manifest, versionToken);
      loadedManifestIds.add(packId);
      installedPacksRevision.value++;
    } catch (err) {
      console.error(`[usePacksStore] Failed to load manifest for "${packId}":`, err);
    }
  }

  function reloadInstalledManifest(packId: string): void {
    loadedManifestIds.delete(packId);
    void _loadInstalledManifest(packId, true);
  }

  function getGameNameById(packId: string): string {
    return (
      registry.value?.packs.find((p) => p.id === packId)?.name ??
      installedManifests.value[packId]?.name ??
      ''
    );
  }

  function getDisplayName(packId: string): string {
    return getGameNameById(packId) || packId;
  }

  function isGameAvailable(gameName: string): boolean {
    const entry = registry.value?.packs.find((p) => p.name === gameName);
    if (!entry) return false;
    return installedPackIds.value.includes(entry.id);
  }

  function getInstalledPackIdByGameName(gameName: string): string | null {
    const needle = gameName.trim().toLowerCase();
    if (!needle) return null;

    const fromRegistry = registry.value?.packs.find(
      (pack) => pack.name.trim().toLowerCase() === needle,
    );
    if (fromRegistry && installedPackIds.value.includes(fromRegistry.id)) {
      return fromRegistry.id;
    }

    const fromManifest = Object.values(installedManifests.value).find(
      (manifest) => manifest.name.trim().toLowerCase() === needle,
    );
    if (fromManifest && installedPackIds.value.includes(fromManifest.id)) {
      return fromManifest.id;
    }

    return null;
  }

  function getDownloadState(packId: string): PackDownloadState {
    return downloadStates.value[packId] ?? { status: 'idle', progress: 0 };
  }

  function getAssetVersionToken(packId: string): string | undefined {
    return assetCacheTokens.value[packId] ?? installedManifests.value[packId]?.gameVersion;
  }

  function getLocalLogoUrl(packId: string): string {
    return appendAssetVersion(`/packs/${packId}/logo.webp`, getAssetVersionToken(packId));
  }

  function getPackLogoUrl(packId: string): string {
    if (!packsConfig.value) return '';
    return getPackLogoUrlShared(packsConfig.value, packId);
  }

  function getLocalHeroUrl(packId: string): string {
    return appendAssetVersion(`/packs/${packId}/hero.webp`, getAssetVersionToken(packId));
  }

  function getPackHeroUrl(packId: string): string {
    if (!packsConfig.value) return '';
    return getPackHeroUrlShared(packsConfig.value, packId);
  }

  function getLocalHeaderUrl(packId: string): string {
    return appendAssetVersion(`/packs/${packId}/header.webp`, getAssetVersionToken(packId));
  }

  function getPackHeaderUrl(packId: string): string {
    if (!packsConfig.value) return '';
    return getPackHeaderUrlShared(packsConfig.value, packId);
  }

  function getLocalIngameUrl(packId: string): string {
    return appendAssetVersion(`/packs/${packId}/ingame.webp`, getAssetVersionToken(packId));
  }

  function getPackIngameUrl(packId: string): string {
    if (!packsConfig.value) return '';
    return getPackIngameUrlShared(packsConfig.value, packId);
  }

  function getLocalCharacterImageUrl(packId: string, slug: string, thumb = false): string {
    const suffix = thumb ? '-thumb' : '';
    return appendAssetVersion(
      `/packs/${packId}/characters/${slug}${suffix}.webp`,
      getAssetVersionToken(packId),
    );
  }

  function getCharacterImageRepoUrl(packId: string, slug: string, ext = 'webp'): string {
    if (!packsConfig.value) return '';
    return getCharacterImageRepoUrlShared(packsConfig.value, packId, slug, ext);
  }

  function getLocalAssistImageUrl(packId: string, slug: string, thumb = false): string {
    const suffix = thumb ? '-thumb' : '';
    return appendAssetVersion(
      `/packs/${packId}/assists/${slug}${suffix}.webp`,
      getAssetVersionToken(packId),
    );
  }

  function getAssistImageRepoUrl(packId: string, slug: string, ext = 'webp'): string {
    if (!packsConfig.value) return '';
    return getAssistImageRepoUrlShared(packsConfig.value, packId, slug, ext);
  }

  function resolveEntryImageUrl(
    packId: string,
    slug: string,
    kind: PackAssetKind,
    isInstalled: boolean,
    isThumb = false,
  ): string {
    if (isInstalled) {
      return kind === 'assist'
        ? getLocalAssistImageUrl(packId, slug, isThumb)
        : getLocalCharacterImageUrl(packId, slug, isThumb);
    }
    const remoteSlug = isThumb ? `${slug}-thumb` : slug;
    return kind === 'assist'
      ? getAssistImageRepoUrl(packId, remoteSlug, 'webp')
      : getCharacterImageRepoUrl(packId, remoteSlug, 'webp');
  }

  function resolveLocalizedAssistLabel(label?: PackAssistLabel): PackAssistLabel {
    return resolveAssistLabel(label, {
      singular: t('packsAssistDefaultSingular'),
      plural: t('packsAssistDefaultPlural'),
    });
  }

  function getPackDiskSize(packId: string): number | null {
    const val = storageInfo.value?.packs[packId];
    return typeof val === 'number' ? val : null;
  }

  async function fetchRegistry(options?: { notifyOnSuccess?: boolean }): Promise<boolean> {
    registryLoading.value = true;
    registryError.value = null;
    try {
      await appBridge.sendMessage('fetchPackRegistry');
      void fetchStorageInfo();
      if (options?.notifyOnSuccess) {
        notifySuccess(t('packsRefreshSuccess'));
      }
      return true;
    } catch (err) {
      console.error('[usePacksStore] fetchPackRegistry failed:', err);
      const detail = getErrorMessage(err);
      registryError.value = detail;
      notifyError(t('packsRefreshFailed', { error: detail }));
      return false;
    } finally {
      registryLoading.value = false;
    }
  }

  async function fetchStorageInfo(): Promise<PacksStorageInfo | null> {
    try {
      const info = await appBridge.sendMessage<PacksStorageInfo>('getPacksStorageInfo');
      storageInfo.value = info;
      return info;
    } catch (err) {
      console.error('[usePacksStore] getPacksStorageInfo failed:', err);
      return null;
    }
  }

  async function downloadPack(packId: string): Promise<boolean> {
    const name = getDisplayName(packId);
    try {
      await appBridge.sendMessage('downloadPack', packId, { timeoutMs: 0 });
      notifySuccess(t('packsDownloadCompleted', { name }));
      return true;
    } catch (err) {
      const message = getErrorMessage(err);
      if (message.toLowerCase().includes('cancelled')) return false;
      console.error(`[usePacksStore] downloadPack "${packId}" failed:`, err);
      notifyError(t('packsDownloadFailed', { error: message }));
      return false;
    }
  }

  async function uninstallPack(packId: string): Promise<boolean> {
    const name = getDisplayName(packId);
    try {
      await appBridge.sendMessage('uninstallPack', packId);
      notifySuccess(t('packsUninstallSuccess', { name }));
      return true;
    } catch (err) {
      console.error(`[usePacksStore] uninstallPack "${packId}" failed:`, err);
      notifyError(t('packsUninstallFailed', { error: getErrorMessage(err) }));
      return false;
    }
  }

  async function updatePack(packId: string): Promise<boolean> {
    const name = getDisplayName(packId);
    try {
      await appBridge.sendMessage('updatePack', packId, { timeoutMs: 0 });
      reloadInstalledManifest(packId);
      void fetchStorageInfo();
      notifySuccess(t('packsUpdateCompleted', { name }));
      return true;
    } catch (err) {
      const message = getErrorMessage(err);
      if (message.toLowerCase().includes('cancelled')) return false;
      console.error(`[usePacksStore] updatePack "${packId}" failed:`, err);
      notifyError(t('packsUpdateFailed', { error: message }));
      return false;
    }
  }

  async function repairPack(packId: string): Promise<boolean> {
    const name = getDisplayName(packId);
    try {
      await appBridge.sendMessage('repairPack', packId, { timeoutMs: 0 });
      reloadInstalledManifest(packId);
      void fetchStorageInfo();
      void verifyPackIntegrity(packId, { silent: true });
      notifySuccess(t('packsRepairCompleted', { name }));
      return true;
    } catch (err) {
      const message = getErrorMessage(err);
      if (message.toLowerCase().includes('cancelled')) return false;
      console.error(`[usePacksStore] repairPack "${packId}" failed:`, err);
      notifyError(t('packsRepairFailed', { error: message }));
      return false;
    }
  }

  async function updateAllPacks(): Promise<void> {
    const pendingIds = Object.keys(availableUpdates.value).filter((id) => {
      const status = getDownloadState(id).status;
      return status !== 'downloading' && status !== 'fetching-manifest';
    });
    if (pendingIds.length === 0 || isBulkUpdating.value) return;

    isBulkUpdating.value = true;
    try {
      for (const packId of pendingIds) {
        await updatePack(packId);
      }
    } finally {
      isBulkUpdating.value = false;
    }
  }

  async function verifyPackIntegrity(
    packId: string,
    options?: { silent?: boolean },
  ): Promise<PackIntegrityReport | null> {
    const name = getDisplayName(packId);
    verifyingPackIds.value = { ...verifyingPackIds.value, [packId]: true };

    try {
      const report = await appBridge.sendMessage<PackIntegrityReport>(
        'verifyPackIntegrity',
        packId,
      );
      integrityReports.value = {
        ...integrityReports.value,
        [packId]: report,
      };

      if (!options?.silent) {
        if (report.valid) {
          if (report.checkedAssists > 0) {
            const packEntry = registry.value?.packs.find((p) => p.id === packId);
            const label = resolveLocalizedAssistLabel(
              installedManifests.value[packId]?.assistLabel ?? packEntry?.assistLabel,
            );
            notifySuccess(
              t('packsVerifyOkWithAssists', {
                name,
                characters: report.checkedCharacters,
                assists: report.checkedAssists,
                role: label.plural,
              }),
            );
          } else {
            notifySuccess(t('packsVerifyOk', { name, count: report.checkedCharacters }));
          }
        } else {
          const issues = report.missingFiles.length + report.corruptedFiles.length;
          notifyWarning(t('packsVerifyIssues', { name, count: issues }));
        }
      }

      return report;
    } catch (err) {
      console.error(`[usePacksStore] verifyPackIntegrity "${packId}" failed:`, err);
      if (!options?.silent) {
        notifyError(t('packsVerifyFailed', { error: getErrorMessage(err) }));
      }
      return null;
    } finally {
      const nextLoading = { ...verifyingPackIds.value };
      delete nextLoading[packId];
      verifyingPackIds.value = nextLoading;
    }
  }

  async function verifyAllPacks(): Promise<Record<string, PackIntegrityReport> | null> {
    if (isVerifyingAll.value) return null;
    isVerifyingAll.value = true;

    try {
      const reports =
        await appBridge.sendMessage<Record<string, PackIntegrityReport>>('verifyAllPacks');
      integrityReports.value = {
        ...integrityReports.value,
        ...reports,
      };

      const values = Object.values(reports);
      const invalidCount = values.filter((r) => !r.valid).length;
      if (invalidCount === 0) {
        notifySuccess(t('packsVerifyAllOk', { count: values.length }));
      } else {
        notifyWarning(t('packsVerifyAllIssues', { invalid: invalidCount, total: values.length }));
      }

      return reports;
    } catch (err) {
      console.error('[usePacksStore] verifyAllPacks failed:', err);
      notifyError(t('packsVerifyFailed', { error: getErrorMessage(err) }));
      return null;
    } finally {
      isVerifyingAll.value = false;
    }
  }

  async function cancelPackDownload(packId: string): Promise<void> {
    const name = getDisplayName(packId);
    try {
      await appBridge.sendMessage('cancelPackDownload', packId);
      notifySuccess(t('packsDownloadCancelled', { name }));
    } catch (err) {
      console.error(`[usePacksStore] cancelPackDownload "${packId}" failed:`, err);
      notifyError(t('packsDownloadCancelFailed', { error: getErrorMessage(err) }));
    }
  }

  return {
    registry,
    registryLoading,
    registryError,
    installedPackIds,
    availableUpdates,
    storageInfo,
    integrityReports,
    verifyingPackIds,
    isVerifyingAll,
    isBulkUpdating,
    updateCount,
    integrityIssueCount,
    allGameOptions,
    isGameAvailable,
    getInstalledPackIdByGameName,
    getDownloadState,
    getLocalLogoUrl,
    getPackLogoUrl,
    getLocalHeroUrl,
    getPackHeroUrl,
    getLocalHeaderUrl,
    getPackHeaderUrl,
    getLocalIngameUrl,
    getPackIngameUrl,
    getLocalCharacterImageUrl,
    getCharacterImageRepoUrl,
    getLocalAssistImageUrl,
    getAssistImageRepoUrl,
    resolveEntryImageUrl,
    resolveLocalizedAssistLabel,
    getPackDiskSize,
    fetchRegistry,
    fetchStorageInfo,
    downloadPack,
    uninstallPack,
    updatePack,
    repairPack,
    updateAllPacks,
    verifyPackIntegrity,
    verifyAllPacks,
    cancelPackDownload,
  };
});
