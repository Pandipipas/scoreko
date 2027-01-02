<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { PackCharacter } from '@/types/packs';

defineOptions({ name: 'PackRosterCard' });

interface Props {
  character: PackCharacter;
  thumbUrl: string;
  fullUrl: string;
  palette: { start: string; end: string };
  isNew?: boolean;
  compact?: boolean;
  lazy?: boolean;
}

const props = withDefaults(defineProps<Props>(), {
  isNew: false,
  compact: false,
  lazy: false,
});

const emit = defineEmits<{
  select: [character: PackCharacter];
}>();

const currentSrc = ref(props.thumbUrl);
const imageFailed = ref(false);

watch(
  () => [props.thumbUrl, props.fullUrl],
  ([nextThumb]) => {
    currentSrc.value = nextThumb ?? '';
    imageFailed.value = false;
  },
);

const initials = computed(() =>
  props.character.name
    .split(/\s+/)
    .map((word) => word[0])
    .join('')
    .slice(0, 2)
    .toUpperCase(),
);

const handleImageError = () => {
  if (currentSrc.value !== props.fullUrl && currentSrc.value.includes('-thumb')) {
    currentSrc.value = props.fullUrl;
  } else {
    imageFailed.value = true;
  }
};

const handleClick = () => {
  if (imageFailed.value) return;
  emit('select', props.character);
};
</script>

<template>
  <QCard
    class="glass-panel char-card text-center"
    :class="{ 'char-card--new': isNew, 'cursor-pointer': !imageFailed }"
    @click="handleClick"
  >
    <div class="char-avatar-container">
      <div
        v-if="imageFailed"
        class="char-avatar-placeholder"
        :style="{
          background: `linear-gradient(135deg, ${palette.start}, ${palette.end})`,
        }"
      >
        <span class="placeholder-text">{{ initials }}</span>
      </div>
      <img
        v-else
        :src="currentSrc"
        class="char-avatar-img img-fade-in"
        alt=""
        :loading="lazy ? 'lazy' : undefined"
        decoding="async"
        @error="handleImageError"
      />
      <QBadge v-if="character.dlc" color="orange" floating class="dlc-badge text-weight-bold">
        DLC
      </QBadge>
    </div>

    <div class="char-name-container" :class="compact ? 'q-pa-xs' : 'q-pa-sm'">
      <div class="char-name text-weight-bold text-white text-caption">
        {{ character.name }}
        <QTooltip>{{ character.name }}</QTooltip>
      </div>
    </div>
  </QCard>
</template>

<style scoped lang="scss">
.char-card {
  border-radius: 8px !important;
  background: rgba(0, 0, 0, 0.22) !important;
  overflow: hidden;
  content-visibility: auto;
  contain-intrinsic-size: auto 116px;
  transition:
    transform 0.16s ease,
    border-color 0.16s ease,
    box-shadow 0.16s ease;

  &:hover {
    transform: translateY(-2px);
    border-color: var(--q-primary) !important;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.3) !important;
  }

  &--new {
    border-color: rgba(33, 186, 69, 0.4);
  }
}

.char-avatar-container {
  aspect-ratio: 16 / 10;
  position: relative;
  overflow: hidden;
  background: var(--bg-subtle);
  border-bottom: 1px solid var(--border-subtle);
}

.char-avatar-img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.char-avatar-placeholder {
  width: 100%;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
}

.placeholder-text {
  font-size: 1.4rem;
  font-weight: bold;
  color: white;
  text-shadow: 0 2px 4px rgba(0, 0, 0, 0.4);
}

.dlc-badge {
  top: 4px;
  right: 4px;
  padding: 2px 4px;
  font-size: 0.62rem;
}

.char-name-container {
  display: flex;
  align-items: center;
  justify-content: center;
  height: 32px;
}

.char-name {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  width: 100%;
}
</style>
