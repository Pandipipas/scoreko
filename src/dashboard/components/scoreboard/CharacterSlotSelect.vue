<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import type { CharacterOption } from '../../composables/useCharacterGame';

defineOptions({ name: 'CharacterSlotSelect' });

interface Props {
  side: 'left' | 'right';
  label: string;
  hint: string;
  modelValue: string;
  inputValue: string;
  options: CharacterOption[];
  thumb: string;
  disable?: boolean;
  variant?: 'character' | 'assist';
  emptyIcon?: string;
}

const props = withDefaults(defineProps<Props>(), {
  disable: false,
  variant: 'character',
  emptyIcon: 'sports_martial_arts',
});

const emit = defineEmits<{
  'update:modelValue': [value: string];
  'update:inputValue': [value: string];
  filter: [value: string, update: (fn: () => void) => void];
  focus: [];
  blur: [];
}>();

const portraitError = ref(false);

watch(
  () => props.thumb,
  () => {
    portraitError.value = false;
  },
);

const showThumb = computed(() => Boolean(props.thumb && !portraitError.value));
</script>

<template>
  <div class="character-slot" :class="`character-slot--${side}`">
    <div
      class="character-slot__avatar"
      :class="{
        'character-slot__avatar--assist': variant === 'assist',
        'character-slot__avatar--filled': showThumb,
      }"
    >
      <img
        v-if="showThumb"
        :src="thumb"
        alt=""
        decoding="async"
        class="character-slot__avatar-img"
        @error="portraitError = true"
      />
      <QIcon v-else :name="emptyIcon" size="18px" class="character-slot__avatar-empty" />
    </div>

    <QSelect
      :model-value="modelValue"
      :input-value="inputValue"
      :options="options"
      option-value="value"
      option-label="label"
      emit-value
      map-options
      :label="label"
      outlined
      dense
      options-dense
      use-input
      input-debounce="250"
      hide-selected
      fill-input
      color="primary"
      popup-content-class="glass-panel glass-dropdown"
      class="desk-field character-slot__select"
      :disable="disable"
      @filter="(val, update) => emit('filter', val, update)"
      @focus="emit('focus')"
      @blur="emit('blur')"
      @update:input-value="emit('update:inputValue', $event)"
      @update:model-value="emit('update:modelValue', String($event ?? ''))"
    >
      <template #before-options>
        <div class="text-caption text-grey-5 q-pa-sm text-center">
          {{ hint }}
        </div>
      </template>
      <template #option="scope">
        <QItem v-bind="scope.itemProps">
          <QItemSection>
            <QItemLabel class="character-slot__option">
              <img
                v-if="scope.opt.thumb"
                :src="scope.opt.thumb"
                alt=""
                loading="lazy"
                decoding="async"
                class="character-slot__thumb"
              />
              <span class="ellipsis">{{ scope.opt.label }}</span>
              <span v-if="scope.opt.dlc" class="character-slot__dlc-badge">DLC</span>
            </QItemLabel>
          </QItemSection>
        </QItem>
      </template>
    </QSelect>
  </div>
</template>

<style scoped lang="scss">
.character-slot {
  display: flex;
  align-items: stretch;
  gap: 8px;

  &--right {
    flex-direction: row-reverse;
  }
}

.character-slot__avatar {
  width: 40px;
  height: 40px;
  border-radius: 8px;
  background: var(--bg-subtle);
  border: 1px solid var(--border-subtle);
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  flex-shrink: 0;
  transition:
    border-color 0.2s ease,
    box-shadow 0.2s ease;

  &--filled {
    border-color: color-mix(in srgb, var(--side-accent) 52%, transparent);
    background: color-mix(in srgb, var(--side-accent) 10%, rgba(0, 0, 0, 0.35));
    box-shadow: 0 0 12px color-mix(in srgb, var(--side-accent) 18%, transparent);
  }

  &--assist.character-slot__avatar--filled {
    border-color: color-mix(in srgb, var(--q-info) 55%, transparent);
    background: color-mix(in srgb, var(--q-info) 12%, transparent);
    box-shadow: 0 0 12px color-mix(in srgb, var(--q-info) 18%, transparent);
  }
}

.character-slot__avatar-img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  object-position: top center;
}

.character-slot__avatar-empty {
  color: var(--text-muted);
  opacity: 0.55;
}

.character-slot__select {
  flex: 1;
  min-width: 0;
}

.character-slot__option {
  display: flex;
  align-items: center;
  gap: 8px;
}

.character-slot__thumb {
  width: 26px;
  height: 26px;
  border-radius: 5px;
  object-fit: cover;
  object-position: top center;
  background: var(--bg-subtle);
  border: 1px solid var(--border-subtle);
  flex-shrink: 0;
}

.character-slot__dlc-badge {
  margin-left: auto;
  display: inline-flex;
  align-items: center;
  padding: 1px 5px;
  border-radius: 3px;
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0.05em;
  line-height: 14px;
  background: rgba(139, 92, 246, 0.2);
  color: #a78bfa;
  border: 1px solid rgba(139, 92, 246, 0.45);
  flex-shrink: 0;
}
</style>
