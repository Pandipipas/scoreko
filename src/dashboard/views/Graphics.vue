<script setup lang="ts">
import { useHead } from '@unhead/vue';
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import {
  GRAPHICS,
  SAMPLE_PREVIEW_FORMATS,
  buildGraphicUrl,
  buildObsDragPayload,
  getGraphicKey,
  type GraphicConfig,
  type PreviewBackdrop,
  type SamplePreviewFormat,
} from '@/shared/graphics';
import { commentarySkins } from '@/shared/commentary-skins';
import { resolveOverlaySkin, type OverlaySkinMeta } from '@/shared/overlay-skins';
import { scoreboardSkins } from '@/shared/scoreboard-skins';
import GraphicOverlayCard, { type SkinOption } from '../components/graphics/GraphicOverlayCard.vue';
import GraphicPreviewDialog from '../components/graphics/GraphicPreviewDialog.vue';
import { useNotify } from '../composables/useNotify';
import { useDashboardUi } from '../composables/useDashboardUi';
import { t } from '../i18n';
import { useGraphicsSettingsStore } from '../stores/graphics-settings';
import { usePacksStore } from '../stores/packs';
import { useScoreboardStore } from '../stores/scoreboard';
import { copyTextToClipboard } from '../util/clipboard';

defineOptions({ name: 'GraphicsView' });

type GraphicCardId = 'scoreboard' | 'commentary';

interface GraphicCardItem {
  id: GraphicCardId;
  label: string;
  icon: string;
  graphic: GraphicConfig;
  url: string;
  previewUrl: string;
  skinOptions: SkinOption[];
  themeValue: string;
  adaptationValue: string;
  adaptationOptions: SkinOption[];
}

useHead(() => ({ title: t('graphicsTitle') }));

const graphicsStore = useGraphicsSettingsStore();
const packsStore = usePacksStore();
const scoreboardStore = useScoreboardStore();
const ux = useDashboardUi();
const { notifySuccess, notifyError } = useNotify();

const showObsGuide = ref(false);
const samplePreviewActive = ref(false);
const samplePreviewFormat = ref<SamplePreviewFormat>('1v1');
const previewVisible = ref<Record<GraphicCardId, boolean>>({
  scoreboard: true,
  commentary: true,
});
const previewBackdrop = ref<PreviewBackdrop>('ingame');
const copiedCardId = ref<GraphicCardId | null>(null);
const expandedCardId = ref<GraphicCardId | null>(null);

const activePackId = computed(() =>
  packsStore.getInstalledPackIdByGameName(scoreboardStore.scoreboard.game),
);

const activePackIngameUrl = computed(() =>
  activePackId.value ? packsStore.getLocalIngameUrl(activePackId.value) : '',
);

const ingameImageFailed = ref(false);

watch(activePackIngameUrl, () => {
  ingameImageFailed.value = false;
});

const hasIngameBackdrop = computed(
  () => Boolean(activePackIngameUrl.value) && !ingameImageFailed.value,
);

let copyResetTimer: ReturnType<typeof setTimeout> | null = null;

const origin = window.location.origin;

const canonicalScoreboardGraphic = GRAPHICS.find(
  (graphic) => getGraphicKey(graphic) === 'scoreboard',
);

const commentaryGraphic = GRAPHICS.find((graphic) => getGraphicKey(graphic).includes('commentary'));

const withSampleQuery = (url: string, includeFormat = false): string => {
  if (!samplePreviewActive.value) return url;
  const separator = url.includes('?') ? '&' : '?';
  return includeFormat
    ? `${url}${separator}preview=sample&sampleMode=${samplePreviewFormat.value}`
    : `${url}${separator}preview=sample`;
};

const getSkinRegistry = (cardId: GraphicCardId): readonly OverlaySkinMeta[] =>
  cardId === 'scoreboard' ? scoreboardSkins : commentarySkins;

const getSkinValue = (cardId: GraphicCardId): string =>
  cardId === 'scoreboard' ? graphicsStore.scoreboardSkin : graphicsStore.commentarySkin;

const setSkinValue = (cardId: GraphicCardId, value: string) => {
  if (!value) return;
  if (cardId === 'scoreboard') {
    graphicsStore.scoreboardSkin = value;
  } else {
    graphicsStore.commentarySkin = value;
  }
};

const setThemeValue = (cardId: GraphicCardId, nextThemeId: string) => {
  if (!nextThemeId) return;
  const resolved = resolveOverlaySkin(getSkinRegistry(cardId), getSkinValue(cardId));
  if (resolved?.skin.id === nextThemeId) return;
  setSkinValue(cardId, nextThemeId);
};

const buildSkinCardSelection = (cardId: GraphicCardId) => {
  const registry = getSkinRegistry(cardId);
  const activeId = getSkinValue(cardId);
  const resolved = resolveOverlaySkin(registry, activeId);
  const activeTheme = resolved?.skin ?? registry[0];
  const themeValue = activeTheme?.id ?? activeId;
  const adaptationOptions: SkinOption[] = activeTheme?.adaptations?.length
    ? [
        { label: t('graphicsSkinAdaptationStandard'), value: activeTheme.id },
        ...activeTheme.adaptations.map((adaptation) => ({
          label: adaptation.name,
          value: adaptation.id,
        })),
      ]
    : [];

  return {
    skinOptions: registry.map((skin) => ({
      label: skin.name,
      value: skin.id,
    })),
    themeValue,
    adaptationValue: resolved?.resolvedId ?? themeValue,
    adaptationOptions,
  };
};

const cards = computed<GraphicCardItem[]>(() => {
  const result: GraphicCardItem[] = [];

  if (canonicalScoreboardGraphic) {
    const url = buildGraphicUrl(origin, canonicalScoreboardGraphic);
    result.push({
      id: 'scoreboard',
      label: t('graphicsScoreboard'),
      icon: 'scoreboard',
      graphic: canonicalScoreboardGraphic,
      url,
      previewUrl: withSampleQuery(url, true),
      ...buildSkinCardSelection('scoreboard'),
    });
  }

  if (commentaryGraphic) {
    const url = buildGraphicUrl(origin, commentaryGraphic);
    result.push({
      id: 'commentary',
      label: t('graphicsCommentary'),
      icon: 'mic',
      graphic: commentaryGraphic,
      url,
      previewUrl: withSampleQuery(url),
      ...buildSkinCardSelection('commentary'),
    });
  }

  return result;
});

const expandedCard = computed(
  () => cards.value.find((card) => card.id === expandedCardId.value) ?? null,
);

const isDialogOpen = computed({
  get: () => expandedCard.value !== null,
  set: (value: boolean) => {
    if (!value) {
      expandedCardId.value = null;
    }
  },
});

const restoreSamplePreview = () => {
  samplePreviewActive.value = false;
};

const toggleSampleMatchPreview = () => {
  if (samplePreviewActive.value) {
    restoreSamplePreview();
    return;
  }

  samplePreviewActive.value = true;
  for (const card of cards.value) {
    previewVisible.value[card.id] = true;
  }
};

const copyUrl = async (card: GraphicCardItem) => {
  const copied = await copyTextToClipboard(card.url);

  if (!copied) {
    notifyError(t('graphicsCopyFailed'));
    return;
  }

  if (copyResetTimer) {
    clearTimeout(copyResetTimer);
  }

  copiedCardId.value = card.id;
  notifySuccess(t('graphicsCopied'));
  copyResetTimer = setTimeout(() => {
    copiedCardId.value = null;
    copyResetTimer = null;
  }, 2000);
};

const openUrl = (card: GraphicCardItem) => {
  window.open(card.url, '_blank', 'noopener,noreferrer');
};

const onDragStart = (event: DragEvent, card: GraphicCardItem) => {
  const payload = JSON.stringify(buildObsDragPayload(origin, card.graphic));

  event.dataTransfer?.setData('text/uri-list', card.url);
  event.dataTransfer?.setData('text/plain', card.url);
  event.dataTransfer?.setData('application/x-obs-browser-source', payload);
  event.dataTransfer?.setData('application/json', payload);
  event.dataTransfer?.setDragImage?.(new Image(), 0, 0);
};

let tourTimer: ReturnType<typeof setTimeout> | null = null;

onMounted(() => {
  if (!ux.hasCompletedTour('graphics')) {
    tourTimer = setTimeout(() => {
      tourTimer = null;
      ux.maybeAutoStartTour('graphics');
    }, 350);
  }
});

onBeforeUnmount(() => {
  if (copyResetTimer) {
    clearTimeout(copyResetTimer);
    copyResetTimer = null;
  }
  if (tourTimer !== null) {
    clearTimeout(tourTimer);
    tourTimer = null;
  }
});
</script>

<template>
  <QPage class="app-page">
    <div class="graphics-content app-page__inner">
      <div class="graphics-toolbar q-mb-md dashboard-stagger-1" data-tour="graphics-toolbar">
        <div class="graphics-toolbar__actions">
          <QBtn
            outline
            dense
            no-caps
            size="sm"
            :color="samplePreviewActive ? 'warning' : 'primary'"
            :icon="samplePreviewActive ? 'restore' : 'science'"
            :label="
              samplePreviewActive
                ? t('graphicsSamplePreviewRestore')
                : t('graphicsSamplePreviewBtn')
            "
            class="subtle-action-btn graphics-toolbar__btn"
            @click="toggleSampleMatchPreview"
          >
            <QTooltip class="glass-tooltip">
              {{ t('graphicsSamplePreviewTooltip') }}
            </QTooltip>
          </QBtn>

          <QBtn
            flat
            dense
            no-caps
            size="sm"
            :color="showObsGuide ? 'primary' : 'grey-5'"
            icon="help_outline"
            :label="t('graphicsObsGuideBtn')"
            class="graphics-toolbar__btn"
            @click="showObsGuide = !showObsGuide"
          />
        </div>
      </div>

      <QSlideTransition>
        <div v-if="showObsGuide" class="q-mb-md">
          <QCard class="glass-panel card-accent-top obs-guide-card">
            <QCardSection class="q-py-sm q-px-md">
              <div class="row items-center justify-between q-mb-sm">
                <span class="text-subtitle2 text-weight-bold">
                  {{ t('graphicsObsGuideTitle') }}
                </span>
                <QBtn
                  flat
                  dense
                  round
                  size="xs"
                  color="grey-5"
                  icon="close"
                  @click="showObsGuide = false"
                />
              </div>

              <div class="obs-guide-steps">
                <div class="obs-step-pill">
                  <span class="obs-step-num">1</span>
                  <span>{{ t('graphicsObsGuideStep1') }}</span>
                </div>
                <div class="obs-step-pill">
                  <span class="obs-step-num">2</span>
                  <span>{{ t('graphicsObsGuideStep2') }}</span>
                </div>
                <div class="obs-step-pill">
                  <span class="obs-step-num">3</span>
                  <span>{{ t('graphicsObsGuideStep3') }}</span>
                </div>
              </div>
            </QCardSection>
          </QCard>
        </div>
      </QSlideTransition>

      <QSlideTransition>
        <div v-if="samplePreviewActive" class="q-mb-md">
          <div class="sample-warning-banner row items-center justify-between q-px-md q-py-sm">
            <div class="row items-center q-gutter-x-sm">
              <QIcon name="warning_amber" color="warning" size="20px" />
              <span class="text-body2 sample-warning-banner__text">
                {{ t('graphicsSampleActiveBanner') }}
              </span>
            </div>
            <div class="row items-center q-gutter-x-sm">
              <div
                class="sample-format-toggle"
                role="group"
                :aria-label="t('graphicsSampleFormatLabel')"
              >
                <button
                  v-for="mode in SAMPLE_PREVIEW_FORMATS"
                  :key="mode"
                  type="button"
                  class="sample-format-toggle__btn"
                  :class="{ 'is-active': samplePreviewFormat === mode }"
                  :aria-pressed="samplePreviewFormat === mode"
                  @click="samplePreviewFormat = mode"
                >
                  {{ mode }}
                </button>
              </div>
              <QBtn
                unelevated
                dense
                no-caps
                size="sm"
                color="warning"
                text-color="dark"
                icon="restore"
                :label="t('graphicsSampleActiveRestore')"
                @click="restoreSamplePreview"
              />
            </div>
          </div>
        </div>
      </QSlideTransition>

      <div class="row q-col-gutter-lg">
        <div
          v-for="(card, index) in cards"
          :key="card.id"
          class="col-12 col-lg-6"
          :class="`dashboard-stagger-${(index % 3) + 1}`"
          :data-tour="`graphics-card-${card.id}`"
        >
          <GraphicOverlayCard
            :label="card.label"
            :icon="card.icon"
            :graphic="card.graphic"
            :url="card.url"
            :preview-url="card.previewUrl"
            :skin-value="card.themeValue"
            :skin-options="card.skinOptions"
            :adaptation-value="card.adaptationValue"
            :adaptation-options="card.adaptationOptions"
            :preview-visible="previewVisible[card.id]"
            :copied="copiedCardId === card.id"
            :backdrop="previewBackdrop"
            :backdrop-image-url="activePackIngameUrl"
            :ingame-available="hasIngameBackdrop"
            @update:skin-value="setThemeValue(card.id, $event)"
            @update:adaptation-value="setSkinValue(card.id, $event)"
            @update:preview-visible="previewVisible[card.id] = $event"
            @update:backdrop="previewBackdrop = $event"
            @backdrop-image-error="ingameImageFailed = true"
            @copy="copyUrl(card)"
            @open-browser="openUrl(card)"
            @drag-start="onDragStart($event, card)"
            @expand="expandedCardId = card.id"
          />
        </div>
      </div>
    </div>

    <GraphicPreviewDialog
      v-model="isDialogOpen"
      :label="expandedCard?.label ?? ''"
      :graphic="expandedCard?.graphic ?? null"
      :url="expandedCard?.url ?? ''"
      :preview-url="expandedCard?.previewUrl ?? ''"
      :backdrop="previewBackdrop"
      :backdrop-image-url="activePackIngameUrl"
      :ingame-available="hasIngameBackdrop"
      :show-sample-format="samplePreviewActive && expandedCard?.id === 'scoreboard'"
      :sample-format="samplePreviewFormat"
      :copied="expandedCard ? copiedCardId === expandedCard.id : false"
      @update:backdrop="previewBackdrop = $event"
      @update:sample-format="samplePreviewFormat = $event"
      @backdrop-image-error="ingameImageFailed = true"
      @copy="expandedCard && copyUrl(expandedCard)"
      @open-browser="expandedCard && openUrl(expandedCard)"
    />
  </QPage>
</template>

<style scoped lang="scss">
.graphics-toolbar {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  padding: 8px 12px;
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  gap: 12px;
}

.graphics-toolbar__actions {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
}

.graphics-toolbar__btn {
  height: 32px;
  padding: 0 10px;
}

.obs-guide-card {
  border-radius: 10px !important;
  border: 1px solid var(--border-subtle);
}

.obs-guide-steps {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 10px;
}

.obs-step-pill {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 8px 10px;
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  font-size: 0.78rem;
  color: var(--text-muted);
  line-height: 1.35;
}

.obs-step-num {
  flex-shrink: 0;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 0.7rem;
  font-weight: 700;
  background: rgba(230, 107, 60, 0.18);
  color: var(--q-primary);
  border: 1px solid rgba(230, 107, 60, 0.4);
}

.sample-warning-banner {
  border-radius: 10px;
  background: rgba(242, 192, 55, 0.12);
  border: 1px solid rgba(242, 192, 55, 0.4);
  gap: 10px;
  flex-wrap: wrap;
}

.sample-warning-banner__text {
  color: #f7d97e;
  font-weight: 500;
}

.sample-format-toggle {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 2px;
  border-radius: 7px;
  background: rgba(0, 0, 0, 0.28);
  border: 1px solid color-mix(in srgb, var(--q-warning) 38%, transparent);
}

.sample-format-toggle__btn {
  padding: 2px 8px;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--q-warning);
  font-size: 0.72rem;
  font-weight: 700;
  cursor: pointer;
  transition:
    background-color 0.14s ease,
    color 0.14s ease;

  &:hover:not(.is-active) {
    background: color-mix(in srgb, var(--q-warning) 16%, transparent);
  }

  &.is-active {
    background: var(--q-warning);
    color: var(--q-dark-page, #16181f);
  }
}

@media (max-width: 900px) {
  .obs-guide-steps {
    grid-template-columns: 1fr;
  }
}
</style>
