<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import {
  calculatePreviewLayout,
  type GraphicConfig,
  type PreviewBackdrop,
  type PreviewMode,
} from '@/shared/graphics';
import { t } from '../../i18n';
import GraphicBackdropSwitcher from './GraphicBackdropSwitcher.vue';

defineOptions({ name: 'GraphicOverlayCard' });

export interface SkinOption {
  label: string;
  value: string;
}

interface Props {
  label: string;
  icon: string;
  graphic: GraphicConfig;
  url: string;
  previewUrl?: string;
  skinValue: string;
  skinOptions: SkinOption[];
  adaptationValue?: string;
  adaptationOptions?: SkinOption[];
  previewVisible: boolean;
  copied: boolean;
  backdrop: PreviewBackdrop;
  backdropImageUrl?: string;
  ingameAvailable?: boolean;
}

const props = withDefaults(defineProps<Props>(), {
  previewUrl: undefined,
  adaptationValue: '',
  adaptationOptions: () => [],
  backdropImageUrl: '',
  ingameAvailable: false,
});

const emit = defineEmits<{
  'update:skinValue': [value: string];
  'update:adaptationValue': [value: string];
  'update:previewVisible': [value: boolean];
  'update:backdrop': [value: PreviewBackdrop];
  'backdrop-image-error': [];
  copy: [];
  'open-browser': [];
  'drag-start': [event: DragEvent];
  expand: [];
}>();

const previewMode = ref<PreviewMode>(props.graphic.focusCrop ? 'focus' : 'full');
const stageWidth = ref(560);
const reloadKey = ref(0);
const isIframeLoading = ref(true);

const showIngameImage = computed(
  () => props.backdrop === 'ingame' && props.ingameAvailable && Boolean(props.backdropImageUrl),
);

const hasMultipleSkins = computed(() => props.skinOptions.length > 1);
const hasAdaptations = computed(() => props.adaptationOptions.length > 1);
const showAppearanceSection = computed(() => hasMultipleSkins.value || hasAdaptations.value);

const activeSkinLabel = computed(() => {
  const match = props.skinOptions.find((option) => option.value === props.skinValue);
  return match?.label ?? props.skinOptions[0]?.label ?? props.skinValue;
});

const previewLayout = computed(() =>
  calculatePreviewLayout(stageWidth.value, props.graphic, previewMode.value),
);

const stageContentStyle = computed(() => ({
  width: `${previewLayout.value.iframeWidth}px`,
  height: `${previewLayout.value.iframeHeight}px`,
  transform: `translate(${previewLayout.value.translateX}px, ${previewLayout.value.translateY}px) scale(${previewLayout.value.scale})`,
}));

const onStageResize = (size: { width: number; height: number }) => {
  if (size.width > 0) {
    stageWidth.value = size.width;
  }
};

const reloadPreview = () => {
  isIframeLoading.value = true;
  reloadKey.value += 1;
};

const iframeUrl = computed(() => props.previewUrl || props.url);

watch(
  () => [props.previewVisible, iframeUrl.value] as const,
  ([visible]) => {
    if (visible) {
      isIframeLoading.value = true;
    }
  },
);
</script>

<template>
  <QCard class="glass-panel card-accent-top column full-height overlay-card">
    <QCardSection class="row items-center justify-between no-wrap q-py-md q-px-md">
      <div class="row items-center q-gutter-x-sm min-w-0">
        <div class="overlay-card__icon">
          <QIcon :name="icon" color="primary" size="20px" />
        </div>
        <div class="min-w-0">
          <div class="text-h6 text-weight-bold ellipsis overlay-card__title">
            {{ label }}
          </div>
          <div v-if="!showAppearanceSection && activeSkinLabel" class="overlay-card__skin-meta">
            {{ t('graphicsSkinLabel') }}: <span>{{ activeSkinLabel }}</span>
          </div>
        </div>
      </div>

      <span class="app-chip app-chip--primary app-chip--mono graphics-res-chip">
        {{ graphic.width }}×{{ graphic.height }}
      </span>
    </QCardSection>

    <QSlideTransition>
      <div v-if="previewVisible">
        <QSeparator />
        <div class="preview-toolbar row items-center justify-between q-px-md q-py-xs">
          <div class="row items-center q-gutter-x-xs">
            <div v-if="graphic.focusCrop" class="preview-mode-group row no-wrap">
              <button
                type="button"
                class="preview-mode-btn"
                :class="{ 'preview-mode-btn--active': previewMode === 'focus' }"
                @click="previewMode = 'focus'"
              >
                {{ t('graphicsPreviewModeFocus') }}
              </button>
              <button
                type="button"
                class="preview-mode-btn"
                :class="{ 'preview-mode-btn--active': previewMode === 'full' }"
                @click="previewMode = 'full'"
              >
                {{ t('graphicsPreviewModeFull') }}
              </button>
            </div>
          </div>

          <div class="row items-center q-gutter-x-xs">
            <GraphicBackdropSwitcher
              :model-value="backdrop"
              :ingame-available="ingameAvailable"
              size="sm"
              @update:model-value="emit('update:backdrop', $event)"
            />

            <QBtn flat dense round size="xs" color="grey-4" icon="refresh" @click="reloadPreview">
              <QTooltip class="glass-tooltip">
                {{ t('graphicsReloadPreview') }}
              </QTooltip>
            </QBtn>

            <QBtn
              flat
              dense
              round
              size="xs"
              color="grey-4"
              icon="open_in_full"
              @click="emit('expand')"
            >
              <QTooltip class="glass-tooltip">
                {{ t('graphicsExpandPreview') }}
              </QTooltip>
            </QBtn>
          </div>
        </div>

        <div
          class="preview-container border-subtle-bottom"
          :class="`preview-backdrop--${backdrop}`"
          :style="{ height: `${previewLayout.containerHeight}px` }"
        >
          <QResizeObserver @resize="onStageResize" />
          <img
            v-if="showIngameImage"
            :src="backdropImageUrl"
            class="preview-ingame-image"
            alt=""
            decoding="async"
            :style="stageContentStyle"
            @error="emit('backdrop-image-error')"
          />
          <iframe
            :key="`${iframeUrl}-${reloadKey}`"
            :src="iframeUrl"
            class="preview-iframe"
            scrolling="no"
            :style="stageContentStyle"
            @load="isIframeLoading = false"
          />
          <div v-if="isIframeLoading" class="preview-loading-overlay">
            <QSpinnerDots color="primary" size="26px" />
          </div>
        </div>
      </div>
    </QSlideTransition>

    <QSeparator />

    <QCardSection class="col-grow q-pa-md column q-gutter-y-md">
      <div v-if="showAppearanceSection">
        <div class="overlay-field-label q-mb-xs">
          {{ t('graphicsSkinAppearance') }}
        </div>
        <div
          class="skin-selectors-grid"
          :class="{ 'skin-selectors-grid--split': hasMultipleSkins && hasAdaptations }"
        >
          <QSelect
            v-if="hasMultipleSkins"
            :model-value="skinValue"
            dark
            dense
            options-dense
            outlined
            color="primary"
            popup-content-class="glass-panel glass-dropdown"
            emit-value
            map-options
            class="desk-field desk-field--compact"
            :label="t('graphicsSkinLabel')"
            :options="skinOptions"
            @update:model-value="emit('update:skinValue', String($event ?? ''))"
          />
          <QSelect
            v-if="hasAdaptations"
            :model-value="adaptationValue"
            dark
            dense
            options-dense
            outlined
            color="primary"
            popup-content-class="glass-panel glass-dropdown"
            emit-value
            map-options
            class="desk-field desk-field--compact"
            :label="t('graphicsSkinAdaptationLabel')"
            :options="adaptationOptions"
            @update:model-value="emit('update:adaptationValue', String($event ?? ''))"
          />
        </div>
      </div>

      <div>
        <div class="overlay-field-label q-mb-xs">
          {{ t('graphicsObsUrlLabel') }}
        </div>
        <div class="obs-url-bar row items-center no-wrap">
          <code class="obs-url-bar__text ellipsis">{{ url }}</code>
          <QBtn
            flat
            dense
            no-caps
            size="sm"
            :color="copied ? 'positive' : 'primary'"
            :icon="copied ? 'check' : 'content_copy'"
            :label="copied ? t('graphicsCopiedShort') : t('graphicsCopyUrl')"
            class="obs-url-bar__copy q-ml-xs"
            @click="emit('copy')"
          />
        </div>
      </div>
    </QCardSection>

    <QSeparator />

    <QCardActions class="q-px-md q-py-sm overlay-card__actions">
      <QBtn
        flat
        dense
        no-caps
        size="sm"
        :color="previewVisible ? 'primary' : 'grey-4'"
        :icon="previewVisible ? 'visibility_off' : 'visibility'"
        :label="previewVisible ? t('graphicsHidePreview') : t('graphicsShowPreview')"
        @click="emit('update:previewVisible', !previewVisible)"
      />

      <QBtn
        flat
        dense
        no-caps
        size="sm"
        color="grey-4"
        icon="open_in_new"
        :label="t('graphicsOpenBrowser')"
        @click="emit('open-browser')"
      />

      <QSpace />

      <QBtn
        class="subtle-action-btn"
        outline
        dense
        size="sm"
        color="secondary"
        icon="open_with"
        no-caps
        draggable="true"
        :label="t('graphicsDragObs')"
        @dragstart="emit('drag-start', $event)"
      >
        <QTooltip class="glass-tooltip">
          {{ t('graphicsDragObsTooltip') }}
        </QTooltip>
      </QBtn>
    </QCardActions>
  </QCard>
</template>

<style scoped lang="scss">
.overlay-card {
  border-radius: 10px !important;
}

.overlay-card__icon {
  width: 36px;
  height: 36px;
  border-radius: 10px;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(230, 107, 60, 0.14);
  border: 1px solid rgba(230, 107, 60, 0.3);
  flex-shrink: 0;
}

.overlay-card__title {
  line-height: 1.2;
}

.overlay-card__skin-meta {
  font-size: 0.74rem;
  color: var(--text-muted);
  margin-top: 2px;
}

.overlay-card__skin-meta span {
  color: var(--text-secondary, rgba(255, 255, 255, 0.85));
  font-family: var(--font-mono, monospace);
}

.graphics-res-chip {
  font-size: 0.76rem;
  padding: 4px 10px;
  flex-shrink: 0;
}

.overlay-field-label {
  font-size: 0.72rem;
  font-weight: 600;
  letter-spacing: 0.04em;
  text-transform: uppercase;
  color: var(--text-muted);
}

.skin-selectors-grid {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 10px;
}

.skin-selectors-grid--split {
  grid-template-columns: repeat(2, minmax(0, 1fr));
}

@media (max-width: 560px) {
  .skin-selectors-grid--split {
    grid-template-columns: minmax(0, 1fr);
  }
}

.obs-url-bar {
  padding: 4px 6px 4px 10px;
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
  min-height: 36px;
  gap: 6px;
}

.obs-url-bar__text {
  flex: 1;
  min-width: 0;
  font-family: var(--font-mono);
  font-size: 0.76rem;
  color: rgba(255, 255, 255, 0.86);
  user-select: all;
}

.obs-url-bar__copy {
  flex-shrink: 0;
  font-weight: 600;
}

.preview-toolbar {
  background: rgba(0, 0, 0, 0.22);
  border-bottom: 1px solid var(--border-subtle);
  min-height: 40px;
  gap: 8px;
  flex-wrap: wrap;
}

.preview-mode-group {
  padding: 3px;
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
  gap: 3px;
}

.preview-mode-btn {
  height: 24px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-muted);
  font-size: 0.72rem;
  font-weight: 600;
  padding: 0 9px;
  border-radius: 6px;
  cursor: pointer;
  transition:
    background-color 140ms ease,
    color 140ms ease,
    border-color 140ms ease;

  &:hover:not(.preview-mode-btn--active) {
    background: rgba(255, 255, 255, 0.05);
    color: var(--text-base);
  }
}

.preview-mode-btn--active {
  background: var(--bg-primary-transparent);
  border-color: rgba(230, 107, 60, 0.45);
  color: var(--q-primary);
}

.border-subtle-bottom {
  border-bottom: 1px solid var(--border-subtle);
}

.preview-container {
  width: 100%;
  position: relative;
  overflow: hidden;
  transition: height 180ms ease;
}

.preview-backdrop--ingame,
.preview-backdrop--dark {
  background-color: #0b0c10;
}

.preview-backdrop--light {
  background-color: #e6e9ef;
}

.preview-ingame-image {
  position: absolute;
  top: 0;
  left: 0;
  object-fit: cover;
  transform-origin: top left;
  pointer-events: none;
  user-select: none;
}

.preview-iframe {
  position: absolute;
  top: 0;
  left: 0;
  border: none;
  transform-origin: top left;
  pointer-events: none;
}

.preview-loading-overlay {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(12, 12, 16, 0.3);
  pointer-events: none;
}

.overlay-card__actions {
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  background: rgba(0, 0, 0, 0.18);
}
</style>
