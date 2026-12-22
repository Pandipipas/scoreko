<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import {
  calculatePreviewLayout,
  type GraphicConfig,
  type PreviewBackdrop,
} from '@/shared/graphics';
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
  copied?: boolean;
}

const props = withDefaults(defineProps<Props>(), {
  previewUrl: undefined,
  backdropImageUrl: '',
  ingameAvailable: false,
  copied: false,
});

const emit = defineEmits<{
  'update:modelValue': [value: boolean];
  'update:backdrop': [value: PreviewBackdrop];
  'backdrop-image-error': [];
  copy: [];
  'open-browser': [];
}>();

const stageWidth = ref(960);
const reloadKey = ref(0);
const isIframeLoading = ref(true);

const showIngameImage = computed(
  () => props.backdrop === 'ingame' && props.ingameAvailable && Boolean(props.backdropImageUrl),
);

const layout = computed(() => {
  if (!props.graphic) return null;
  return calculatePreviewLayout(stageWidth.value, props.graphic, 'full');
});

const stageContentStyle = computed(() => {
  if (!layout.value) return undefined;
  return {
    width: `${layout.value.iframeWidth}px`,
    height: `${layout.value.iframeHeight}px`,
    transform: `translate(${layout.value.translateX}px, ${layout.value.translateY}px) scale(${layout.value.scale})`,
  };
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
</style>
