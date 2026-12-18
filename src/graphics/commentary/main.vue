<script setup lang="ts">
import type { Component } from 'vue';
import OverlayHost from '../OverlayHost.vue';
import { createSkinLoader } from '../shared';

const skins: Record<string, Component> = {
  'opeik-commentary': createSkinLoader(() => import('./skins/opeik-commentary/main.vue')),
  scoreko: createSkinLoader(() => import('./skins/scoreko/main.vue')),
};
</script>

<template>
  <OverlayHost
    title="Commentary"
    label="Commentary"
    skin-setting-key="commentarySkin"
    default-skin="opeik-commentary"
    :skins="skins"
  />
</template>
