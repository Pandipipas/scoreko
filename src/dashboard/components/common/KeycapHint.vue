<script setup lang="ts">
import { computed } from 'vue';
import { useShortcutSettingsStore } from '../../stores/shortcut-settings';

defineOptions({ name: 'KeycapHint' });

const props = withDefaults(
  defineProps<{
    keys: string;
    force?: boolean;
    tone?: 'dark' | 'light';
  }>(),
  {
    force: false,
    tone: 'dark',
  },
);

const shortcutSettingsStore = useShortcutSettingsStore();
const visible = computed(
  () => Boolean(props.keys) && (props.force || shortcutSettingsStore.showShortcutHints),
);
</script>

<template>
  <kbd v-if="visible" class="app-kbd" :class="`app-kbd--${tone}`">{{ keys }}</kbd>
</template>

<style scoped>
.app-kbd {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-family: var(--font-mono);
  font-size: 0.65rem;
  font-weight: 600;
  line-height: 1;
  padding: 2px 5px;
  border-radius: 4px;
  letter-spacing: 0.02em;
  white-space: nowrap;
  user-select: none;
  pointer-events: none;
}

.app-kbd--dark {
  background: rgba(255, 255, 255, 0.08);
  border: 1px solid var(--border-medium);
  color: var(--text-muted);
  box-shadow: inset 0 -1px 0 rgba(0, 0, 0, 0.35);
}

.app-kbd--light {
  background: rgba(0, 0, 0, 0.22);
  border: 1px solid rgba(0, 0, 0, 0.3);
  color: rgba(18, 18, 18, 0.9);
}
</style>
