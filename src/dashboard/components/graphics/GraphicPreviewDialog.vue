<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import {
  calculatePreviewLayout,
  type GraphicConfig,
  type PreviewBackdrop,
} from '@/shared/graphics';
import { t } from '../../i18n';

defineOptions({ name: 'GraphicPreviewDialog' });

interface Props {
  modelValue: boolean;
  label: string;
  graphic: GraphicConfig | null;
  url: string;
  previewUrl?: string;
  backdrop: PreviewBackdrop;
  copied?: boolean;
}

const props = withDefaults(defineProps<Props>(), {
  previewUrl: undefined,
  copied: false,
});

const emit = defineEmits<{
  'update:modelValue': [value: boolean];
  'update:backdrop': [value: PreviewBackdrop];
  copy: [];
  'open-browser': [];
}>();

const stageWidth = ref(960);
const reloadKey = ref(0);
const isIframeLoading = ref(true);

type BackdropLabelKey =
  | 'graphicsBackdropChecker'
  | 'graphicsBackdropDark'
  | 'graphicsBackdropLight'
  | 'graphicsBackdropChroma';

const backdropOptions: Array<{
  value: PreviewBackdrop;
  labelKey: BackdropLabelKey;
  swatchClass: string;
}> = [
  {
    value: 'checker',
    labelKey: 'graphicsBackdropChecker',
    swatchClass: 'backdrop-swatch--checker',
  },
  { value: 'dark', labelKey: 'graphicsBackdropDark', swatchClass: 'backdrop-swatch--dark' },
  { value: 'light', labelKey: 'graphicsBackdropLight', swatchClass: 'backdrop-swatch--light' },
  { value: 'chroma', labelKey: 'graphicsBackdropChroma', swatchClass: 'backdrop-swatch--chroma' },
];

const layout = computed(() => {
  if (!props.graphic) return null;
  return calculatePreviewLayout(stageWidth.value, props.graphic, 'full');
});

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
  () => [props.modelValue, iframeUrl.value] as const,
  ([open]) => {
    if (open) {
      isIframeLoading.value = true;
    }
  },
);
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
          <iframe
            :key="`${iframeUrl}-${reloadKey}`"
            :src="iframeUrl"
            class="dialog-preview-iframe"
            scrolling="no"
            :style="{
              width: `${layout.iframeWidth}px`,
              height: `${layout.iframeHeight}px`,
              transform: `translate(${layout.translateX}px, ${layout.translateY}px) scale(${layout.scale})`,
            }"
            @load="isIframeLoading = false"
          />
          <div v-if="isIframeLoading" class="preview-loading-overlay">
            <QSpinnerDots color="primary" size="32px" />
          </div>
        </div>
      </div>

      <div class="preview-dialog__footer">
        <div class="row items-center q-gutter-x-sm">
          <div class="backdrop-switcher row items-center no-wrap">
            <button
              v-for="option in backdropOptions"
              :key="option.value"
              type="button"
              class="backdrop-swatch"
              :class="[
                option.swatchClass,
                { 'backdrop-swatch--active': backdrop === option.value },
              ]"
              :aria-label="t(option.labelKey)"
              @click="emit('update:backdrop', option.value)"
            >
              <QTooltip class="glass-tooltip">
                {{ t(option.labelKey) }}
              </QTooltip>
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

<style scoped>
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

.preview-loading-overlay {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(12, 12, 16, 0.35);
  pointer-events: none;
}

.preview-backdrop--checker {
  background-image:
    repeating-linear-gradient(
      45deg,
      #121212 25%,
      transparent 25%,
      transparent 75%,
      #121212 75%,
      #121212
    ),
    repeating-linear-gradient(45deg, #121212 25%, #1c1c20 25%, #1c1c20 75%, #121212 75%, #121212);
  background-position:
    0 0,
    10px 10px;
  background-size: 20px 20px;
  background-color: #1c1c20;
}

.preview-backdrop--dark {
  background-color: #0b0c10;
}

.preview-backdrop--light {
  background-color: #e6e9ef;
}

.preview-backdrop--chroma {
  background-color: #00b140;
}

.backdrop-switcher {
  gap: 5px;
  height: 28px;
  padding: 0 8px;
  border-radius: 999px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
}

.backdrop-swatch {
  width: 14px;
  height: 14px;
  border-radius: 50%;
  border: 1.5px solid rgba(255, 255, 255, 0.25);
  cursor: pointer;
  padding: 0;
  transition:
    transform 120ms ease,
    border-color 120ms ease,
    box-shadow 120ms ease;
}

.backdrop-swatch:hover {
  transform: scale(1.12);
}

.backdrop-swatch--active {
  border-color: var(--q-primary);
  box-shadow: 0 0 0 2px rgba(230, 107, 60, 0.35);
}

.backdrop-swatch--checker {
  background-image:
    linear-gradient(45deg, #3a3a42 25%, transparent 25%),
    linear-gradient(-45deg, #3a3a42 25%, transparent 25%),
    linear-gradient(45deg, transparent 75%, #3a3a42 75%),
    linear-gradient(-45deg, transparent 75%, #3a3a42 75%);
  background-size: 8px 8px;
  background-position:
    0 0,
    0 4px,
    4px -4px,
    -4px 0;
  background-color: #1a1a20;
}

.backdrop-swatch--dark {
  background-color: #0b0c10;
}

.backdrop-swatch--light {
  background-color: #e6e9ef;
}

.backdrop-swatch--chroma {
  background-color: #00b140;
}
</style>
