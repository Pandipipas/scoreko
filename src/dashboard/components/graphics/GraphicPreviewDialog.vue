<script setup lang="ts">
import { computed } from 'vue';
import {
  SAMPLE_PREVIEW_FORMATS,
  type GraphicConfig,
  type PreviewBackdrop,
  type SamplePreviewFormat,
} from '@/shared/graphics';
import { useOverlayPreview } from '../../composables/useOverlayPreview';
import { t } from '../../i18n';
import GraphicBackdropSwitcher from './GraphicBackdropSwitcher.vue';

defineOptions({ name: 'GraphicPreviewDialog' });

interface Props {
  modelValue: boolean;
  label: string;
  graphic: GraphicConfig | null;
  url: string;
  previewUrl?: string;
  backdrop: PreviewBackdrop;
  backdropImageUrl?: string;
  ingameAvailable?: boolean;
  showSampleFormat?: boolean;
  sampleFormat?: SamplePreviewFormat;
  copied?: boolean;
}

const props = withDefaults(defineProps<Props>(), {
  previewUrl: undefined,
  backdropImageUrl: '',
  ingameAvailable: false,
  showSampleFormat: false,
  sampleFormat: '1v1',
  copied: false,
});

const emit = defineEmits<{
  'update:modelValue': [value: boolean];
  'update:backdrop': [value: PreviewBackdrop];
  'update:sampleFormat': [value: SamplePreviewFormat];
  'backdrop-image-error': [];
  copy: [];
  'open-browser': [];
}>();

const showIngameImage = computed(
  () => props.backdrop === 'ingame' && props.ingameAvailable && Boolean(props.backdropImageUrl),
);

const {
  reloadKey,
  isIframeLoading,
  iframeUrl,
  layout,
  stageContentStyle,
  onStageResize,
  reloadPreview,
} = useOverlayPreview({
  graphic: () => props.graphic,
  url: () => props.url,
  previewUrl: () => props.previewUrl,
  visible: () => props.modelValue,
  initialStageWidth: 960,
});
</script>

<template>
  <QDialog
    :model-value="modelValue"
    backdrop-filter="blur(4px) brightness(60%)"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <QCard class="glass-panel card-accent-top preview-dialog-card">
      <div class="preview-dialog__header">
        <div class="row items-center q-gutter-x-sm min-w-0">
          <QIcon name="tv" color="primary" size="20px" />
          <span class="text-subtitle1 text-weight-bold ellipsis">
            {{ label }}
          </span>
          <span v-if="graphic" class="app-chip app-chip--primary app-chip--mono">
            {{ graphic.width }}×{{ graphic.height }}
          </span>
        </div>

        <QBtn v-close-popup flat dense round size="sm" color="grey-5" icon="close" />
      </div>

      <div class="preview-dialog__body">
        <div
          v-if="graphic && layout"
          class="dialog-preview-stage"
          :class="`preview-backdrop--${backdrop}`"
          :style="{ height: `${layout.containerHeight}px` }"
        >
          <QResizeObserver @resize="onStageResize" />
          <img
            v-if="showIngameImage"
            :src="backdropImageUrl"
            class="dialog-preview-ingame-image"
            alt=""
            decoding="async"
            :style="stageContentStyle"
            @error="emit('backdrop-image-error')"
          />
          <iframe
            :key="`${iframeUrl}-${reloadKey}`"
            :src="iframeUrl"
            class="dialog-preview-iframe"
            scrolling="no"
            :style="stageContentStyle"
            @load="isIframeLoading = false"
          />
          <div v-if="isIframeLoading" class="preview-loading-overlay">
            <QSpinnerDots color="primary" size="32px" />
          </div>
        </div>
      </div>

      <div class="preview-dialog__footer">
        <div class="row items-center q-gutter-x-sm">
          <GraphicBackdropSwitcher
            :model-value="backdrop"
            :ingame-available="ingameAvailable"
            size="md"
            @update:model-value="emit('update:backdrop', $event)"
          />

          <div
            v-if="showSampleFormat"
            class="sample-format-toggle"
            role="group"
            :aria-label="t('graphicsSampleFormatLabel')"
          >
            <button
              v-for="mode in SAMPLE_PREVIEW_FORMATS"
              :key="mode"
              type="button"
              class="sample-format-toggle__btn"
              :class="{ 'is-active': sampleFormat === mode }"
              :aria-pressed="sampleFormat === mode"
              @click="emit('update:sampleFormat', mode)"
            >
              {{ mode }}
            </button>
          </div>

          <QBtn
            flat
            dense
            no-caps
            size="sm"
            color="grey-4"
            icon="refresh"
            :label="t('graphicsReloadPreview')"
            class="subtle-action-btn"
            @click="reloadPreview"
          />
        </div>

        <div class="row items-center q-gutter-x-sm">
          <QBtn
            flat
            dense
            no-caps
            size="sm"
            color="grey-4"
            icon="open_in_new"
            :label="t('graphicsOpenBrowser')"
            class="subtle-action-btn"
            @click="emit('open-browser')"
          />

          <QBtn
            unelevated
            dense
            no-caps
            size="sm"
            :color="copied ? 'positive' : 'primary'"
            :icon="copied ? 'check' : 'content_copy'"
            :label="copied ? t('graphicsCopiedShort') : t('graphicsCopyUrl')"
            class="primary-action-btn"
            @click="emit('copy')"
          />
        </div>
      </div>
    </QCard>
  </QDialog>
</template>

<style scoped lang="scss">
.preview-dialog-card {
  width: min(1120px, 94vw);
  max-width: 94vw;
  border-radius: 12px !important;
}

.preview-dialog__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 14px 18px 12px;
  border-bottom: 1px solid var(--border-subtle);
}

.preview-dialog__body {
  padding: 16px 18px;
}

.preview-dialog__footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  flex-wrap: wrap;
  padding: 10px 18px 14px;
  border-top: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.16);
}

.dialog-preview-stage {
  width: 100%;
  position: relative;
  overflow: hidden;
  border-radius: 10px;
  border: 1px solid var(--border-subtle);
}

.dialog-preview-iframe {
  position: absolute;
  top: 0;
  left: 0;
  border: none;
  transform-origin: top left;
  pointer-events: none;
}

.dialog-preview-ingame-image {
  position: absolute;
  top: 0;
  left: 0;
  object-fit: cover;
  transform-origin: top left;
  pointer-events: none;
  user-select: none;
}

.preview-loading-overlay {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(12, 12, 16, 0.35);
  pointer-events: none;
}

.preview-backdrop--ingame,
.preview-backdrop--dark {
  background-color: #0b0c10;
}

.preview-backdrop--light {
  background-color: #e6e9ef;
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
</style>
