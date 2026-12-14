<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue';
import { useDashboardUi } from '../../composables/useDashboardUi';
import { t } from '../../i18n';
import { useCommentaryStore } from '../../stores/commentary';
import { cleanTwitterHandle, TWITTER_HANDLE_MAX_LENGTH } from '../../util/bracket-round';
import { TOUR_DEMO_COMMENTARY } from '../../util/tour-demo-data';

defineOptions({ name: 'CommentaryPanel' });

const commentaryStore = useCommentaryStore();
const ux = useDashboardUi();

const isSwapping = ref(false);
let swapTimer: ReturnType<typeof setTimeout> | null = null;

const TWITTER_VALID_CHARS = /^[A-Za-z0-9_]*$/;

const twitterRules = [
  (val: string) =>
    !val || val.length <= TWITTER_HANDLE_MAX_LENGTH || t('commentaryTwitterMaxLength'),
  (val: string) => !val || TWITTER_VALID_CHARS.test(val) || t('commentaryTwitterInvalidChars'),
];

const handleLeftTwitterInput = (value: string | number | null) => {
  commentaryStore.leftCommentatorTwitter = cleanTwitterHandle(value);
};

const handleRightTwitterInput = (value: string | number | null) => {
  commentaryStore.rightCommentatorTwitter = cleanTwitterHandle(value);
};

const hasRealLeftData = computed(() =>
  Boolean(commentaryStore.leftCommentator || commentaryStore.leftCommentatorTwitter),
);

const hasRealRightData = computed(() =>
  Boolean(commentaryStore.rightCommentator || commentaryStore.rightCommentatorTwitter),
);

const isTourDemo = computed(
  () => ux.activeTourId.value === 'dashboard' && !hasRealLeftData.value && !hasRealRightData.value,
);

const hasLeftData = computed(() => isTourDemo.value || hasRealLeftData.value);

const hasRightData = computed(() => isTourDemo.value || hasRealRightData.value);

const displayedLeftName = computed(() =>
  isTourDemo.value ? TOUR_DEMO_COMMENTARY.leftName : commentaryStore.leftCommentator,
);
const displayedLeftTwitter = computed(() =>
  isTourDemo.value ? TOUR_DEMO_COMMENTARY.leftTwitter : commentaryStore.leftCommentatorTwitter,
);
const displayedRightName = computed(() =>
  isTourDemo.value ? TOUR_DEMO_COMMENTARY.rightName : commentaryStore.rightCommentator,
);
const displayedRightTwitter = computed(() =>
  isTourDemo.value ? TOUR_DEMO_COMMENTARY.rightTwitter : commentaryStore.rightCommentatorTwitter,
);

const activeBoothCount = computed(() => (hasLeftData.value ? 1 : 0) + (hasRightData.value ? 1 : 0));

const isAnythingFilled = computed(() => hasLeftData.value || hasRightData.value);

const clearSlot = (side: 'left' | 'right') => {
  if (side === 'left') {
    commentaryStore.leftCommentator = '';
    commentaryStore.leftCommentatorTwitter = '';
  } else {
    commentaryStore.rightCommentator = '';
    commentaryStore.rightCommentatorTwitter = '';
  }
};

const clearAll = () => {
  clearSlot('left');
  clearSlot('right');
};

const handleSwap = () => {
  if (swapTimer) clearTimeout(swapTimer);
  isSwapping.value = true;
  commentaryStore.swapCommentators();
  swapTimer = setTimeout(() => {
    isSwapping.value = false;
    swapTimer = null;
  }, 250);
};

onBeforeUnmount(() => {
  if (swapTimer) {
    clearTimeout(swapTimer);
    swapTimer = null;
  }
});
</script>

<template>
  <div class="commentary-deck">
    <div class="commentary-deck__header">
      <div class="commentary-deck__title-group">
        <span class="commentary-deck__title">{{ t('graphicsCommentary') }}</span>
        <span
          v-if="activeBoothCount > 0"
          class="app-chip app-chip--primary app-chip--mono commentary-deck__count"
        >
          {{ activeBoothCount }}/2
        </span>
      </div>

      <div class="row items-center no-wrap q-gutter-x-xs">
        <QBtn
          flat
          round
          dense
          size="xs"
          class="subtle-action-btn commentary-deck__action-btn"
          :disable="!isAnythingFilled"
          :aria-label="t('commentarySwap')"
          @click="handleSwap"
        >
          <QIcon name="swap_horiz" class="icon-spin-180" :class="{ 'is-spinning': isSwapping }" />
          <QTooltip class="glass-tooltip">
            {{ t('commentarySwap') }}
          </QTooltip>
        </QBtn>
        <QBtn
          flat
          round
          dense
          size="xs"
          icon="restart_alt"
          class="subtle-action-btn commentary-deck__action-btn"
          :disable="!isAnythingFilled"
          :aria-label="t('commentaryClear')"
          @click="clearAll"
        >
          <QTooltip class="glass-tooltip">
            {{ t('commentaryClear') }}
          </QTooltip>
        </QBtn>
      </div>
    </div>

    <div class="commentary-deck__booths">
      <div class="commentary-booth" :class="{ 'is-filled': hasLeftData }">
        <div class="commentary-booth__header">
          <span class="commentary-booth__badge">
            <QIcon name="mic" size="11px" />
            <span>{{ t('commentarySlotLabel', { index: 1 }) }}</span>
          </span>
          <QBtn
            v-if="hasLeftData"
            flat
            round
            dense
            size="xs"
            icon="close"
            color="grey-5"
            class="subtle-action-btn commentary-booth__clear"
            :aria-label="t('commentaryClearSlot')"
            @click="clearSlot('left')"
          >
            <QTooltip class="glass-tooltip">
              {{ t('commentaryClearSlot') }}
            </QTooltip>
          </QBtn>
        </div>

        <QInput
          :model-value="displayedLeftName"
          :placeholder="t('commentaryHint1')"
          dense
          outlined
          debounce="300"
          color="primary"
          class="desk-field desk-field--compact"
          @update:model-value="commentaryStore.leftCommentator = String($event ?? '')"
        >
          <template #prepend>
            <QIcon name="person" size="15px" />
          </template>
        </QInput>

        <QInput
          :model-value="displayedLeftTwitter"
          :placeholder="t('commentaryTwitterHint')"
          :rules="twitterRules"
          :maxlength="TWITTER_HANDLE_MAX_LENGTH + 1"
          dense
          outlined
          hide-bottom-space
          debounce="300"
          color="primary"
          class="desk-field desk-field--compact"
          @update:model-value="handleLeftTwitterInput"
        >
          <template #prepend>
            <span class="commentary-booth__at">@</span>
          </template>
        </QInput>
      </div>

      <div class="commentary-booth" :class="{ 'is-filled': hasRightData }">
        <div class="commentary-booth__header">
          <span class="commentary-booth__badge">
            <QIcon name="mic" size="11px" />
            <span>{{ t('commentarySlotLabel', { index: 2 }) }}</span>
          </span>
          <QBtn
            v-if="hasRightData"
            flat
            round
            dense
            size="xs"
            icon="close"
            color="grey-5"
            class="subtle-action-btn commentary-booth__clear"
            :aria-label="t('commentaryClearSlot')"
            @click="clearSlot('right')"
          >
            <QTooltip class="glass-tooltip">
              {{ t('commentaryClearSlot') }}
            </QTooltip>
          </QBtn>
        </div>

        <QInput
          :model-value="displayedRightName"
          :placeholder="t('commentaryHint2')"
          dense
          outlined
          debounce="300"
          color="primary"
          class="desk-field desk-field--compact"
          @update:model-value="commentaryStore.rightCommentator = String($event ?? '')"
        >
          <template #prepend>
            <QIcon name="person" size="15px" />
          </template>
        </QInput>

        <QInput
          :model-value="displayedRightTwitter"
          :placeholder="t('commentaryTwitterHint')"
          :rules="twitterRules"
          :maxlength="TWITTER_HANDLE_MAX_LENGTH + 1"
          dense
          outlined
          hide-bottom-space
          debounce="300"
          color="primary"
          class="desk-field desk-field--compact"
          @update:model-value="handleRightTwitterInput"
        >
          <template #prepend>
            <span class="commentary-booth__at">@</span>
          </template>
        </QInput>
      </div>
    </div>
  </div>
</template>

<style scoped lang="scss">
.commentary-deck {
  display: flex;
  flex-direction: column;
  gap: 12px;
  height: 100%;
}

.commentary-deck__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.commentary-deck__title-group {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.commentary-deck__title {
  font-size: 0.88rem;
  font-weight: 600;
  color: var(--text-base);
  letter-spacing: 0.01em;
}

.commentary-deck__count {
  font-size: 0.66rem;
  padding: 1px 6px;
}

.commentary-deck__action-btn {
  color: var(--text-muted);

  &:hover:not(:disabled) {
    color: var(--text-base);
  }
}

.commentary-deck__booths {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}

.commentary-booth {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 10px;
  border-radius: 10px;
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid var(--border-subtle);
  transition: border-color 0.2s ease;

  &.is-filled {
    border-color: rgba(230, 107, 60, 0.32);
  }
}

.commentary-booth__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  min-height: 20px;
}

.commentary-booth__badge {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-family: var(--font-mono);
  font-size: 0.65rem;
  font-weight: 700;
  letter-spacing: 0.05em;
  text-transform: uppercase;
  color: var(--text-muted);

  .is-filled & {
    color: var(--q-primary);
  }
}

.commentary-booth__clear {
  opacity: 0.6;

  &:hover {
    opacity: 1;
  }
}

.commentary-booth__at {
  font-family: var(--font-mono);
  font-size: 0.8rem;
  font-weight: 700;
  color: var(--text-muted);
}

@media (max-width: 520px) {
  .commentary-deck__booths {
    grid-template-columns: 1fr;
  }
}
</style>
