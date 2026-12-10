<script setup lang="ts">
import { useHead } from '@unhead/vue';
import { onErrorCaptured, ref, shallowRef, watch, type Component } from 'vue';
import { graphicsSettingsReplicant } from '@/bridge/replicants';
import { APP_BRAND } from '@/shared/brand';

defineOptions({ name: 'OverlayHost' });

interface Props {
  title: string;
  label: string;
  skinSettingKey: 'scoreboardSkin' | 'commentarySkin';
  defaultSkin: string;
  skins: Record<string, Component>;
}

const props = defineProps<Props>();

useHead({ title: `${props.title} | ${APP_BRAND.name}` });

const skinLoadError = ref<string | null>(null);
const currentSkinComponent = shallowRef<Component | undefined>(props.skins[props.defaultSkin]);

onErrorCaptured((error) => {
  console.error(`[${props.label}] Skin render error:`, error);
  skinLoadError.value = error instanceof Error ? error.message : String(error);
  return false;
});

watch(
  () => graphicsSettingsReplicant?.data?.[props.skinSettingKey],
  (skin) => {
    skinLoadError.value = null;
    currentSkinComponent.value =
      skin && props.skins[skin] ? props.skins[skin] : props.skins[props.defaultSkin];
  },
  { immediate: true },
);
</script>

<template>
  <div v-if="skinLoadError" role="alert" class="overlay-error-banner">
    {{ label }} overlay failed to load: {{ skinLoadError }}
  </div>
  <component :is="currentSkinComponent" v-else />
</template>

<style>
body {
  margin: 0;
  overflow: hidden;
  background: transparent;
}

.overlay-error-banner {
  position: fixed;
  top: 12px;
  left: 12px;
  padding: 8px 14px;
  border-radius: 8px;
  background: rgba(18, 18, 24, 0.88);
  color: #ff8a80;
  border: 1px solid rgba(255, 82, 82, 0.4);
  font-family: system-ui, sans-serif;
  font-size: 13px;
}
</style>
