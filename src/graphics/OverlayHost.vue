<script setup lang="ts">
import { useHead } from '@unhead/vue';
import { onErrorCaptured, ref, shallowRef, watch, type Component } from 'vue';
import { useReplicant } from '@/bridge/client';
import { APP_BRAND } from '@/shared/brand';
import type { Schemas } from '@/types';

defineOptions({ name: 'OverlayHost' });

interface Props {
  title: string;
  label: string;
  skinSettingKey: 'scoreboardSkin' | 'commentarySkin';
  defaultSkin: string;
  skins: Record<string, Component>;
}

const props = defineProps<Props>();
const graphicsSettingsReplicant = useReplicant<Schemas.GraphicsSettings>('graphicsSettings', {
  readOnly: true,
});

useHead({ title: `${props.title} | ${APP_BRAND.name}` });

const getSkinQueryOverride = (): string | null => {
  if (typeof window === 'undefined') return null;
  const param = new URLSearchParams(window.location.search).get('skin')?.trim();
  return param || null;
};

const skinQueryOverride = getSkinQueryOverride();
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
    const requestedSkin =
      skinQueryOverride && props.skins[skinQueryOverride] ? skinQueryOverride : skin;
    currentSkinComponent.value =
      requestedSkin && props.skins[requestedSkin]
        ? props.skins[requestedSkin]
        : props.skins[props.defaultSkin];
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
