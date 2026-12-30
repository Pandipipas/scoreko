<script setup lang="ts">
import { computed, nextTick, onUnmounted, ref, watch } from 'vue';
import { useRoute } from 'vue-router';
import { useDashboardUi } from '../../composables/useDashboardUi';
import { locale, setLocale, t } from '../../i18n';
import {
  TOUR_DEFINITIONS,
  computeTourPopoverPosition,
  type TourPopoverPosition,
  type TourRect,
  type TourStepDefinition,
} from '../../util/onboarding-tour';

defineOptions({ name: 'OnboardingTour' });

interface Props {
  isMobile: boolean;
  drawerOpen: boolean;
}

const props = defineProps<Props>();

const emit = defineEmits<{
  'set-drawer': [open: boolean];
}>();

const SPOTLIGHT_PADDING = 8;

const route = useRoute();
const ux = useDashboardUi();

const popoverRef = ref<HTMLElement | null>(null);
const targetRects = ref<TourRect[]>([]);
const popoverPosition = ref<TourPopoverPosition>({
  top: 0,
  left: 0,
  placement: 'center',
  arrowSide: 'none',
  arrowOffset: 0,
});

const openedDrawerForStep = ref(false);
let resizeObserver: ResizeObserver | null = null;
let rafId: number | null = null;
let settleTimer: ReturnType<typeof setTimeout> | null = null;

const steps = computed<readonly TourStepDefinition[]>(() =>
  ux.activeTourId.value ? TOUR_DEFINITIONS[ux.activeTourId.value] : [],
);

const currentStep = computed<TourStepDefinition | null>(
  () => steps.value[ux.tourStepIndex.value] ?? null,
);

const isFirstStep = computed(() => ux.tourStepIndex.value === 0);
const isLastStep = computed(
  () => steps.value.length > 0 && ux.tourStepIndex.value === steps.value.length - 1,
);

const nextButtonLabel = computed(() => {
  if (isLastStep.value) return t('tourFinish');
  if (isFirstStep.value && currentStep.value?.preferredPlacement === 'center') {
    return t('tourStart');
  }
  return t('tourNext');
});

const hasSpotlights = computed(() => targetRects.value.length > 0);

const popoverStyle = computed(() => ({
  top: `${popoverPosition.value.top}px`,
  left: `${popoverPosition.value.left}px`,
}));

const arrowStyle = computed(() => {
  const { arrowSide, arrowOffset } = popoverPosition.value;
  if (arrowSide === 'top' || arrowSide === 'bottom') {
    return { left: `${arrowOffset}px` };
  }
  if (arrowSide === 'left' || arrowSide === 'right') {
    return { top: `${arrowOffset}px` };
  }
  return {};
});

const computeUnionRect = (rects: TourRect[]): TourRect | null => {
  if (rects.length === 0) return null;
  let minLeft = rects[0]!.left;
  let minTop = rects[0]!.top;
  let maxRight = rects[0]!.left + rects[0]!.width;
  let maxBottom = rects[0]!.top + rects[0]!.height;
  for (let i = 1; i < rects.length; i += 1) {
    const r = rects[i]!;
    minLeft = Math.min(minLeft, r.left);
    minTop = Math.min(minTop, r.top);
    maxRight = Math.max(maxRight, r.left + r.width);
    maxBottom = Math.max(maxBottom, r.top + r.height);
  }
  return {
    left: minLeft,
    top: minTop,
    width: maxRight - minLeft,
    height: maxBottom - minTop,
  };
};

const clearTimers = () => {
  if (rafId !== null) {
    cancelAnimationFrame(rafId);
    rafId = null;
  }
  if (settleTimer !== null) {
    clearTimeout(settleTimer);
    settleTimer = null;
  }
};

const disconnectObserver = () => {
  if (resizeObserver) {
    resizeObserver.disconnect();
    resizeObserver = null;
  }
};

const restoreMobileDrawer = () => {
  if (openedDrawerForStep.value && props.isMobile) {
    emit('set-drawer', false);
  }
  openedDrawerForStep.value = false;
};

const measureCurrentStep = () => {
  const step = currentStep.value;
  if (!ux.isTourOpen.value || !step) return;

  const viewport = { width: window.innerWidth, height: window.innerHeight };
  const popoverEl = popoverRef.value;
  const popoverSize = popoverEl
    ? { width: popoverEl.offsetWidth || 340, height: popoverEl.offsetHeight || 190 }
    : { width: Math.min(340, viewport.width - 32), height: 190 };

  if (!step.selector || step.preferredPlacement === 'center') {
    targetRects.value = [];
    popoverPosition.value = computeTourPopoverPosition(null, popoverSize, viewport, 'center');
    return;
  }

  const elements = Array.from(document.querySelectorAll(step.selector));
  const measured: TourRect[] = [];
  for (const el of elements) {
    const rect = el.getBoundingClientRect();
    if (rect.width === 0 && rect.height === 0) continue;
    measured.push({
      top: Math.max(4, rect.top - SPOTLIGHT_PADDING),
      left: Math.max(4, rect.left - SPOTLIGHT_PADDING),
      width: Math.min(viewport.width - 8, rect.width + SPOTLIGHT_PADDING * 2),
      height: Math.min(viewport.height - 8, rect.height + SPOTLIGHT_PADDING * 2),
    });
  }

  targetRects.value = measured;
  const anchorRect = computeUnionRect(measured);
  popoverPosition.value = computeTourPopoverPosition(
    anchorRect,
    popoverSize,
    viewport,
    anchorRect ? step.preferredPlacement : 'center',
  );
};

const scheduleMeasure = () => {
  if (rafId !== null) cancelAnimationFrame(rafId);
  rafId = requestAnimationFrame(() => {
    rafId = null;
    measureCurrentStep();
  });
};

const focusCurrentStep = async () => {
  clearTimers();
  disconnectObserver();

  const step = currentStep.value;
  if (!ux.isTourOpen.value || !step) {
    restoreMobileDrawer();
    targetRects.value = [];
    return;
  }

  if (step.requiresSidebar && props.isMobile && !props.drawerOpen) {
    openedDrawerForStep.value = true;
    emit('set-drawer', true);
    await nextTick();
    // wait for QDrawer slide-in animation before measuring
    settleTimer = setTimeout(() => {
      settleTimer = null;
      attachAndMeasure(step);
    }, 280);
    return;
  }

  if (!step.requiresSidebar && openedDrawerForStep.value) {
    restoreMobileDrawer();
    await nextTick();
  }

  await nextTick();
  attachAndMeasure(step);
};

const attachAndMeasure = (step: TourStepDefinition) => {
  if (step.selector) {
    const elements = Array.from(document.querySelectorAll(step.selector));
    if (elements.length > 0) {
      const firstEl = elements[0]!;
      const rect = firstEl.getBoundingClientRect();
      const outOfView = rect.top < 16 || rect.bottom > window.innerHeight - 16;
      if (outOfView) {
        firstEl.scrollIntoView({ behavior: 'smooth', block: 'center', inline: 'nearest' });
        settleTimer = setTimeout(() => {
          settleTimer = null;
          scheduleMeasure();
        }, 320);
      }

      if (typeof ResizeObserver !== 'undefined') {
        resizeObserver = new ResizeObserver(scheduleMeasure);
        for (const el of elements) {
          resizeObserver.observe(el);
        }
      }
    }
  }

  measureCurrentStep();
  // re-measure once the popover settles to its actual rendered height
  void nextTick(scheduleMeasure);
};

const finishTour = () => {
  restoreMobileDrawer();
  ux.closeTour(true);
};

const goNext = () => {
  if (isLastStep.value) {
    finishTour();
    return;
  }
  ux.tourStepIndex.value += 1;
};

const goBack = () => {
  if (isFirstStep.value) return;
  ux.tourStepIndex.value -= 1;
};

const jumpToStep = (index: number) => {
  if (index < 0 || index >= steps.value.length) return;
  ux.tourStepIndex.value = index;
};

const onKeydown = (event: KeyboardEvent) => {
  if (!ux.isTourOpen.value) return;
  if (event.key === 'Escape') {
    event.preventDefault();
    event.stopPropagation();
    finishTour();
  } else if (event.key === 'ArrowRight' || event.key === 'Enter') {
    event.preventDefault();
    event.stopPropagation();
    goNext();
  } else if (event.key === 'ArrowLeft') {
    event.preventDefault();
    event.stopPropagation();
    goBack();
  }
};

const onViewportChange = () => {
  if (ux.isTourOpen.value) {
    scheduleMeasure();
  }
};

const addListeners = () => {
  window.addEventListener('keydown', onKeydown, true);
  window.addEventListener('resize', onViewportChange);
  window.addEventListener('scroll', onViewportChange, true);
};

const removeListeners = () => {
  window.removeEventListener('keydown', onKeydown, true);
  window.removeEventListener('resize', onViewportChange);
  window.removeEventListener('scroll', onViewportChange, true);
};

watch(
  () => ux.isTourOpen.value,
  (open) => {
    if (open) {
      addListeners();
      void focusCurrentStep();
    } else {
      removeListeners();
      clearTimers();
      disconnectObserver();
      restoreMobileDrawer();
      targetRects.value = [];
    }
  },
  { immediate: true },
);

watch(
  () => [ux.activeTourId.value, ux.tourStepIndex.value],
  () => {
    if (ux.isTourOpen.value) {
      void focusCurrentStep();
    }
  },
);

watch(
  () => route.path,
  () => {
    if (ux.isTourOpen.value) {
      restoreMobileDrawer();
      ux.closeTour(false);
    }
  },
);

onUnmounted(() => {
  removeListeners();
  clearTimers();
  disconnectObserver();
});
</script>

<template>
  <Teleport to="body">
    <Transition name="tour-fade">
      <div
        v-if="ux.isTourOpen.value && currentStep"
        class="tour-layer"
        role="dialog"
        aria-modal="true"
        :aria-label="t(currentStep.titleKey)"
      >
        <div
          class="tour-backdrop"
          :class="{ 'tour-backdrop--dimmed': !hasSpotlights }"
          @click.stop
        />

        <svg v-if="hasSpotlights" class="tour-mask-svg" aria-hidden="true">
          <defs>
            <mask id="scoreko-tour-spotlight-mask">
              <rect x="0" y="0" width="100%" height="100%" fill="white" />
              <rect
                v-for="(rect, idx) in targetRects"
                :key="`mask-${idx}`"
                :x="rect.left"
                :y="rect.top"
                :width="rect.width"
                :height="rect.height"
                rx="12"
                ry="12"
                fill="black"
              />
            </mask>
          </defs>
          <rect
            x="0"
            y="0"
            width="100%"
            height="100%"
            fill="rgba(6, 8, 14, 0.74)"
            mask="url(#scoreko-tour-spotlight-mask)"
          />
        </svg>

        <div
          v-for="(rect, idx) in targetRects"
          :key="`ring-${idx}`"
          class="tour-spotlight"
          :style="{
            top: `${rect.top}px`,
            left: `${rect.left}px`,
            width: `${rect.width}px`,
            height: `${rect.height}px`,
          }"
        />

        <div
          ref="popoverRef"
          class="tour-popover glass-panel"
          :class="`tour-popover--arrow-${popoverPosition.arrowSide}`"
          :style="popoverStyle"
        >
          <span
            v-if="popoverPosition.arrowSide !== 'none'"
            class="tour-popover__arrow"
            :class="`tour-popover__arrow--${popoverPosition.arrowSide}`"
            :style="arrowStyle"
          />

          <div class="tour-popover__inner card-accent-top">
            <div class="tour-popover__header">
              <div class="row items-center no-wrap q-gutter-x-sm min-w-0">
                <div class="tour-popover__icon">
                  <QIcon :name="currentStep.icon" color="primary" size="18px" />
                </div>
                <div class="text-subtitle2 text-weight-bold ellipsis">
                  {{ t(currentStep.titleKey) }}
                </div>
              </div>

              <div class="row items-center no-wrap q-gutter-x-xs">
                <span class="app-chip app-chip--primary app-chip--mono">
                  {{
                    t('tourStepCounter', {
                      current: ux.tourStepIndex.value + 1,
                      total: steps.length,
                    })
                  }}
                </span>
                <QBtn
                  flat
                  round
                  dense
                  size="xs"
                  icon="close"
                  color="grey-5"
                  :aria-label="t('tourSkip')"
                  @click="finishTour"
                />
              </div>
            </div>

            <div class="tour-popover__body text-body2">
              {{ t(currentStep.descKey) }}
              <div
                v-if="currentStep.id === 'dashboard-welcome'"
                class="tour-welcome-lang row items-center no-wrap q-gutter-x-xs"
              >
                <QIcon name="translate" size="16px" color="grey-5" class="q-mr-xs" />
                <QBtn
                  flat
                  dense
                  no-caps
                  size="sm"
                  :label="t('languageEnglish')"
                  class="tour-lang-btn"
                  :class="{ 'is-active': locale === 'en' }"
                  @click="setLocale('en')"
                />
                <QBtn
                  flat
                  dense
                  no-caps
                  size="sm"
                  :label="t('languageSpanish')"
                  class="tour-lang-btn"
                  :class="{ 'is-active': locale === 'es' }"
                  @click="setLocale('es')"
                />
              </div>
            </div>

            <div class="tour-popover__footer">
              <div class="tour-dots" role="tablist">
                <button
                  v-for="(step, idx) in steps"
                  :key="step.id"
                  type="button"
                  class="tour-dot"
                  :class="{ 'is-active': idx === ux.tourStepIndex.value }"
                  :aria-label="t('tourStepCounter', { current: idx + 1, total: steps.length })"
                  :aria-selected="idx === ux.tourStepIndex.value"
                  @click="jumpToStep(idx)"
                />
              </div>

              <div class="row items-center no-wrap q-gutter-x-xs">
                <QBtn
                  v-if="!isLastStep"
                  flat
                  dense
                  no-caps
                  size="sm"
                  color="grey-5"
                  :label="t('tourSkip')"
                  class="subtle-action-btn"
                  @click="finishTour"
                />
                <QBtn
                  v-if="!isFirstStep"
                  flat
                  dense
                  no-caps
                  size="sm"
                  color="grey-3"
                  :label="t('tourBack')"
                  class="subtle-action-btn"
                  @click="goBack"
                />
                <QBtn
                  unelevated
                  dense
                  no-caps
                  size="sm"
                  color="primary"
                  :label="nextButtonLabel"
                  class="primary-action-btn tour-next-btn"
                  @click="goNext"
                />
              </div>
            </div>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped lang="scss">
.tour-layer {
  position: fixed;
  inset: 0;
  z-index: 6000;
  pointer-events: auto;
}

.tour-backdrop {
  position: fixed;
  inset: 0;
  background: transparent;
  transition: background-color 0.22s ease;

  &--dimmed {
    background: rgba(6, 8, 14, 0.74);
    backdrop-filter: blur(2px);
    -webkit-backdrop-filter: blur(2px);
  }
}

.tour-mask-svg {
  position: fixed;
  inset: 0;
  width: 100vw;
  height: 100vh;
  pointer-events: none;
}

.tour-spotlight {
  position: fixed;
  border-radius: 12px;
  border: 2px solid rgba(230, 107, 60, 0.85);
  box-shadow: 0 0 24px rgba(230, 107, 60, 0.32);
  pointer-events: none;
  transition:
    top 0.26s cubic-bezier(0.4, 0, 0.2, 1),
    left 0.26s cubic-bezier(0.4, 0, 0.2, 1),
    width 0.26s cubic-bezier(0.4, 0, 0.2, 1),
    height 0.26s cubic-bezier(0.4, 0, 0.2, 1);
}

.tour-popover {
  position: fixed;
  width: min(360px, calc(100vw - 32px));
  background: rgba(20, 22, 30, 0.96) !important;
  border: 1px solid var(--border-medium) !important;
  overflow: visible !important;
  z-index: 6002;
  transition:
    top 0.24s cubic-bezier(0.4, 0, 0.2, 1),
    left 0.24s cubic-bezier(0.4, 0, 0.2, 1);
}

.tour-popover__inner {
  border-radius: 11px;
  overflow: hidden;
}

.tour-popover__arrow {
  position: absolute;
  width: 12px;
  height: 12px;
  background: rgba(20, 22, 30, 0.96);
  border: 1px solid var(--border-medium);
  transform: rotate(45deg);
  pointer-events: none;

  &--top {
    top: -7px;
    margin-left: -6px;
    border-right: none;
    border-bottom: none;
  }

  &--bottom {
    bottom: -7px;
    margin-left: -6px;
    border-left: none;
    border-top: none;
  }

  &--left {
    left: -7px;
    margin-top: -6px;
    border-right: none;
    border-top: none;
  }

  &--right {
    right: -7px;
    margin-top: -6px;
    border-left: none;
    border-bottom: none;
  }
}

.tour-popover__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 13px 14px 10px;
  border-bottom: 1px solid var(--border-subtle);
}

.tour-popover__icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  border-radius: 8px;
  background: var(--bg-primary-transparent);
  border: 1px solid rgba(230, 107, 60, 0.35);
  flex-shrink: 0;
}

.tour-popover__body {
  padding: 12px 14px 14px;
  color: var(--text-muted);
  line-height: 1.45;
  font-size: 0.85rem;
}

.tour-welcome-lang {
  margin-top: 12px;
  padding-top: 10px;
  border-top: 1px solid var(--border-subtle);
}

.tour-lang-btn {
  padding: 2px 10px;
  border-radius: 6px;
  color: var(--text-muted);
  border: 1px solid var(--border-subtle);

  &.is-active {
    color: var(--q-primary);
    background: var(--bg-primary-transparent);
    border-color: rgba(230, 107, 60, 0.45);
  }
}

.tour-popover__footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 10px 14px 12px;
  border-top: 1px solid var(--border-subtle);
  background: rgba(0, 0, 0, 0.18);
  border-radius: 0 0 11px 11px;
}

.tour-dots {
  display: inline-flex;
  align-items: center;
  gap: 5px;
}

.tour-dot {
  width: 7px;
  height: 7px;
  padding: 0;
  border: none;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.2);
  cursor: pointer;
  transition:
    width 0.18s ease,
    background-color 0.18s ease;

  &:hover {
    background: rgba(255, 255, 255, 0.42);
  }

  &.is-active {
    width: 18px;
    background: var(--q-primary);
  }
}

.tour-next-btn {
  padding: 0 12px;
}

.min-w-0 {
  min-width: 0;
}

.tour-fade-enter-active,
.tour-fade-leave-active {
  transition: opacity 0.2s ease;
}

.tour-fade-enter-from,
.tour-fade-leave-to {
  opacity: 0;
}
</style>
