<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import type { BracketSet } from '@/types';
import { t } from '../../i18n';
import { useBracketStore } from '../../stores/bracket';
import {
  BRACKET_CARD_HEIGHT,
  BRACKET_CARD_WIDTH,
  BRACKET_HEADER_HEIGHT,
  BRACKET_PADDING_Y,
  computeBracketTierLayout,
  filterVisibleBracketConnectors,
  filterVisibleBracketNodes,
  type BracketConnectorEdge,
  type BracketRoundColumn,
  type BracketTierLayout,
  type BracketViewportRect,
} from '../../util/bracket-layout';
import BracketMatchCard from './BracketMatchCard.vue';

defineOptions({ name: 'BracketTreeView' });

interface Props {
  matches: BracketSet[];
  highlightedIds?: Set<string>;
  dimmedIds?: Set<string>;
  newPlayableMatchIds?: Set<string>;
}

const props = defineProps<Props>();
const bracketStore = useBracketStore();

const MIN_ZOOM = 0.65;
const MAX_ZOOM = 1.25;
const ZOOM_STEP = 0.1;
const VIEWPORT_OVERSCAN_PX = 360;

const zoom = ref(1);
const scrollContainer = ref<HTMLElement | null>(null);
const isDragging = ref(false);
const startX = ref(0);
const startY = ref(0);
const initialScrollLeft = ref(0);
const initialScrollTop = ref(0);

const viewport = ref({ left: 0, top: 0, width: 1200, height: 700 });
const tierOffsets = ref<Record<'winners' | 'losers', number>>({ winners: 0, losers: 0 });
const tierSizerEls: Partial<Record<'winners' | 'losers', HTMLElement>> = {};
let scrollRafId: number | null = null;
let resizeObserver: ResizeObserver | null = null;

const setTierSizerRef = (key: 'winners' | 'losers', el: unknown) => {
  if (el instanceof HTMLElement) {
    tierSizerEls[key] = el;
  } else {
    delete tierSizerEls[key];
  }
};

const syncViewport = () => {
  const container = scrollContainer.value;
  if (!container) return;
  const left = container.scrollLeft;
  const top = container.scrollTop;
  const width = container.clientWidth || 1200;
  const height = container.clientHeight || 700;
  const current = viewport.value;
  if (
    current.left !== left ||
    current.top !== top ||
    current.width !== width ||
    current.height !== height
  ) {
    viewport.value = { left, top, width, height };
  }
};

const measureTierOffsets = () => {
  const container = scrollContainer.value;
  if (!container) return;
  const containerTop = container.getBoundingClientRect().top;
  const next: Record<'winners' | 'losers', number> = { winners: 0, losers: 0 };
  for (const key of ['winners', 'losers'] as const) {
    const el = tierSizerEls[key];
    if (el) {
      next[key] = el.getBoundingClientRect().top - containerTop + container.scrollTop;
    }
  }
  if (next.winners !== tierOffsets.value.winners || next.losers !== tierOffsets.value.losers) {
    tierOffsets.value = next;
  }
};

const onScroll = () => {
  if (scrollRafId !== null) return;
  scrollRafId = requestAnimationFrame(() => {
    scrollRafId = null;
    syncViewport();
  });
};

const zoomPercent = computed(() => `${Math.round(zoom.value * 100)}%`);

const zoomOut = () => {
  zoom.value = Math.max(MIN_ZOOM, Math.round((zoom.value - ZOOM_STEP) * 100) / 100);
};

const zoomIn = () => {
  zoom.value = Math.min(MAX_ZOOM, Math.round((zoom.value + ZOOM_STEP) * 100) / 100);
};

const resetZoom = () => {
  zoom.value = 1;
};

const buildColumns = (matches: BracketSet[], isLosers: boolean): BracketRoundColumn[] => {
  const map = new Map<number, BracketSet[]>();
  for (const match of matches) {
    if (isLosers ? match.round < 0 : match.round > 0) {
      let list = map.get(match.round);
      if (!list) {
        list = [];
        map.set(match.round, list);
      }
      list.push(match);
    }
  }
  return Array.from(map.entries())
    .sort((a, b) => (isLosers ? b[0] - a[0] : a[0] - b[0]))
    .map(([round, roundMatches]) => ({
      round,
      title: roundMatches[0]?.fullRoundText || `Round ${Math.abs(round)}`,
      matches: roundMatches,
    }));
};

const winnersLayout = computed<BracketTierLayout>(() =>
  computeBracketTierLayout(buildColumns(props.matches, false)),
);

const losersLayout = computed<BracketTierLayout>(() =>
  computeBracketTierLayout(buildColumns(props.matches, true)),
);

const tiers = computed(() => {
  const list: Array<{
    key: 'winners' | 'losers';
    title: string;
    titleClass: string;
    layout: BracketTierLayout;
  }> = [];
  if (winnersLayout.value.columns.length > 0) {
    list.push({
      key: 'winners',
      title: t('bracketWinnersBracket'),
      titleClass: 'text-primary',
      layout: winnersLayout.value,
    });
  }
  if (losersLayout.value.columns.length > 0) {
    list.push({
      key: 'losers',
      title: t('bracketLosersBracket'),
      titleClass: 'text-orange',
      layout: losersLayout.value,
    });
  }
  return list;
});

const visibleTiers = computed(() => {
  const currentZoom = zoom.value;
  const vp = viewport.value;
  const offsets = tierOffsets.value;

  return tiers.value.map((tier) => {
    const tierTop = offsets[tier.key] ?? 0;
    const rect: BracketViewportRect = {
      minX: (vp.left - VIEWPORT_OVERSCAN_PX) / currentZoom,
      maxX: (vp.left + vp.width + VIEWPORT_OVERSCAN_PX) / currentZoom,
      minY: (vp.top - tierTop - VIEWPORT_OVERSCAN_PX) / currentZoom,
      maxY: (vp.top + vp.height - tierTop + VIEWPORT_OVERSCAN_PX) / currentZoom,
    };

    return {
      ...tier,
      visibleNodes: filterVisibleBracketNodes(tier.layout.columns, rect),
      visibleConnectors: filterVisibleBracketConnectors(tier.layout.connectors, rect),
    };
  });
});

watch(
  [zoom, tiers],
  () => {
    void nextTick(() => {
      syncViewport();
      measureTierOffsets();
    });
  },
  { flush: 'post' },
);

onMounted(() => {
  syncViewport();
  measureTierOffsets();
  if (scrollContainer.value && typeof ResizeObserver !== 'undefined') {
    resizeObserver = new ResizeObserver(() => {
      syncViewport();
      measureTierOffsets();
    });
    resizeObserver.observe(scrollContainer.value);
  }
});

onUnmounted(() => {
  if (scrollRafId !== null) {
    cancelAnimationFrame(scrollRafId);
    scrollRafId = null;
  }
  resizeObserver?.disconnect();
  resizeObserver = null;
});

const getConnectorClass = (edge: BracketConnectorEdge, tierKey: 'winners' | 'losers') => {
  const isHighlighted =
    Boolean(props.highlightedIds?.has(edge.fromMatchId)) ||
    Boolean(props.highlightedIds?.has(edge.toMatchId));
  const isDimmed =
    Boolean(props.dimmedIds?.has(edge.fromMatchId)) &&
    Boolean(props.dimmedIds?.has(edge.toMatchId));

  return {
    'bracket-connector--highlighted': isHighlighted,
    'bracket-connector--completed': !isHighlighted && edge.fromCompleted,
    'bracket-connector--losers': tierKey === 'losers',
    'bracket-connector--dimmed': isDimmed,
  };
};

const onDragStart = (e: MouseEvent) => {
  if (!scrollContainer.value || e.button !== 0) return;
  if ((e.target as HTMLElement).closest('.q-btn, .bracket-node-card, .q-menu')) return;

  isDragging.value = true;
  startX.value = e.pageX;
  startY.value = e.pageY;
  initialScrollLeft.value = scrollContainer.value.scrollLeft;
  initialScrollTop.value = scrollContainer.value.scrollTop;
};

const onDragMove = (e: MouseEvent) => {
  if (!isDragging.value || !scrollContainer.value) return;
  e.preventDefault();
  scrollContainer.value.scrollLeft = initialScrollLeft.value - (e.pageX - startX.value) * 1.25;
  scrollContainer.value.scrollTop = initialScrollTop.value - (e.pageY - startY.value) * 1.25;
};

const onDragEnd = () => {
  isDragging.value = false;
};
</script>

<template>
  <div class="bracket-tree-root q-mt-sm">
    <div class="bracket-tree-toolbar">
      <div class="row items-center q-gutter-x-xs text-caption text-grey-5">
        <QIcon name="pan_tool" color="grey-6" size="15px" />
        <span>{{ t('tooltipDragToScroll') }}</span>
      </div>

      <div class="bracket-zoom-controls">
        <QBtn
          flat
          round
          dense
          size="xs"
          icon="remove"
          color="grey-4"
          :aria-label="t('bracketZoomOut')"
          :disable="zoom <= MIN_ZOOM"
          @click="zoomOut"
        >
          <QTooltip class="glass-tooltip">
            {{ t('bracketZoomOut') }}
          </QTooltip>
        </QBtn>
        <QBtn
          flat
          dense
          no-caps
          size="xs"
          color="grey-3"
          class="bracket-zoom-label"
          :label="zoomPercent"
          @click="resetZoom"
        />
        <QBtn
          flat
          round
          dense
          size="xs"
          icon="add"
          color="grey-4"
          :aria-label="t('bracketZoomIn')"
          :disable="zoom >= MAX_ZOOM"
          @click="zoomIn"
        >
          <QTooltip class="glass-tooltip">
            {{ t('bracketZoomIn') }}
          </QTooltip>
        </QBtn>
      </div>
    </div>

    <div
      ref="scrollContainer"
      class="bracket-scroll-viewport"
      :class="{ 'is-dragging': isDragging }"
      @scroll.passive="onScroll"
      @mousedown="onDragStart"
      @mousemove="onDragMove"
      @mouseup="onDragEnd"
      @mouseleave="onDragEnd"
    >
      <div v-for="tier in visibleTiers" :key="tier.key" class="bracket-tier">
        <div class="text-subtitle1 text-weight-bold q-mb-sm" :class="tier.titleClass">
          {{ tier.title }}
        </div>

        <div
          :ref="(el) => setTierSizerRef(tier.key, el)"
          class="bracket-canvas-sizer"
          :style="{
            width: `${Math.ceil(tier.layout.width * zoom)}px`,
            height: `${Math.ceil(tier.layout.height * zoom)}px`,
          }"
        >
          <div
            class="bracket-canvas"
            :style="{
              width: `${tier.layout.width}px`,
              height: `${tier.layout.height}px`,
              transform: `scale(${zoom})`,
            }"
          >
            <div
              v-for="col in tier.layout.columns"
              :key="`header-${tier.key}-${col.round}`"
              class="bracket-round-header"
              :style="{
                left: `${col.x}px`,
                top: `${BRACKET_PADDING_Y}px`,
                width: `${BRACKET_CARD_WIDTH}px`,
                height: `${BRACKET_HEADER_HEIGHT}px`,
              }"
              :title="col.title"
            >
              {{ col.title }}
            </div>

            <svg
              class="bracket-connectors-svg"
              :width="tier.layout.width"
              :height="tier.layout.height"
              :viewBox="`0 0 ${tier.layout.width} ${tier.layout.height}`"
              shape-rendering="geometricPrecision"
            >
              <path
                v-for="edge in tier.visibleConnectors"
                :key="edge.id"
                :d="edge.path"
                class="bracket-connector"
                :class="getConnectorClass(edge, tier.key)"
              />
            </svg>

            <div
              v-for="node in tier.visibleNodes"
              :key="node.match.id"
              class="bracket-node-slot"
              :style="{
                left: `${node.x}px`,
                top: `${node.y}px`,
                width: `${BRACKET_CARD_WIDTH}px`,
                height: `${BRACKET_CARD_HEIGHT}px`,
              }"
            >
              <BracketMatchCard
                :match="node.match"
                variant="bracket"
                :is-active="bracketStore.activeMatchId === node.match.id"
                :highlighted="Boolean(highlightedIds?.has(node.match.id))"
                :dimmed="Boolean(dimmedIds?.has(node.match.id))"
                :is-new="Boolean(newPlayableMatchIds?.has(node.match.id))"
              />
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped lang="scss">
.bracket-tree-root {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.bracket-tree-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 6px 10px;
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.2);
  border: 1px solid var(--border-subtle);
}

.bracket-zoom-controls {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 2px 4px;
  border-radius: 6px;
  background: rgba(255, 255, 255, 0.04);
  border: 1px solid var(--border-subtle);
}

.bracket-zoom-label {
  font-family: var(--font-mono);
  font-size: 0.72rem;
  min-width: 44px;
}

.bracket-scroll-viewport {
  overflow: auto;
  max-height: max(420px, calc(100vh - 290px));
  cursor: grab;
  padding: 4px 2px 16px;
  display: flex;
  flex-direction: column;
  gap: 36px;

  &.is-dragging {
    cursor: grabbing;
    user-select: none;
  }
}

.bracket-tier {
  display: flex;
  flex-direction: column;
}

.bracket-canvas-sizer {
  position: relative;
  flex-shrink: 0;
}

.bracket-canvas {
  position: relative;
  transform-origin: top left;
}

.bracket-round-header {
  position: absolute;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 0 10px;
  border-radius: 6px;
  background: rgba(255, 255, 255, 0.035);
  border: 1px solid var(--border-subtle);
  color: var(--text-muted);
  font-size: 0.76rem;
  font-weight: 600;
  letter-spacing: 0.02em;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.bracket-connectors-svg {
  position: absolute;
  inset: 0;
  pointer-events: none;
  overflow: visible;
}

.bracket-connector {
  fill: none;
  stroke: rgba(255, 255, 255, 0.22);
  stroke-width: 1.75;
  stroke-linecap: round;
  stroke-linejoin: round;
  transition:
    stroke 0.16s ease,
    opacity 0.16s ease;

  &--completed {
    stroke: rgba(230, 107, 60, 0.62);
  }

  &--completed.bracket-connector--losers {
    stroke: rgba(255, 167, 38, 0.6);
  }

  &--highlighted {
    stroke: var(--q-primary);
    stroke-width: 2.25;
  }

  &--dimmed {
    opacity: 0.22;
  }
}

.bracket-node-slot {
  position: absolute;
  z-index: 1;
}
</style>
