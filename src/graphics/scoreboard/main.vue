<script setup lang="ts">
import type { Component } from 'vue';
import OverlayHost from '../OverlayHost.vue';
import { createSkinLoader } from '../shared';

const skins: Record<string, Component> = {
  'opeik-runback': createSkinLoader(() => import('./skins/opeik-runback/main.vue')),
  scoreko: createSkinLoader(() => import('./skins/scoreko/main.vue')),
  'scoreko-tekken-8': createSkinLoader(
    () => import('./skins/scoreko/adaptations/tekken-8/main.vue'),
  ),
  'scoreko-street-fighter-6': createSkinLoader(
    () => import('./skins/scoreko/adaptations/street-fighter-6/main.vue'),
  ),
  'scoreko-2xko': createSkinLoader(() => import('./skins/scoreko/adaptations/2xko/main.vue')),
};
</script>

<template>
  <OverlayHost
    title="Scoreboard"
    label="Scoreboard"
    skin-setting-key="scoreboardSkin"
    default-skin="opeik-runback"
    :skins="skins"
  />
</template>
