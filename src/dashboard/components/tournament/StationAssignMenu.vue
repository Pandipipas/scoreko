<script setup lang="ts">
import { computed, ref } from 'vue';
import { t } from '../../i18n';

defineOptions({ name: 'StationAssignMenu' });

interface Props {
  currentStation?: string;
  presets?: string[];
  modelValue?: boolean;
  anchor?: string;
  self?: string;
}

const props = withDefaults(defineProps<Props>(), {
  currentStation: '',
  presets: () => ['Main Stream', 'Setup 1', 'Setup 2', 'Setup 3', 'Setup 4'],
  modelValue: undefined,
  anchor: 'bottom right',
  self: 'top right',
});

const emit = defineEmits<{
  assign: [stationName: string | null];
  'update:modelValue': [value: boolean];
  hide: [];
}>();

const menuRef = ref<{ hide: () => void } | null>(null);
const customInput = ref(props.currentStation || '');

const mergedPresets = computed(() => {
  const set = new Set(props.presets);
  if (props.currentStation) set.add(props.currentStation);
  return Array.from(set);
});

const onBeforeShow = () => {
  customInput.value = props.currentStation || '';
};

const selectStation = (value: string | null) => {
  emit('assign', value);
  menuRef.value?.hide();
};

const submitCustom = () => {
  const trimmed = customInput.value.trim();
  selectStation(trimmed || null);
};
</script>

<template>
  <QMenu
    ref="menuRef"
    :model-value="modelValue"
    :no-parent-event="modelValue !== undefined"
    :anchor="anchor as never"
    :self="self as never"
    class="glass-panel"
    @update:model-value="emit('update:modelValue', $event)"
    @before-show="onBeforeShow"
    @hide="emit('hide')"
    @click.stop
  >
    <div class="station-popup">
      <div class="station-popup__accent" aria-hidden="true" />

      <div class="station-popup__header">
        <span class="station-popup__title">{{ t('stationAssignLabel') }}</span>
        <QBtn
          v-if="currentStation"
          flat
          dense
          no-caps
          size="xs"
          icon="close"
          color="grey-5"
          :label="t('stationAssignClear')"
          class="subtle-action-btn"
          @click="selectStation(null)"
        />
      </div>

      <div class="station-popup__body">
        <div class="station-popup__presets">
          <button
            v-for="preset in mergedPresets"
            :key="preset"
            type="button"
            class="station-preset-chip"
            :class="{ 'is-selected': currentStation === preset }"
            @click="selectStation(preset)"
          >
            {{ preset }}
          </button>
        </div>

        <div class="station-popup__custom">
          <QInput
            v-model="customInput"
            dense
            outlined
            color="primary"
            :placeholder="t('stationAssignCustomPlaceholder')"
            class="desk-field desk-field--compact station-popup__input"
            @keyup.enter="submitCustom"
          />
          <QBtn
            unelevated
            dense
            color="primary"
            icon="check"
            size="sm"
            class="station-popup__confirm-btn"
            @click="submitCustom"
          />
        </div>
      </div>
    </div>
  </QMenu>
</template>

<style scoped lang="scss">
.station-popup {
  position: relative;
  width: 268px;
  max-width: 86vw;
  display: flex;
  flex-direction: column;
}

.station-popup__accent {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  height: 2px;
  background: linear-gradient(
    90deg,
    var(--q-primary) 0%,
    rgba(230, 107, 60, 0.2) 70%,
    transparent 100%
  );
  pointer-events: none;
}

.station-popup__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 10px 12px 8px;
  border-bottom: 1px solid var(--border-subtle);
}

.station-popup__title {
  font-size: 0.78rem;
  font-weight: 700;
  color: var(--text-base);
}

.station-popup__body {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 10px 12px 12px;
}

.station-popup__presets {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}

.station-preset-chip {
  height: 26px;
  padding: 0 9px;
  border-radius: 7px;
  border: 1px solid var(--border-subtle);
  background: rgba(255, 255, 255, 0.03);
  color: var(--text-muted);
  font-size: 0.72rem;
  font-weight: 600;
  cursor: pointer;
  transition:
    background-color 0.15s ease,
    border-color 0.15s ease,
    color 0.15s ease;

  &:hover:not(.is-selected) {
    border-color: var(--border-medium);
    background: rgba(255, 255, 255, 0.06);
    color: var(--text-base);
  }

  &.is-selected {
    background: var(--bg-primary-transparent);
    border-color: rgba(230, 107, 60, 0.48);
    color: var(--q-primary);
  }
}

.station-popup__custom {
  display: flex;
  align-items: center;
  gap: 6px;
}

.station-popup__input {
  flex: 1;
  min-width: 0;
}

.station-popup__confirm-btn {
  width: 34px;
  height: 34px;
  min-height: 34px;
  border-radius: 8px;
  flex-shrink: 0;
}
</style>
