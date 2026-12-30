<script setup lang="ts">
import { computed } from 'vue';
import type { PreviewBackdrop } from '@/shared/graphics';
import { t } from '../../i18n';

defineOptions({ name: 'GraphicBackdropSwitcher' });

interface Props {
  modelValue: PreviewBackdrop;
  ingameAvailable?: boolean;
  size?: 'sm' | 'md';
}

const props = withDefaults(defineProps<Props>(), {
  ingameAvailable: false,
  size: 'sm',
});

const emit = defineEmits<{
  'update:modelValue': [value: PreviewBackdrop];
}>();

const ingameLabel = computed(() =>
  props.ingameAvailable ? t('graphicsBackdropIngame') : t('graphicsBackdropIngameUnavailable'),
);

const iconSize = computed(() => (props.size === 'md' ? '11px' : '10px'));
</script>

<template>
  <div
    role="group"
    class="backdrop-switcher row items-center no-wrap"
    :class="`backdrop-switcher--${size}`"
  >
    <button
      type="button"
      class="backdrop-swatch backdrop-swatch--ingame"
      :class="{
        'backdrop-swatch--active': modelValue === 'ingame',
        'backdrop-swatch--muted': !ingameAvailable,
      }"
      :aria-label="ingameLabel"
      :aria-pressed="modelValue === 'ingame'"
      @click="emit('update:modelValue', 'ingame')"
    >
      <QIcon name="sports_esports" :size="iconSize" />
      <QTooltip class="glass-tooltip">
        {{ ingameLabel }}
      </QTooltip>
    </button>

    <button
      type="button"
      class="backdrop-swatch backdrop-swatch--dark"
      :class="{ 'backdrop-swatch--active': modelValue === 'dark' }"
      :aria-label="t('graphicsBackdropDark')"
      :aria-pressed="modelValue === 'dark'"
      @click="emit('update:modelValue', 'dark')"
    >
      <QTooltip class="glass-tooltip">
        {{ t('graphicsBackdropDark') }}
      </QTooltip>
    </button>

    <button
      type="button"
      class="backdrop-swatch backdrop-swatch--light"
      :class="{ 'backdrop-swatch--active': modelValue === 'light' }"
      :aria-label="t('graphicsBackdropLight')"
      :aria-pressed="modelValue === 'light'"
      @click="emit('update:modelValue', 'light')"
    >
      <QTooltip class="glass-tooltip">
        {{ t('graphicsBackdropLight') }}
      </QTooltip>
    </button>
  </div>
</template>

<style scoped lang="scss">
.backdrop-switcher {
  gap: 5px;
  border-radius: 999px;
  background: rgba(0, 0, 0, 0.24);
  border: 1px solid var(--border-subtle);
}

.backdrop-switcher--sm {
  height: 26px;
  padding: 0 7px;
}

.backdrop-switcher--md {
  height: 28px;
  padding: 0 8px;
}

.backdrop-swatch {
  border-radius: 50%;
  border: 1.5px solid rgba(255, 255, 255, 0.25);
  cursor: pointer;
  padding: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  transition:
    transform 120ms ease,
    border-color 120ms ease,
    box-shadow 120ms ease,
    color 120ms ease;

  &:hover {
    transform: scale(1.12);
  }

  &:focus-visible {
    outline: 2px solid var(--q-primary);
    outline-offset: 2px;
  }
}

.backdrop-switcher--sm .backdrop-swatch {
  width: 14px;
  height: 14px;
}

.backdrop-switcher--md .backdrop-swatch {
  width: 16px;
  height: 16px;
}

.backdrop-switcher--sm .backdrop-swatch--ingame {
  width: 17px;
  height: 17px;
}

.backdrop-switcher--md .backdrop-swatch--ingame {
  width: 19px;
  height: 19px;
}

.backdrop-swatch--active {
  border-color: var(--q-primary);
  box-shadow: 0 0 0 2px rgba(230, 107, 60, 0.35);
}

.backdrop-swatch--ingame {
  background: var(--bg-subtle);
  color: var(--text-base);

  &.backdrop-swatch--active {
    background: var(--bg-primary-transparent);
    color: var(--q-primary);
  }

  &.backdrop-swatch--muted:not(.backdrop-swatch--active) {
    opacity: 0.6;
  }
}

.backdrop-swatch--dark {
  background-color: #0b0c10;
}

.backdrop-swatch--light {
  background-color: #e6e9ef;
}
</style>
