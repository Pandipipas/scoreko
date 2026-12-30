import { computed, ref, watch, type ComputedRef, type Ref } from 'vue';
import {
  calculatePreviewLayout,
  type GraphicConfig,
  type PreviewLayout,
  type PreviewMode,
} from '@/shared/graphics';

export interface UseOverlayPreviewOptions {
  graphic: () => GraphicConfig | null;
  url: () => string;
  previewUrl: () => string | undefined;
  visible: () => boolean;
  mode?: () => PreviewMode;
  initialStageWidth?: number;
}

export function useOverlayPreview(options: UseOverlayPreviewOptions): {
  stageWidth: Ref<number>;
  reloadKey: Ref<number>;
  isIframeLoading: Ref<boolean>;
  iframeUrl: ComputedRef<string>;
  layout: ComputedRef<PreviewLayout | null>;
  stageContentStyle: ComputedRef<{ width: string; height: string; transform: string } | undefined>;
  onStageResize: (size: { width: number; height: number }) => void;
  reloadPreview: () => void;
} {
  const stageWidth = ref(options.initialStageWidth ?? 560);
  const reloadKey = ref(0);
  const isIframeLoading = ref(true);

  const iframeUrl = computed(() => options.previewUrl() || options.url());

  const layout = computed(() => {
    const graphic = options.graphic();
    if (!graphic) return null;
    return calculatePreviewLayout(
      stageWidth.value,
      graphic,
      options.mode ? options.mode() : 'full',
    );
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

  watch(
    () => [options.visible(), iframeUrl.value] as const,
    ([visible]) => {
      if (visible) {
        isIframeLoading.value = true;
      }
    },
  );

  return {
    stageWidth,
    reloadKey,
    isIframeLoading,
    iframeUrl,
    layout,
    stageContentStyle,
    onStageResize,
    reloadPreview,
  };
}
